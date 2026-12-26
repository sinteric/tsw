use std::collections::HashMap;

use oxc_allocator::{Allocator, Box as Boxed, ReplaceWith, Vec as List};
use oxc_ast::ast::{
    AssignmentTarget, BindingIdentifier, BindingPattern, Class, ClassElement, Declaration,
    Expression, Function, FunctionType, IdentifierReference, MethodDefinition,
    MethodDefinitionKind, NewExpression, Program, PropertyDefinition, PropertyKey,
    SimpleAssignmentTarget, Statement, StaticMemberExpression, TSAccessibility,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_semantic::{ScopeFlags, Semantic};
use oxc_span::{GetSpan, Span};
use oxc_str::Ident;

use crate::compiler::{CompileError, R, err_rule, err_rule_fix};
use crate::syntax::unparen;

const RULE: &str = "static-members";

struct Owner {
    name: String,
    span: Span,
    base: Option<usize>,
    members: HashMap<String, bool>,
}

#[derive(Default)]
pub(crate) struct Statics {
    owners: Vec<Owner>,
    uses: HashMap<Span, usize>,
}

fn class_of<'b, 'a>(st: &'b Statement<'a>) -> Option<&'b Class<'a>> {
    let class = match st {
        Statement::ClassDeclaration(c) => c,
        Statement::ExportDeclaration(x) => match &x.declaration {
            Declaration::ClassDeclaration(c) => c,
            _ => return None,
        },
        _ => return None,
    };
    (!class.declare).then_some(&**class)
}

fn class_in<'b, 'a>(st: &'b mut Statement<'a>) -> Option<&'b mut Class<'a>> {
    let class = match st {
        Statement::ClassDeclaration(c) => c,
        Statement::ExportDeclaration(x) => match &mut x.declaration {
            Declaration::ClassDeclaration(c) => c,
            _ => return None,
        },
        _ => return None,
    };
    (!class.declare).then_some(&mut **class)
}

fn key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(k) => Some(k.name.to_string()),
        PropertyKey::PrivateIdentifier(k) => Some(format!("#{}", k.name)),
        _ => None,
    }
}

fn is_static(el: &ClassElement<'_>) -> bool {
    match el {
        ClassElement::MethodDefinition(m) => m.r#static,
        ClassElement::PropertyDefinition(p) => p.r#static,
        ClassElement::AccessorProperty(p) => p.r#static,
        ClassElement::StaticBlock(_) => true,
        ClassElement::TSIndexSignature(s) => s.r#static,
    }
}

fn is_private(name: &str, access: Option<TSAccessibility>) -> bool {
    name.starts_with('#') || access == Some(TSAccessibility::Private)
}

impl Statics {
    pub(crate) fn of(program: &Program<'_>, sem: &Semantic<'_>) -> Statics {
        let mut all = Statics::default();
        for class in program.body.iter().filter_map(class_of) {
            let Some(id) = &class.id else { continue };
            let mut members = HashMap::new();
            for el in class.body.body.iter().filter(|el| is_static(el)) {
                let (key, access) = match el {
                    ClassElement::MethodDefinition(m) => (&m.key, m.accessibility),
                    ClassElement::PropertyDefinition(p) => (&p.key, p.accessibility),
                    _ => continue,
                };
                if let Some(name) = key_name(key) {
                    let private = is_private(&name, access);
                    members.insert(name, private);
                }
            }
            let at = all.owners.len();
            let symbol = id.symbol_id();
            for r in sem.scoping().get_resolved_references(symbol) {
                all.uses.insert(sem.reference_span(r), at);
            }
            let base = class.heritage.as_ref().and_then(|h| {
                let Expression::Identifier(id) = unparen(&h.expression) else {
                    return None;
                };
                all.uses.get(&id.span).copied().filter(|b| *b < at)
            });
            all.owners.push(Owner {
                name: id.name.to_string(),
                span: class.span,
                base,
                members,
            });
        }
        all
    }

    fn find(&self, class: usize, name: &str) -> Option<(&Owner, bool)> {
        let mut at = Some(class);
        while let Some(i) = at {
            let owner = &self.owners[i];
            if let Some(private) = owner.members.get(name) {
                return Some((owner, *private));
            }
            at = owner.base;
        }
        None
    }
}

pub(crate) fn moved_out<'a>(
    program: &mut Program<'a>,
    statics: &Statics,
    alloc: &'a Allocator,
) -> R<()> {
    let mut names = Names {
        statics,
        alloc,
        build: AstBuilder::new(alloc),
        told: None,
        this: None,
        method: None,
        class: None,
    };
    names.visit_program(program);
    if let Some(e) = names.told {
        return Err(e);
    }
    let build = AstBuilder::new(alloc);
    let own = std::mem::replace(&mut program.body, List::new_in(&alloc));
    let mut at = 0;
    for mut st in own {
        let mut out = vec![];
        if let Some(class) = class_in(&mut st)
            && class.id.is_some()
        {
            let owner = &statics.owners[at];
            at += 1;
            let elements = std::mem::replace(&mut class.body.body, List::new_in(&alloc));
            for el in elements {
                if is_static(&el) {
                    one_place(&el, owner, statics)?;
                    out.push(statement(el, owner, alloc, &build)?);
                } else {
                    class.body.body.push(el);
                }
            }
        }
        program.body.push(st);
        program.body.extend(out);
    }
    Ok(())
}

fn full_name<'a>(owner: &Owner, name: &str, alloc: &'a Allocator) -> Ident<'a> {
    Ident::from_strs_array_in([&owner.name, ".", name], &alloc)
}

fn one_place(el: &ClassElement<'_>, owner: &Owner, statics: &Statics) -> R<()> {
    let name = el.property_key().and_then(key_name);
    let hidden = |n: &String| n.starts_with('#');
    let Some(name) = name.filter(|n| !hidden(n)) else {
        return Ok(());
    };
    let Some((base, _)) = owner.base.and_then(|b| statics.find(b, &name)) else {
        return Ok(());
    };
    err_rule(
        el.span(),
        RULE,
        format!(
            "{} has a static `{name}` already, and its own static members would go on using that one: give this one another name",
            base.name
        ),
    )
}

fn plain(span: Span, access: Option<TSAccessibility>, decorated: bool) -> R<()> {
    if access == Some(TSAccessibility::Protected) {
        return err_rule(
            span,
            "plain-members",
            "`protected` is not supported: use `private`",
        );
    }
    if decorated {
        return err_rule(span, "plain-members", "decorators are not supported");
    }
    Ok(())
}

fn statement<'a>(
    el: ClassElement<'a>,
    owner: &Owner,
    alloc: &'a Allocator,
    build: &AstBuilder<'a>,
) -> R<Statement<'a>> {
    match el {
        ClassElement::MethodDefinition(m) => method(m, owner, alloc, build),
        ClassElement::PropertyDefinition(p) => constant(p, owner, alloc, build),
        el => err_rule(
            el.span(),
            RULE,
            "a static member is a method or a `static readonly` constant",
        ),
    }
}

fn method<'a>(
    mut m: Boxed<'a, MethodDefinition<'a>>,
    owner: &Owner,
    alloc: &'a Allocator,
    build: &AstBuilder<'a>,
) -> R<Statement<'a>> {
    if m.kind != MethodDefinitionKind::Method {
        return err_rule(
            m.span,
            RULE,
            "a static getter or setter is not supported: write a static method, or `static readonly` for a fixed value",
        );
    }
    plain(m.span, m.accessibility, !m.decorators.is_empty())?;
    let Some(name) = key_name(&m.key) else {
        return err_rule(
            m.span,
            "plain-members",
            "method names must be plain identifiers",
        );
    };
    let name = full_name(owner, &name, alloc);
    m.value.id = Some(BindingIdentifier::new(m.key.span(), name, build));
    m.value.r#type = FunctionType::FunctionDeclaration;
    Ok(Statement::FunctionDeclaration(m.unbox().value))
}

fn constant<'a>(
    p: Boxed<'a, PropertyDefinition<'a>>,
    owner: &Owner,
    alloc: &'a Allocator,
    build: &AstBuilder<'a>,
) -> R<Statement<'a>> {
    let p = p.unbox();
    plain(
        p.span,
        p.accessibility,
        p.declare || !p.decorators.is_empty(),
    )?;
    let at = p.key.span();
    let Some(name) = key_name(&p.key) else {
        return err_rule(
            p.span,
            "plain-members",
            "a field's name is a plain name, not one that is computed",
        );
    };
    if !p.readonly {
        return err_rule_fix(
            p.span,
            RULE,
            "a static field is a constant, since nothing that changes is kept between calls: write `static readonly`",
            Some((Span::empty(at.start), "readonly ".to_owned())),
        );
    }
    if p.value.is_none() {
        return err_rule(
            p.span,
            RULE,
            format!(
                "`{name}` is a constant: give it its value here, `static readonly {name} = ...`"
            ),
        );
    }
    let id = BindingIdentifier::new(at, full_name(owner, &name, alloc), build);
    let id = BindingPattern::BindingIdentifier(Boxed::new_in(id, &alloc));
    let one = VariableDeclarator::new(p.span, id, p.type_annotation, p.value, false, build);
    let mut all = List::new_in(&alloc);
    all.push(one);
    let kind = VariableDeclarationKind::Const;
    let made = VariableDeclaration::new(p.span, kind, all, false, build);
    Ok(Statement::VariableDeclaration(Boxed::new_in(made, &alloc)))
}

struct Names<'b, 'a> {
    statics: &'b Statics,
    alloc: &'a Allocator,
    build: AstBuilder<'a>,
    told: Option<CompileError>,
    this: Option<usize>,
    method: Option<usize>,
    class: Option<usize>,
}

impl<'a> Names<'_, 'a> {
    fn class_at(&self, on: &Expression<'a>) -> Option<usize> {
        match unparen(on) {
            Expression::Identifier(id) => self.statics.uses.get(&id.span).copied(),
            Expression::ThisExpression(_) => self.this,
            _ => None,
        }
    }

    fn named(&mut self, m: &StaticMemberExpression<'a>) -> Option<IdentifierReference<'a>> {
        let class = self.class_at(&m.object)?;
        let name = m.property.name.as_str();
        let shown = &self.statics.owners[class].name;
        let r = match self.statics.find(class, name) {
            None => err_rule(
                m.span,
                "known-field",
                format!("the class `{shown}` has no static member `{name}`"),
            ),
            Some((owner, true)) if !owner.span.contains_inclusive(m.span) => err_rule(
                m.span,
                "private-stays-inside",
                format!("`{name}` is private to {}", owner.name),
            ),
            Some((owner, _)) => Ok(full_name(owner, name, self.alloc)),
        };
        match r {
            Ok(name) => Some(IdentifierReference::new(m.span, name, &self.build)),
            Err(e) => {
                self.told.get_or_insert(e);
                None
            }
        }
    }
}

macro_rules! named {
    ($self:ident, $it:ident, $kind:ident, $to:ident) => {
        if let $kind::StaticMemberExpression(m) = &*$it
            && let Some(id) = $self.named(m)
        {
            let id = Boxed::new_in(id, &$self.alloc);
            $it.replace_with(|_| $kind::$to(id));
        }
    };
}

impl<'a> VisitMut<'a> for Names<'_, 'a> {
    fn visit_new_expression(&mut self, it: &mut NewExpression<'a>) {
        if let (Expression::ThisExpression(on), Some(class)) = (&it.callee, self.this) {
            let name = &self.statics.owners[class].name;
            let told: R<()> = err_rule_fix(
                on.span,
                RULE,
                format!("write the class that is made: `new {name}(...)`"),
                Some((on.span, name.clone())),
            );
            self.told = self.told.take().or(told.err());
        }
        walk_mut::walk_new_expression(self, it);
    }

    fn visit_expression(&mut self, it: &mut Expression<'a>) {
        named!(self, it, Expression, Identifier);
        walk_mut::walk_expression(self, it);
    }

    fn visit_simple_assignment_target(&mut self, it: &mut SimpleAssignmentTarget<'a>) {
        named!(self, it, SimpleAssignmentTarget, AssignmentTargetIdentifier);
        walk_mut::walk_simple_assignment_target(self, it);
    }

    fn visit_assignment_target(&mut self, it: &mut AssignmentTarget<'a>) {
        named!(self, it, AssignmentTarget, AssignmentTargetIdentifier);
        walk_mut::walk_assignment_target(self, it);
    }

    fn visit_class(&mut self, it: &mut Class<'a>) {
        let owners = &self.statics.owners;
        let at = owners.iter().position(|o| o.span == it.span);
        let was = std::mem::replace(&mut self.class, at);
        walk_mut::walk_class(self, it);
        self.class = was;
    }

    fn visit_method_definition(&mut self, it: &mut MethodDefinition<'a>) {
        self.method = self.class.filter(|_| it.r#static);
        walk_mut::walk_method_definition(self, it);
    }

    fn visit_property_definition(&mut self, it: &mut PropertyDefinition<'a>) {
        let own = self.class.filter(|_| it.r#static);
        let was = std::mem::replace(&mut self.this, own);
        walk_mut::walk_property_definition(self, it);
        self.this = was;
    }

    fn visit_function(&mut self, it: &mut Function<'a>, flags: ScopeFlags) {
        let own = self.method.take();
        let was = std::mem::replace(&mut self.this, own);
        walk_mut::walk_function(self, it, flags);
        self.this = was;
    }
}
