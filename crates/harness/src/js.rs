use std::collections::HashMap;
use std::fmt::Write as _;

pub(crate) use modules::to_modules;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, ArrowFunctionBody, ArrowFunctionExpression,
    AssignmentOperator, AssignmentTarget, BinaryExpression, BinaryOperator, CallExpression,
    ChainElement, ChainExpression, Class, ClassElement, ComputedMemberExpression, Declaration,
    Expression, ForStatement, ForStatementInit, ForStatementLeft, FormalParameter,
    FormalParameters, Function, LabelIdentifier, LogicalOperator, MethodDefinition,
    MethodDefinitionKind, ObjectExpression, ObjectMethodKind, ObjectMethodProperty,
    ObjectPropertyKind, PrivateFieldExpression, Program, PropertyKey, SimpleAssignmentTarget,
    Statement, StaticMemberExpression, SwitchStatement, TSNamespaceDeclarationBody,
    TemplateLiteral, TryStatement, UnaryExpression, UnaryOperator, UpdateExpression,
    UpdateOperator, VariableDeclaration, VariableDeclarationKind,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use tsw::{Interface, NumberAt, Turn, TurnAt, Wit};

mod json;
mod modules;
mod pattern;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    I64,
    F64,
    Bool,
    Str,
    Void,
}

#[derive(Clone, Debug)]
pub struct Export {
    pub name: String,
    pub params: Vec<Scalar>,
    pub ret: Scalar,
    pub is_async: bool,
}

fn tag(w: &Wit) -> &'static str {
    match w {
        Wit::S8 => "i8",
        Wit::S16 => "i16",
        Wit::S32 => "i32",
        Wit::U8 => "u8",
        Wit::U16 => "u16",
        Wit::U32 => "u32",
        Wit::U64 => "u64",
        Wit::F32 => "f32",
        Wit::F64 => "f64",
        _ => "i64",
    }
}

pub fn to_js(src: &str, numbers: &[NumberAt], turned: &[TurnAt]) -> Result<String, String> {
    let alloc = Allocator::default();
    let ret = Parser::new(&alloc, src, SourceType::ts()).parse();
    if let Some(d) = ret.diagnostics.first() {
        return Err(format!("syntax: {}", d.message));
    }
    print(&ret.program, src, numbers, turned)
}

fn print(
    program: &Program,
    src: &str,
    numbers: &[NumberAt],
    turned: &[TurnAt],
) -> Result<String, String> {
    let mut p = Printer {
        src,
        numbers: numbers
            .iter()
            .map(|n| ((n.start, n.end), tag(&n.wit)))
            .collect(),
        turned: by_place(turned),
        out: String::new(),
        fresh: 0,
        global: false,
        awaits: 0,
        shapes: HashMap::new(),
    };
    for s in &program.body {
        match s {
            Statement::ExportDeclaration(x) => {
                if let Declaration::VariableDeclaration(_) = &x.declaration {
                    p.global = true;
                }
                p.decl(&x.declaration)?;
                p.global = false;
            }
            Statement::ImportDeclaration(_)
            | Statement::ExportFromDeclaration(_)
            | Statement::ExportAllDeclaration(_) => {}
            other => p.stmt(other)?,
        }
    }
    Ok(p.out)
}

pub fn exports(iface: &Interface) -> Vec<Export> {
    let mut out = vec![];
    for item in &iface.exports {
        let func = &item.func;
        let params: Option<Vec<Scalar>> = func.params.iter().map(|p| scalar(&p.ty)).collect();
        let ret = func.result.as_ref().map_or(Some(Scalar::Void), scalar);
        if item.name.starts_with('[') {
            continue;
        }
        if let (Some(params), Some(ret)) = (params, ret) {
            out.push(Export {
                name: item.name.clone(),
                params,
                ret,
                is_async: func.is_async,
            });
        }
    }
    out
}

fn field_given<'a>(p: &'a FormalParameter<'a>) -> Option<&'a str> {
    let kept = p.accessibility.is_some() || p.readonly;
    let name = p.pattern.get_binding_identifier().filter(|_| kept);
    name.map(|b| b.name.as_str())
}

fn fields_given<'a>(c: &'a Class<'a>) -> impl Iterator<Item = &'a str> {
    let methods = c.body.body.iter().filter_map(|el| match el {
        ClassElement::MethodDefinition(m) => Some(m),
        _ => None,
    });
    let params = methods.flat_map(|m| &m.value.params.items);
    params.filter_map(field_given)
}

fn calls_super(s: &Statement) -> bool {
    let Statement::ExpressionStatement(s) = s else {
        return false;
    };
    matches!(&s.expression, Expression::CallExpression(c) if matches!(c.callee, Expression::Super(_)))
}

fn scalar(w: &Wit) -> Option<Scalar> {
    Some(match w {
        Wit::S64 => Scalar::I64,
        Wit::F64 => Scalar::F64,
        Wit::Bool => Scalar::Bool,
        Wit::String => Scalar::Str,
        _ => return None,
    })
}

enum Spot<'e, 's> {
    Name(&'e str),
    Field(&'e Expression<'s>, String),
    Element(&'e ComputedMemberExpression<'s>),
}

fn spot<'e, 's>(target: &'e SimpleAssignmentTarget<'s>) -> Result<(Spot<'e, 's>, bool), String> {
    use SimpleAssignmentTarget as T;
    let place = match target {
        T::AssignmentTargetIdentifier(id) => Some(Spot::Name(&id.name)),
        T::StaticMemberExpression(m) => Some(Spot::Field(&m.object, m.property.name.to_string())),
        T::PrivateFieldExpression(p) => Some(Spot::Field(&p.object, private(p))),
        T::ComputedMemberExpression(c) => Some(Spot::Element(c)),
        T::TSNonNullExpression(x) => match x.expression.get_inner_expression() {
            Expression::Identifier(id) => Some(Spot::Name(&id.name)),
            Expression::StaticMemberExpression(m) => {
                Some(Spot::Field(&m.object, m.property.name.to_string()))
            }
            Expression::PrivateFieldExpression(p) => Some(Spot::Field(&p.object, private(p))),
            Expression::ComputedMemberExpression(c) => Some(Spot::Element(c)),
            _ => None,
        },
        _ => None,
    };
    let sure = matches!(target, T::TSNonNullExpression(_));
    let place = place.ok_or_else(|| {
        let at = target.span();
        format!("cannot print assignment target at {at:?}")
    })?;
    Ok((place, sure))
}

fn there(now: &str, sure: bool) -> String {
    match sure {
        true => format!("__there({now})"),
        false => now.to_owned(),
    }
}

fn private(p: &PrivateFieldExpression) -> String {
    format!("#{}", p.field.name)
}

type Turned<'s> = HashMap<(u32, u32), Vec<&'s TurnAt>>;

fn by_place(turned: &[TurnAt]) -> Turned<'_> {
    let mut out = Turned::new();
    for w in turned {
        out.entry((w.start, w.end)).or_default().push(w);
    }
    out
}

fn passes(turns: &[&TurnAt]) -> bool {
    let passed = |w: &&TurnAt| matches!(w.turn, Turn::Passed(_) | Turn::Gives);
    turns.iter().any(passed)
}

struct Printer<'s> {
    src: &'s str,
    numbers: HashMap<(u32, u32), &'static str>,
    turned: Turned<'s>,
    out: String,
    fresh: u32,
    global: bool,
    awaits: u32,
    shapes: HashMap<String, Result<String, String>>,
}

type R = Result<(), String>;

impl Printer<'_> {
    fn ty(&self, span: Span) -> Option<&'static str> {
        self.numbers.get(&(span.start, span.end)).copied()
    }

    fn typed(&self, span: Span) -> String {
        self.ty(span)
            .map_or_else(String::new, |t| format!(", \"{t}\""))
    }

    fn literal(&mut self, span: Span, tag: Option<&str>) {
        let raw = self.src[span.start as usize..span.end as usize].replace('_', "");
        let float =
            raw.contains(['.', 'e', 'E']) && !raw.starts_with("0x") && !raw.starts_with("0X");
        let _ = match tag {
            Some("f32") => write!(self.out, "Math.fround({raw})"),
            Some("f64") => write!(self.out, "({raw})"),
            None if float => write!(self.out, "({raw})"),
            _ => write!(self.out, "({raw}n)"),
        };
    }

    fn w(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn name(&mut self) -> String {
        self.fresh += 1;
        format!("__t{}", self.fresh)
    }

    fn decl(&mut self, d: &Declaration) -> R {
        match d {
            Declaration::FunctionDeclaration(f) => {
                if f.declare || f.body.is_none() {
                    return Ok(());
                }
                self.function(f, true)
            }
            Declaration::ClassDeclaration(c) => {
                if c.declare {
                    if let Some(id) = &c.id {
                        let name = &id.name;
                        let _ = writeln!(
                            self.out,
                            "const {name} = typeof __{name} === \"function\" ? __{name} : null;"
                        );
                    }
                    return Ok(());
                }
                self.class(c)
            }
            Declaration::VariableDeclaration(v) => {
                self.var_decl(v)?;
                self.w(";\n");
                Ok(())
            }
            Declaration::TSTypeAliasDeclaration(t) => {
                self.alias(t);
                Ok(())
            }
            Declaration::TSInterfaceDeclaration(t) => {
                self.interface(t);
                Ok(())
            }
            Declaration::TSNamespaceDeclaration(n) => {
                let TSNamespaceDeclarationBody::TSModuleBlock(b) = &n.body else {
                    return Err(format!("cannot print namespace at {:?}", n.span));
                };
                let names: Vec<&str> = b
                    .body
                    .iter()
                    .filter_map(|st| match st {
                        Statement::ExportDeclaration(e) => Some(&e.declaration),
                        _ => st.as_declaration(),
                    })
                    .filter_map(|d| match d {
                        Declaration::FunctionDeclaration(f) => f.id.as_ref(),
                        _ => None,
                    })
                    .map(|id| id.name.as_str())
                    .collect();
                self.w(&format!(
                    "const {} = {{ {} }};\n",
                    n.id.name,
                    names.join(", ")
                ));
                Ok(())
            }
            other => Err(format!("cannot print declaration at {:?}", other.span())),
        }
    }

    fn function(&mut self, f: &Function, top: bool) -> R {
        let awaits = self.awaits;
        if f.r#async {
            self.w("async ");
        }
        if top {
            self.w("function ");
        }
        self.w(if f.generator { "*" } else { "" });
        if let Some(id) = &f.id {
            self.w(&id.name);
        }
        self.params(&f.params)?;
        let Some(body) = &f.body else {
            return Err("function without a body".into());
        };
        self.w(" {\n");
        for s in &body.statements {
            self.stmt(s)?;
        }
        self.w("}\n");
        self.awaits = awaits;
        Ok(())
    }

    fn params(&mut self, ps: &FormalParameters) -> R {
        self.w("(");
        for (k, prm) in ps.items.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            self.keep_shape(&prm.pattern, prm.type_annotation.as_deref());
            self.pattern(&prm.pattern)?;
            if let Some(d) = &prm.initializer {
                self.w(" = ");
                self.expr(d)?;
            }
        }
        if let Some(r) = &ps.rest {
            if !ps.items.is_empty() {
                self.w(", ");
            }
            self.w("...");
            self.pattern(&r.rest.argument)?;
        }
        self.w(")");
        Ok(())
    }

    fn class(&mut self, c: &Class) -> R {
        let Some(id) = &c.id else {
            return Err("class without a name".into());
        };
        let _ = writeln!(
            self.out,
            "function __j_{0}() {{ return [\"class\", {0}]; }}",
            id.name
        );
        let _ = write!(self.out, "class {} ", id.name);
        if let Some(h) = &c.heritage {
            self.w("extends ");
            self.expr(&h.expression)?;
        }
        self.w(" {\n");
        for name in fields_given(c) {
            self.w(name);
            self.w(";\n");
        }
        for el in &c.body.body {
            match el {
                ClassElement::PropertyDefinition(p) => {
                    self.w(if p.r#static { "static " } else { "" });
                    self.member_key(&p.key)?;
                    if let Some(v) = &p.value {
                        self.w(" = ");
                        self.expr(v)?;
                    }
                    self.w(";\n");
                }
                ClassElement::MethodDefinition(m) => self.method(m)?,
                other => return Err(format!("cannot print class member at {:?}", other.span())),
            }
        }
        self.w("}\n");
        Ok(())
    }

    fn member_key(&mut self, key: &PropertyKey) -> R {
        match key {
            PropertyKey::StaticIdentifier(k) => self.w(&k.name),
            PropertyKey::PrivateIdentifier(k) => {
                self.w("#");
                self.w(&k.name);
            }
            PropertyKey::StaticMemberExpression(_) => self.w("[Symbol.iterator]"),
            _ => return Err("a member's name is not a plain name".into()),
        }
        Ok(())
    }

    fn method(&mut self, m: &MethodDefinition) -> R {
        if m.kind == MethodDefinitionKind::Constructor {
            self.w("constructor");
        } else {
            self.w(if m.r#static { "static " } else { "" });
            self.w(if m.value.r#async { "async " } else { "" });
            self.w(if m.value.generator { "*" } else { "" });
            self.w(match m.kind {
                MethodDefinitionKind::Get => "get ",
                MethodDefinitionKind::Set => "set ",
                _ => "",
            });
            self.member_key(&m.key)?;
        }
        self.method_body(&m.value)
    }

    fn method_body(&mut self, f: &Function) -> R {
        let awaits = self.awaits;
        self.params(&f.params)?;
        let Some(body) = &f.body else {
            return Err("method without a body".into());
        };
        self.w(" {\n");
        let own = f.params.items.iter().filter_map(field_given);
        let mut own: Vec<&str> = own.collect();
        let first = body.statements.iter().position(calls_super);
        for (i, s) in body.statements.iter().enumerate() {
            if first.is_none_or(|at| i > at) {
                self.set_given(&mut own);
            }
            self.stmt(s)?;
        }
        self.set_given(&mut own);
        self.w("}\n");
        self.awaits = awaits;
        Ok(())
    }

    fn set_given(&mut self, own: &mut Vec<&str>) {
        for name in own.drain(..) {
            let _ = writeln!(self.out, "this.{name} = {name};");
        }
    }

    fn object_method(&mut self, m: &ObjectMethodProperty) -> R {
        if m.kind != ObjectMethodKind::Method {
            return Err("a getter in an object is not printed".into());
        }
        self.w(if m.value.r#async { "async " } else { "" });
        self.member_key(&m.key)?;
        self.method_body(&m.value)
    }

    fn var_decl(&mut self, v: &VariableDeclaration) -> R {
        self.w(match v.kind {
            _ if self.global => "var ",
            VariableDeclarationKind::Const => "const ",
            _ => "let ",
        });
        for (k, d) in v.declarations.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            self.keep_shape(&d.id, d.type_annotation.as_deref());
            self.pattern(&d.id)?;
            if let Some(init) = &d.init {
                self.w(" = ");
                self.expr(init)?;
            }
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Statement) -> R {
        match s {
            Statement::BlockStatement(b) => {
                self.w("{\n");
                for x in &b.body {
                    self.stmt(x)?;
                }
                self.w("}\n");
            }
            Statement::EmptyStatement(_) => self.w(";\n"),
            Statement::ExpressionStatement(e) => {
                self.expr_stmt(&e.expression)?;
                self.w(";\n");
            }
            Statement::ReturnStatement(r) => {
                self.w("return");
                if let Some(a) = &r.argument {
                    self.w(" ");
                    self.expr(a)?;
                }
                self.w(";\n");
            }
            Statement::IfStatement(i) => {
                self.w("if (");
                self.expr(&i.test)?;
                self.w(") ");
                self.block(&i.consequent)?;
                if let Some(a) = &i.alternate {
                    self.w(" else ");
                    self.block(a)?;
                }
            }
            Statement::WhileStatement(wh) => {
                self.w("while (");
                self.expr(&wh.test)?;
                self.w(") ");
                self.block(&wh.body)?;
            }
            Statement::DoWhileStatement(wh) => {
                self.w("do ");
                self.block(&wh.body)?;
                self.w("while (");
                self.expr(&wh.test)?;
                self.w(");\n");
            }
            Statement::ForStatement(f) => self.for_stmt(f)?,
            Statement::ForOfStatement(f) => {
                let ForStatementLeft::VariableDeclaration(v) = &f.left else {
                    return Err("for-of without a declaration is not printed".into());
                };
                self.w("for (");
                self.var_decl(v)?;
                self.w(" of ");
                self.expr(&f.right)?;
                self.w(") ");
                self.block(&f.body)?;
            }
            Statement::BreakStatement(b) => self.jump("break", b.label.as_ref()),
            Statement::ContinueStatement(c) => self.jump("continue", c.label.as_ref()),
            Statement::SwitchStatement(sw) => self.switch_stmt(sw)?,
            Statement::ThrowStatement(t) => {
                self.w("throw ");
                self.expr(&t.argument)?;
                self.w(";\n");
            }
            Statement::TryStatement(t) => self.try_stmt(t)?,
            Statement::LabeledStatement(l) => {
                self.w(&l.label.name);
                self.w(": ");
                self.stmt(&l.body)?;
            }
            Statement::VariableDeclaration(v) => {
                self.var_decl(v)?;
                self.w(";\n");
            }
            Statement::FunctionDeclaration(_)
            | Statement::ClassDeclaration(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_)
            | Statement::TSNamespaceDeclaration(_) => {
                let Some(d) = s.as_declaration() else {
                    return Err("not a declaration".into());
                };
                self.decl(d)?;
            }
            other => return Err(format!("cannot print statement at {:?}", other.span())),
        }
        Ok(())
    }

    fn try_stmt(&mut self, t: &TryStatement) -> R {
        if t.finalizer.is_some() {
            self.w("try {\n");
        }
        if t.handler.is_some() {
            self.w("try {\n");
        }
        self.stmts(&t.block.body)?;
        let caught = self.name();
        if let Some(h) = &t.handler {
            let _ = write!(self.out, "}} catch ({caught}) {{\n__caught({caught});\n");
            if let Some(p) = &h.param {
                self.w("let ");
                self.pattern(&p.pattern)?;
                let _ = writeln!(self.out, " = {caught};");
            }
            self.w("{\n");
            self.stmts(&h.body.body)?;
            self.w("}\n");
        }
        let Some(last) = &t.finalizer else {
            self.w("}\n");
            return Ok(());
        };
        if t.handler.is_some() {
            self.w("}\n");
        }
        let _ = write!(
            self.out,
            "}} catch ({caught}) {{\nthrow __caught({caught});\n}} finally {{\nif (!__stopped) {{\n"
        );
        self.stmts(&last.body)?;
        self.w("}\n}\n");
        Ok(())
    }

    fn stmts(&mut self, ss: &[Statement]) -> R {
        ss.iter().try_for_each(|s| self.stmt(s))
    }

    fn for_stmt(&mut self, f: &ForStatement) -> R {
        self.w("for (");
        match &f.init {
            None => {}
            Some(ForStatementInit::VariableDeclaration(v)) => self.var_decl(v)?,
            Some(other) => {
                let Some(e) = other.as_expression() else {
                    return Err("for init is not an expression".into());
                };
                self.expr_stmt(e)?;
            }
        }
        self.w("; ");
        if let Some(t) = &f.test {
            self.expr(t)?;
        }
        self.w("; ");
        if let Some(u) = &f.update {
            self.expr_stmt(u)?;
        }
        self.w(") ");
        self.block(&f.body)
    }

    fn jump(&mut self, word: &str, label: Option<&LabelIdentifier>) {
        self.w(word);
        if let Some(l) = label {
            self.w(" ");
            self.w(&l.name);
        }
        self.w(";\n");
    }

    fn switch_stmt(&mut self, sw: &SwitchStatement) -> R {
        self.w("switch (");
        self.expr(&sw.discriminant)?;
        self.w(") {\n");
        for c in &sw.cases {
            match &c.test {
                Some(t) => {
                    self.w("case ");
                    self.expr(t)?;
                    self.w(":\n");
                }
                None => self.w("default:\n"),
            }
            for x in &c.consequent {
                self.stmt(x)?;
            }
        }
        self.w("}\n");
        Ok(())
    }

    fn block(&mut self, s: &Statement) -> R {
        if matches!(s, Statement::BlockStatement(_)) {
            return self.stmt(s);
        }
        self.w("{\n");
        self.stmt(s)?;
        self.w("}\n");
        Ok(())
    }

    fn expr_stmt(&mut self, e: &Expression) -> R {
        match e {
            Expression::AssignmentExpression(a) => {
                let t = self.typed(a.span);
                self.assign(a.operator, &a.left, &a.right, &t)
            }
            Expression::UpdateExpression(u) => {
                let t = self.typed(u.span);
                self.update_target(&u.argument, step(u), None, &t)
            }
            Expression::SequenceExpression(s) => {
                for (k, x) in s.expressions.iter().enumerate() {
                    if k > 0 {
                        self.w(", ");
                    }
                    self.expr_stmt(x)?;
                }
                Ok(())
            }
            Expression::ParenthesizedExpression(p) => self.expr_stmt(&p.expression),
            Expression::UnaryExpression(u) if u.operator == UnaryOperator::Delete => {
                match u.argument.get_inner_expression() {
                    Expression::ComputedMemberExpression(c) => {
                        self.w("delete ");
                        self.on(&c.object, false)?;
                        self.w("[");
                        self.expr(&c.expression)?;
                        self.w("]");
                        Ok(())
                    }
                    e => {
                        self.w("delete ");
                        self.expr(e)
                    }
                }
            }
            other => self.expr(other),
        }
    }

    fn assign(
        &mut self,
        op: AssignmentOperator,
        left: &AssignmentTarget,
        right: &Expression,
        ty: &str,
    ) -> R {
        let Some(target) = left.as_simple_assignment_target() else {
            self.w("(");
            self.target(left)?;
            self.w(" = ");
            self.expr(right)?;
            self.w(")");
            return Ok(());
        };
        if op == AssignmentOperator::Assign {
            return match target {
                SimpleAssignmentTarget::ComputedMemberExpression(c) => {
                    self.w("__set(");
                    self.expr(&c.object)?;
                    self.w(", ");
                    self.expr(&c.expression)?;
                    self.w(", ");
                    self.expr(right)?;
                    self.w(")");
                    Ok(())
                }
                _ => {
                    self.simple_target(target)?;
                    self.w(" = ");
                    self.expr(right)
                }
            };
        }
        if op.is_logical() {
            return self.assign_when(op, target, right);
        }
        let Some(bin) = op.to_binary_operator() else {
            return Err(format!("cannot print assignment operator {}", op.as_str()));
        };
        let Some(helper) = binary_helper(bin) else {
            return Err(format!("cannot print assignment operator {}", op.as_str()));
        };
        self.update_target(target, helper, Some(right), ty)
    }

    fn assign_when(
        &mut self,
        op: AssignmentOperator,
        target: &SimpleAssignmentTarget,
        right: &Expression,
    ) -> R {
        let SimpleAssignmentTarget::ComputedMemberExpression(c) = target else {
            self.simple_target(target)?;
            let _ = write!(self.out, " {} ", op.as_str());
            return self.expr(right);
        };
        self.run_later("__set_when", |s| {
            s.paren(right)?;
            s.w(", ");
            s.expr(&c.object)?;
            s.w(", ");
            s.expr(&c.expression)?;
            let _ = write!(s.out, ", \"{}\"", op.as_str());
            Ok(())
        })
    }

    fn update_target(
        &mut self,
        target: &SimpleAssignmentTarget,
        helper: &str,
        rhs: Option<&Expression>,
        ty: &str,
    ) -> R {
        let (spot, sure) = spot(target)?;
        let x = self.name();
        match spot {
            Spot::Name(n) => {
                let _ = write!(self.out, "{n} = {helper}({}", there(n, sure));
                self.rhs(rhs, ty)
            }
            Spot::Field(object, name) => {
                let field = format!("{x}.{name}");
                let now = there(&field, sure);
                let _ = write!(self.out, "(({x}) => {field} = {helper}({now}");
                self.rhs(rhs, ty)?;
                self.w(")(");
                self.expr(object)?;
                self.w(")");
                Ok(())
            }
            Spot::Element(c) => {
                self.w("__upd(");
                self.expr(&c.object)?;
                self.w(", ");
                self.expr(&c.expression)?;
                let _ = write!(self.out, ", ({x}) => {helper}({}", there(&x, sure));
                self.rhs(rhs, ty)?;
                self.w(")");
                Ok(())
            }
        }
    }

    fn old_value(&mut self, u: &UpdateExpression) -> R {
        let (f, t) = (step(u), self.typed(u.span));
        let (spot, sure) = spot(&u.argument)?;
        let v = self.name();
        let new = format!("{f}({}{t})", there(&v, sure));
        match spot {
            Spot::Name(n) => {
                let _ = write!(self.out, "(({v}) => ({n} = {new}, {v}))({n})");
            }
            Spot::Field(object, name) => {
                let o = self.name();
                let set = format!("(({o}) => (({v}) => ({o}.{name} = {new}, {v}))({o}.{name}))(");
                self.w(&set);
                self.expr(object)?;
                self.w(")");
            }
            Spot::Element(c) => {
                self.w("__upd(");
                self.expr(&c.object)?;
                self.w(", ");
                self.expr(&c.expression)?;
                let _ = write!(self.out, ", ({v}) => {new}, true)");
            }
        }
        Ok(())
    }

    fn rhs(&mut self, rhs: Option<&Expression>, ty: &str) -> R {
        if let Some(r) = rhs {
            self.w(", ");
            self.expr(r)?;
        }
        self.w(ty);
        self.w(")");
        Ok(())
    }

    fn simple_target(&mut self, t: &SimpleAssignmentTarget) -> R {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.w(&id.name);
                Ok(())
            }
            SimpleAssignmentTarget::StaticMemberExpression(m) => {
                self.paren(&m.object)?;
                self.w(".");
                self.w(&m.property.name);
                Ok(())
            }
            SimpleAssignmentTarget::PrivateFieldExpression(p) => {
                self.paren(&p.object)?;
                self.w(".");
                self.w(&private(p));
                Ok(())
            }
            other => Err(format!(
                "cannot print assignment target at {:?}",
                other.span()
            )),
        }
    }

    fn paren(&mut self, e: &Expression) -> R {
        self.w("(");
        self.expr(e)?;
        self.w(")");
        Ok(())
    }

    fn args(&mut self, args: &[Argument]) -> R {
        self.args_then(args, "")
    }

    fn arg(&mut self, a: &Argument) -> R {
        if let Argument::SpreadElement(s) = a {
            self.w("...");
            return self.expr(&s.argument);
        }
        self.expr(a.to_expression())
    }

    fn args_then(&mut self, args: &[Argument], tail: &str) -> R {
        self.w("(");
        for (k, a) in args.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            self.arg(a)?;
        }
        self.w(tail);
        self.w(")");
        Ok(())
    }

    fn expr(&mut self, e: &Expression) -> R {
        let at = e.span();
        let Some(w) = self.turned.get(&(at.start, at.end)).cloned() else {
            return self.plain(e);
        };
        if passes(&w) {
            return self.passed(e, &w);
        }
        let turn = &w[w.len() - 1].turn;
        self.w(match turn {
            Turn::Whole => "__place(",
            Turn::Part => "__loose(",
            _ => "__wide(",
        });
        self.plain(e)?;
        let fields = w.iter().filter_map(|w| match (&w.turn, turn) {
            (Turn::Fields(fields), Turn::Fields(_)) => Some(fields),
            _ => None,
        });
        for f in fields.flatten() {
            self.w(", ");
            self.w(&json_string(f));
        }
        self.w(")");
        Ok(())
    }

    fn passed(&mut self, e: &Expression, turns: &[&TurnAt]) -> R {
        self.w("__pass(");
        self.plain(e)?;
        let at = turns.iter().find_map(|w| match &w.turn {
            Turn::Passed(at) => Some(&at[..]),
            _ => None,
        });
        let gives = turns.iter().any(|w| w.turn == Turn::Gives);
        self.w(&format!(", {:?}, {gives})", at.unwrap_or(&[])));
        Ok(())
    }

    fn plain(&mut self, e: &Expression) -> R {
        match e {
            Expression::ParenthesizedExpression(p) => self.paren(&p.expression)?,
            Expression::NumericLiteral(n) => {
                let t = self.ty(n.span);
                self.literal(n.span, t);
            }
            Expression::BooleanLiteral(b) => self.w(if b.value { "true" } else { "false" }),
            Expression::NullLiteral(_) => self.w("null"),
            Expression::RegExpLiteral(r) => {
                let text = &self.src[r.span.start as usize..r.span.end as usize];
                self.out.push_str(text);
            }
            Expression::StringLiteral(s) => {
                let lit = json_string(s.value.as_str().unwrap_or(""));
                self.w(&lit);
            }
            Expression::TemplateLiteral(t) => self.template(t)?,
            Expression::Identifier(id) if id.name == "Error" => self.w("__Error"),
            Expression::Identifier(id) if id.name == "parseF64" => self.w("__pnum"),
            Expression::Identifier(id) => self.w(&id.name),
            Expression::ThisExpression(_) => self.w("this"),
            Expression::UnaryExpression(u) => self.unary(u)?,
            Expression::BinaryExpression(b) => self.binary(b)?,
            Expression::LogicalExpression(l) => {
                let op = match l.operator {
                    LogicalOperator::And => "&&",
                    LogicalOperator::Or => "||",
                    LogicalOperator::Coalesce => "??",
                };
                self.w("(");
                self.paren(&l.left)?;
                let _ = write!(self.out, " {op} ");
                self.paren(&l.right)?;
                self.w(")");
            }
            Expression::ConditionalExpression(c) => {
                self.w("(");
                self.paren(&c.test)?;
                self.w(" ? ");
                self.paren(&c.consequent)?;
                self.w(" : ");
                self.paren(&c.alternate)?;
                self.w(")");
            }
            Expression::ChainExpression(c) => self.chain(c)?,
            Expression::StaticMemberExpression(m) => self.member(m)?,
            Expression::PrivateFieldExpression(p) => self.private_member(p)?,
            Expression::ComputedMemberExpression(c) => self.index(c)?,
            Expression::CallExpression(c) => self.call(c)?,
            Expression::NewExpression(n) if is_named(&n.callee, "Array") => {
                self.w("__places");
                self.args(&n.arguments)?;
            }
            Expression::NewExpression(n) => {
                self.w("(new ");
                self.expr(&n.callee)?;
                self.args(&n.arguments)?;
                self.w(")");
            }
            Expression::AwaitExpression(a) => {
                self.awaits += 1;
                self.w("(await ");
                self.expr(&a.argument)?;
                self.w(")");
            }
            Expression::YieldExpression(y) => {
                self.w(if y.delegate { "(yield* " } else { "(yield " });
                if let Some(x) = &y.argument {
                    self.expr(x)?;
                }
                self.w(")");
            }
            Expression::TSNonNullExpression(x) => {
                self.w("__there(");
                self.expr(&x.expression)?;
                self.w(")");
            }
            Expression::TSAsExpression(x) => self.cast(x)?,
            Expression::TSSatisfiesExpression(x) => self.paren(&x.expression)?,
            Expression::ObjectExpression(o) => self.object(o)?,
            Expression::ArrowFunctionExpression(f) => self.arrow(f)?,
            Expression::ArrayExpression(a) => self.array(a)?,
            Expression::UpdateExpression(u) if !u.prefix => self.old_value(u)?,
            Expression::AssignmentExpression(_) | Expression::UpdateExpression(_) => {
                self.w("(");
                self.expr_stmt(e)?;
                self.w(")");
            }
            other => return Err(format!("cannot print expression at {:?}", other.span())),
        }
        Ok(())
    }
}

impl Printer<'_> {
    fn unary(&mut self, u: &UnaryExpression) -> R {
        match u.operator {
            UnaryOperator::UnaryNegation => {
                if let Expression::NumericLiteral(n) = u.argument.get_inner_expression() {
                    self.w("(-");
                    let t = self.ty(u.span);
                    self.literal(n.span, t);
                    self.w(")");
                } else {
                    self.w("__neg(");
                    self.expr(&u.argument)?;
                    let t = self.typed(u.span);
                    self.w(&t);
                    self.w(")");
                }
            }
            UnaryOperator::Typeof => {
                self.w("__typeof(");
                self.expr(&u.argument)?;
                self.w(")");
            }
            UnaryOperator::LogicalNot => {
                self.w("(!");
                self.paren(&u.argument)?;
                self.w(")");
            }
            UnaryOperator::BitwiseNot => {
                self.w("__not(");
                self.expr(&u.argument)?;
                let t = self.typed(u.span);
                self.w(&t);
                self.w(")");
            }
            other => return Err(format!("cannot print unary {}", other.as_str())),
        }
        Ok(())
    }

    fn binary(&mut self, b: &BinaryExpression) -> R {
        if let Some(h) = binary_helper(b.operator) {
            let _ = write!(self.out, "{h}(");
            self.expr(&b.left)?;
            self.w(", ");
            self.expr(&b.right)?;
            let t = self.typed(b.span);
            self.w(&t);
            self.w(")");
            return Ok(());
        }
        let sides = [&b.left, &b.right].map(Expression::get_inner_expression);
        let by_null = sides
            .iter()
            .any(|e| matches!(e, Expression::NullLiteral(_)));
        let op = match b.operator {
            BinaryOperator::StrictEquality if by_null => "==",
            BinaryOperator::StrictInequality if by_null => "!=",
            BinaryOperator::StrictEquality => "===",
            BinaryOperator::StrictInequality => "!==",
            BinaryOperator::Equality => "==",
            BinaryOperator::Inequality => "!=",
            BinaryOperator::LessThan => "<",
            BinaryOperator::LessEqualThan => "<=",
            BinaryOperator::GreaterThan => ">",
            BinaryOperator::GreaterEqualThan => ">=",
            BinaryOperator::Instanceof => "instanceof",
            BinaryOperator::In => "in",
            other => return Err(format!("cannot print binary {}", other.as_str())),
        };
        self.w("(");
        self.side(&b.left)?;
        let _ = write!(self.out, " {op} ");
        self.side(&b.right)?;
        self.w(")");
        Ok(())
    }

    fn side(&mut self, e: &Expression) -> R {
        match e.get_inner_expression() {
            Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::PrivateFieldExpression(_) => {
                self.w("__none(");
                self.expr(e)?;
                self.w(")");
                Ok(())
            }
            _ => self.paren(e),
        }
    }

    fn chain(&mut self, c: &ChainExpression) -> R {
        self.run_later("__chain", |s| {
            s.w("(");
            match &c.expression {
                ChainElement::CallExpression(c) => s.call(c)?,
                ChainElement::StaticMemberExpression(m) => s.member(m)?,
                ChainElement::PrivateFieldExpression(p) => s.private_member(p)?,
                ChainElement::ComputedMemberExpression(c) => s.index(c)?,
                ChainElement::TSNonNullExpression(x) => {
                    s.expr(&x.expression)?;
                    s.w("), true");
                    return Ok(());
                }
            }
            s.w(")");
            Ok(())
        })
    }

    fn on(&mut self, e: &Expression, optional: bool) -> R {
        self.w(if optional { "__cut(" } else { "(" });
        self.expr(e)?;
        self.w(")");
        Ok(())
    }

    fn member(&mut self, m: &StaticMemberExpression) -> R {
        let whole = match m.property.name.as_str() {
            "MAX_SAFE_INTEGER" => Some("9007199254740991n"),
            "MIN_SAFE_INTEGER" => Some("(-9007199254740991n)"),
            _ => None,
        };
        if let Some(whole) = whole
            && self.ty(m.span).is_none()
        {
            self.w(whole);
        } else if m.property.name == "length" {
            self.w("__len(");
            self.on(&m.object, m.optional)?;
            self.w(")");
        } else {
            self.on(&m.object, m.optional)?;
            self.w(".");
            self.w(&m.property.name);
        }
        Ok(())
    }

    fn private_member(&mut self, p: &PrivateFieldExpression) -> R {
        self.on(&p.object, p.optional)?;
        self.w(".");
        self.w(&private(p));
        Ok(())
    }

    fn index(&mut self, c: &ComputedMemberExpression) -> R {
        self.w("__get(");
        self.on(&c.object, c.optional)?;
        self.w(", ");
        self.expr(&c.expression)?;
        self.w(")");
        Ok(())
    }

    fn together(&mut self, args: &[Argument]) -> R {
        let list = args.first().and_then(Argument::as_expression);
        match list.map(Expression::get_inner_expression) {
            Some(Expression::ArrayExpression(l)) => {
                self.w("__all([");
                for x in &l.elements {
                    self.w("() => ");
                    let x = x.as_expression().ok_or("a call in each place")?;
                    self.paren(x)?;
                    self.w(", ");
                }
                self.w("])");
            }
            Some(Expression::CallExpression(each)) => {
                let Expression::StaticMemberExpression(m) = &each.callee else {
                    return Err("only `map` gives calls to wait for".into());
                };
                self.w("__all_of(");
                let make = if is_named(&m.object, "Array") {
                    self.w("__from(");
                    self.arg(each.arguments.first().ok_or("`from` takes a list")?)?;
                    self.w(")");
                    each.arguments.get(1)
                } else {
                    self.expr(&m.object)?;
                    each.arguments.first()
                };
                self.w(", ");
                self.arg(make.ok_or("a function begins each call")?)?;
                self.w(")");
            }
            _ => return Err("`Promise.all` takes a list".into()),
        }
        Ok(())
    }

    fn call(&mut self, c: &CallExpression) -> R {
        if let Expression::StaticMemberExpression(m) = &c.callee
            && is_named(&m.object, "Promise")
        {
            return self.together(&c.arguments);
        }
        if let Expression::StaticMemberExpression(m) = &c.callee
            && is_named(&m.object, "Array")
        {
            self.w(match &m.property.name[..] {
                "isArray" => "Array.isArray",
                _ => "__from",
            });
            return self.args(&c.arguments);
        }
        if let Expression::StaticMemberExpression(m) = &c.callee
            && !is_named(&m.object, "Object")
            && (ARRAY_METHODS.contains(&m.property.name.as_str())
                || STRING_METHODS.contains(&m.property.name.as_str()))
        {
            if ARRAY_METHODS.contains(&m.property.name.as_str()) {
                self.w("__arr(");
            } else {
                self.w("__str(");
            }
            self.on(&m.object, m.optional)?;
            let _ = write!(self.out, ", \"{}\", [", m.property.name);
            for (k, a) in c.arguments.iter().enumerate() {
                if k > 0 {
                    self.w(", ");
                }
                self.arg(a)?;
            }
            self.w("])");
            return Ok(());
        }
        if let Expression::StaticMemberExpression(m) = &c.callee
            && NUMBER_TEXT.contains(&m.property.name.as_str())
        {
            return self.number_text(m, &c.arguments);
        }
        if c.optional {
            self.on(&c.callee, true)?;
            return self.args(&c.arguments);
        }
        let ty = self.ty(c.span);
        match &c.callee {
            Expression::Identifier(id) if id.name == "parseJson" => return self.parse_json(c),
            Expression::StaticMemberExpression(m) if is_named(&m.object, "JSON") => {
                return self.json_text(&c.arguments);
            }
            Expression::Identifier(id) if id.name == "idiv" => {
                self.w("idiv");
                let t = self.typed(c.span);
                return self.args_then(&c.arguments, &t);
            }
            Expression::Identifier(id) => self.w(match id.name.as_str() {
                "String" if self.arg_is_f32(&c.arguments) => "__f32s",
                "parseI64" => "__pint",
                "parseF64" => "__pnum",
                "parseRegExp" => "__pread",
                n => n,
            }),
            Expression::Super(_) => self.w("super"),
            Expression::StaticMemberExpression(m)
                if ty != Some("f32")
                    && is_named(&m.object, "Math")
                    && matches!(m.property.name.as_str(), "min" | "max" | "abs" | "sign") =>
            {
                return self.math(&m.property.name, c);
            }
            Expression::StaticMemberExpression(m) if is_named(&m.object, "console") => {
                return self.console(&m.property.name, &c.arguments);
            }
            Expression::StaticMemberExpression(m) if let Some(space) = space(&m.object) => {
                self.w(space);
                self.w(&m.property.name);
            }
            Expression::StaticMemberExpression(m)
                if ty == Some("f32") && is_named(&m.object, "Math") =>
            {
                let _ = write!(self.out, "Math.fround(Math.{}", m.property.name);
                self.args(&c.arguments)?;
                self.w(")");
                return Ok(());
            }
            Expression::StaticMemberExpression(m) => {
                self.on(&m.object, m.optional)?;
                self.w(".");
                self.w(&m.property.name);
            }
            Expression::PrivateFieldExpression(p) => self.private_member(p)?,
            Expression::ComputedMemberExpression(m) => self.index(m)?,
            f @ (Expression::ParenthesizedExpression(_)
            | Expression::TSNonNullExpression(_)
            | Expression::CallExpression(_)) => {
                self.expr(f)?;
            }
            other => return Err(format!("cannot print callee at {:?}", other.span())),
        }
        self.args(&c.arguments)
    }

    fn number_text(&mut self, m: &StaticMemberExpression, args: &[Argument]) -> R {
        self.w("__number_text(");
        self.on(&m.object, m.optional)?;
        let _ = write!(self.out, ", \"{}\", [", m.property.name);
        for a in args {
            self.arg(a)?;
            self.w(", ");
        }
        let t = self.typed(m.object.span());
        let _ = write!(self.out, "]{t})");
        Ok(())
    }

    fn math(&mut self, name: &str, c: &CallExpression) -> R {
        let t = self.typed(c.span);
        let _ = write!(self.out, "__math.{name}");
        if matches!(name, "abs" | "sign") {
            return self.args_then(&c.arguments, &t);
        }
        self.w("([");
        for a in &c.arguments {
            self.arg(a)?;
            self.w(", ");
        }
        let _ = write!(self.out, "]{t})");
        Ok(())
    }

    fn console(&mut self, level: &str, args: &[Argument]) -> R {
        let _ = write!(self.out, "console.{level}(");
        for a in args {
            let single = self.ty(a.span()) == Some("f32");
            self.w(if single { "__f32s(" } else { "__shown(" });
            self.arg(a)?;
            self.w("), ");
        }
        self.w(")");
        Ok(())
    }

    fn arg_is_f32(&self, args: &[Argument]) -> bool {
        args.first()
            .is_some_and(|a| self.ty(a.span()) == Some("f32"))
    }

    fn arrow(&mut self, f: &ArrowFunctionExpression) -> R {
        let awaits = self.awaits;
        self.w(if f.r#async { "(async " } else { "(" });
        self.params(&f.params)?;
        self.w(" => ");
        match &f.body {
            ArrowFunctionBody::FunctionBody(b) => {
                self.w("{\n");
                for s in &b.statements {
                    self.stmt(s)?;
                }
                self.w("}");
            }
            e => {
                let Some(e) = e.as_expression() else {
                    return Err("arrow body is not printed".into());
                };
                self.paren(e)?;
            }
        }
        self.w(")");
        self.awaits = awaits;
        Ok(())
    }

    fn run_later(&mut self, call: &str, run: impl FnOnce(&mut Self) -> R) -> R {
        let (at, awaits) = (self.out.len(), self.awaits);
        run(self)?;
        let (before, name, thunk) = match self.awaits > awaits {
            true => ("(await ", format!("{call}_later("), "async () => "),
            false => ("(", format!("{call}("), "() => "),
        };
        let made = self.out.split_off(at);
        let _ = write!(self.out, "{before}{name}{thunk}{made}))");
        Ok(())
    }

    fn template(&mut self, t: &TemplateLiteral) -> R {
        self.w("`");
        for (k, q) in t.quasis.iter().enumerate() {
            self.w(q.value.raw.as_str());
            if let Some(e) = t.expressions.get(k) {
                let single = self.ty(e.span()) == Some("f32");
                self.w(if single { "${__f32s(" } else { "${" });
                self.expr(e)?;
                self.w(if single { ")}" } else { "}" });
            }
        }
        self.w("`");
        Ok(())
    }

    fn object(&mut self, o: &ObjectExpression) -> R {
        self.w("({");
        for (k, p) in o.properties.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            let p = match p {
                ObjectPropertyKind::ObjectProperty(p) => p,
                ObjectPropertyKind::SpreadProperty(s) => {
                    self.w("...__there_in");
                    self.paren(&s.argument)?;
                    continue;
                }
                ObjectPropertyKind::MethodProperty(m) => {
                    self.object_method(m)?;
                    continue;
                }
            };
            match &p.key {
                PropertyKey::StaticIdentifier(id) => self.w(&id.name),
                PropertyKey::StaticStringLiteral(s) => {
                    let lit = json_string(s.value.as_str().unwrap_or(""));
                    self.w(&lit);
                }
                other if let Some(n) = number_key(other) => {
                    let _ = write!(self.out, "[{n}]");
                }
                other => {
                    let Some(e) = other.as_expression() else {
                        return Err(format!("cannot print key at {:?}", other.span()));
                    };
                    self.w("[");
                    self.expr(e)?;
                    self.w("]");
                }
            }
            self.w(": ");
            self.expr(&p.value)?;
        }
        self.w("})");
        Ok(())
    }

    fn array(&mut self, a: &ArrayExpression) -> R {
        self.w("[");
        for (k, el) in a.elements.iter().enumerate() {
            if k > 0 {
                self.w(", ");
            }
            if let ArrayExpressionElement::SpreadElement(s) = el {
                self.w("...");
                self.paren(&s.argument)?;
                continue;
            }
            let Some(x) = el.as_expression() else {
                return Err("hole in an array is not printed".into());
            };
            self.expr(x)?;
        }
        self.w("]");
        Ok(())
    }
}

fn space(e: &Expression) -> Option<&'static str> {
    let Expression::Identifier(id) = e else {
        return None;
    };
    match id.name.as_str() {
        "Number" => Some("__number."),
        "String" => Some("__text."),
        "Object" => Some("__object."),
        _ => None,
    }
}

fn is_named(e: &Expression, name: &str) -> bool {
    matches!(e, Expression::Identifier(id) if id.name == name)
}

const ARRAY_METHODS: [&str; 27] = [
    "map",
    "filter",
    "forEach",
    "some",
    "every",
    "find",
    "findIndex",
    "reduce",
    "sort",
    "toSorted",
    "at",
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "toSpliced",
    "with",
    "concat",
    "flat",
    "flatMap",
    "findLast",
    "findLastIndex",
    "reduceRight",
    "keys",
    "values",
    "entries",
];

const NUMBER_TEXT: [&str; 3] = ["toExponential", "toPrecision", "toString"];

const STRING_METHODS: [&str; 29] = [
    "exec",
    "test",
    "match",
    "matchAll",
    "search",
    "charAt",
    "charCodeAt",
    "codePointAt",
    "replace",
    "replaceAll",
    "toFixed",
    "includes",
    "startsWith",
    "endsWith",
    "indexOf",
    "slice",
    "trim",
    "trimStart",
    "trimEnd",
    "split",
    "padStart",
    "padEnd",
    "repeat",
    "toLowerCase",
    "toUpperCase",
    "join",
    "lastIndexOf",
    "localeCompare",
    "fill",
];

fn step(u: &UpdateExpression) -> &'static str {
    match u.operator {
        UpdateOperator::Increment => "__inc",
        UpdateOperator::Decrement => "__dec",
    }
}

fn binary_helper(op: BinaryOperator) -> Option<&'static str> {
    match op {
        BinaryOperator::Addition => Some("__add"),
        BinaryOperator::Subtraction => Some("__sub"),
        BinaryOperator::Multiplication => Some("__mul"),
        BinaryOperator::Division => Some("__div"),
        BinaryOperator::Remainder => Some("__rem"),
        BinaryOperator::Exponential => Some("__pow"),
        BinaryOperator::ShiftLeft => Some("__shl"),
        BinaryOperator::ShiftRight => Some("__shr"),
        BinaryOperator::BitwiseAnd => Some("__and"),
        BinaryOperator::BitwiseOR => Some("__or"),
        BinaryOperator::BitwiseXOR => Some("__xor"),
        _ => None,
    }
}

fn number_key(key: &PropertyKey) -> Option<f64> {
    match key {
        PropertyKey::StaticNumericLiteral(n) => Some(n.value),
        PropertyKey::UnaryExpression(u) => match u.argument.get_inner_expression() {
            Expression::NumericLiteral(n) => Some(-n.value),
            _ => None,
        },
        _ => None,
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
