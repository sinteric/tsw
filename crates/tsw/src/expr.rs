use std::collections::HashMap;

use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, BinaryExpression, BinaryOperator, CallExpression,
    Expression, LogicalExpression, LogicalOperator, ObjectExpression, ObjectPropertyKind,
    PropertyKey, UnaryOperator,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::closures::is_array_method;
use crate::cx::{Cx, Typed};
use crate::layout::{F_ALLOC, F_RESERVE, F_SIZE, F_VPUSH, TID_RAW, ZERO_ADDR, ma};
use crate::syntax::{and_nonnull, flexible, ident_of, kind_test, or_isnull, unparen};
use crate::types::{Label, Ro, Ty};
use crate::{CompileError, R, err};

impl<'s> Cx<'s> {
    pub(crate) fn field(&self, ot: &Ty, name: &str, span: Span) -> R<(u32, Ty)> {
        let fs = match ot {
            Ty::Struct(i, _) => &self.structs[*i].fields,
            Ty::Variant(u, v, _) => &self.unions[*u].variants[*v].fields,
            Ty::Union(u, _) => {
                return err(
                    span,
                    format!(
                        "{} may be any kind: switch on `.kind` before reading `.{name}`",
                        self.unions[*u].name
                    ),
                );
            }
            Ty::Null(_) => {
                return err(
                    span,
                    format!("{} may be null: check `!== null` first", self.ty_name(ot)),
                );
            }
            _ => return err(span, format!("{} has no field `{name}`", self.ty_name(ot))),
        };
        let base = if matches!(ot, Ty::Variant(..)) { 8 } else { 0 };
        match fs.iter().position(|(n, _)| n == name) {
            Some(p) if ot.parts_readonly() => Ok((base + 8 * p as u32, fs[p].1.deep())),
            Some(p) => Ok((base + 8 * p as u32, fs[p].1.clone())),
            None => err(span, format!("{} has no field `{name}`", self.ty_name(ot))),
        }
    }

    pub(crate) fn load(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::I64 => self.e(I::I64Load(ma(off, 3))),
            Ty::F64 => self.e(I::F64Load(ma(off, 3))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    pub(crate) fn store(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::I64 => self.e(I::I64Store(ma(off, 3))),
            Ty::F64 => self.e(I::F64Store(ma(off, 3))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    pub(crate) fn assignable(&self, from: &Ty, to: &Ty) -> bool {
        if from == to {
            return true;
        }
        match (from, to) {
            (Ty::Struct(a, f), Ty::Struct(b, t)) => {
                a == b && self.ro_fits(*f, *t, &self.structs[*a].fields)
            }
            (Ty::Union(a, f), Ty::Union(b, t)) => {
                a == b
                    && self.unions[*a]
                        .variants
                        .iter()
                        .all(|v| self.ro_fits(*f, *t, &v.fields))
            }
            (Ty::Variant(u, v, f), Ty::Variant(w, x, t)) => {
                u == w && v == x && self.ro_fits(*f, *t, &self.unions[*u].variants[*v].fields)
            }
            (Ty::Variant(u, v, f), Ty::Union(w, t)) => {
                u == w && self.ro_fits(*f, *t, &self.unions[*u].variants[*v].fields)
            }
            (Ty::Array(a, f), Ty::Array(b, t)) => {
                if *t {
                    a.plain() == b.plain() && self.assignable(a, b)
                } else {
                    !*f && a == b
                }
            }
            (Ty::NullLit, Ty::Null(_)) => true,
            (Ty::Null(a), Ty::Null(b)) => self.assignable(a, b),
            (f, Ty::Null(t)) => self.assignable(f, t),
            _ => false,
        }
    }

    fn ro_fits(&self, from: Ro, to: Ro, fields: &[(String, Ty)]) -> bool {
        from <= to || (from == Ro::Parts && to == Ro::Mut && self.flat(fields))
    }

    pub(crate) fn flat(&self, fields: &[(String, Ty)]) -> bool {
        fields.iter().all(|(_, t)| t.deep() == *t)
    }

    pub(crate) fn coerce(&mut self, from: &Ty, to: &Ty) {
        match (from, to) {
            (Ty::NullLit, Ty::Null(t)) => {
                if !t.is_ptr() {
                    match t.scalar_vt().unwrap() {
                        ValType::I64 => self.e(I::I64Const(0)),
                        ValType::F64 => self.e(I::F64Const(0.0.into())),
                        _ => self.e(I::I32Const(0)),
                    }
                }
                self.e(I::I32Const(0));
            }
            (f, Ty::Null(t)) if !matches!(f, Ty::Null(_)) && !t.is_ptr() => {
                self.e(I::I32Const(1));
            }
            _ => {}
        }
    }

    pub(crate) fn expr_as(&mut self, e: &'s Expression<'s>, want: &Ty) -> R<()> {
        let got = self.expr(e, Some(want))?;
        self.fit_at(&got, want, e.span(), true)
    }

    pub(crate) fn fit(&mut self, got: &Ty, want: &Ty, span: Span) -> R<()> {
        self.fit_at(got, want, span, false)
    }

    fn fit_at(&mut self, got: &Ty, want: &Ty, span: Span, fixable: bool) -> R<()> {
        let got = got.clone();
        if !self.assignable(&got, want) {
            if self.assignable(&got.plain(), &want.plain()) {
                return self.ro_mismatch(&got, want, span, fixable);
            }
            let hint = match (&got, want) {
                (Ty::Null(inner), w) if self.assignable(inner, w) => {
                    " (check `!== null` first, or use `??`)"
                }
                (Ty::I64, Ty::F64) => {
                    " (convert with `toF64(...)`; a number written without a type, like `const k = 2`, is i64, so write `const k: number = 2`)"
                }
                (Ty::F64, Ty::I64) => " (convert with `toI64(...)`)",
                _ => "",
            };
            return err(
                span,
                format!(
                    "expected {}, got {}{hint}",
                    self.ty_name(want),
                    self.ty_name(&got)
                ),
            );
        }
        self.coerce(&got, want);
        Ok(())
    }

    pub(crate) fn checked(&mut self, op: BinaryOperator) {
        let a = self.tmp(ValType::I64);
        let b = self.tmp(ValType::I64);
        let r = self.tmp(ValType::I64);
        self.e(I::LocalSet(b));
        self.e(I::LocalTee(a));
        self.e(I::LocalGet(b));
        match op {
            BinaryOperator::Addition => self.e(I::I64Add),
            BinaryOperator::Subtraction => self.e(I::I64Sub),
            _ => self.e(I::I64Mul),
        }
        self.e(I::LocalSet(r));
        match op {
            BinaryOperator::Addition | BinaryOperator::Subtraction => {
                let (x, y) = if op == BinaryOperator::Addition {
                    (b, r)
                } else {
                    (a, b)
                };
                self.e(I::LocalGet(a));
                self.e(I::LocalGet(r));
                self.e(I::I64Xor);
                self.e(I::LocalGet(x));
                self.e(I::LocalGet(y));
                self.e(I::I64Xor);
                self.e(I::I64And);
                self.e(I::I64Const(0));
                self.e(I::I64LtS);
                self.e(I::If(BlockType::Empty));
                self.e(I::Unreachable);
                self.e(I::End);
            }
            _ => {
                self.e(I::LocalGet(a));
                self.e(I::I64Eqz);
                self.e(I::I32Eqz);
                self.e(I::If(BlockType::Empty));
                self.e(I::LocalGet(r));
                self.e(I::LocalGet(a));
                self.e(I::I64DivS);
                self.e(I::LocalGet(b));
                self.e(I::I64Ne);
                self.e(I::If(BlockType::Empty));
                self.e(I::Unreachable);
                self.e(I::End);
                self.e(I::End);
            }
        }
        self.e(I::LocalGet(r));
    }

    pub(crate) fn arith(&mut self, op: BinaryOperator, t: &Ty, span: Span) -> R<()> {
        use BinaryOperator as B;
        let i = match (op, t) {
            (B::Addition | B::Subtraction | B::Multiplication, Ty::I64) => {
                self.checked(op);
                return Ok(());
            }
            (B::Remainder, Ty::I64) => I::I64RemS,
            (B::BitwiseAnd, Ty::I64) => I::I64And,
            (B::BitwiseOR, Ty::I64) => I::I64Or,
            (B::BitwiseXOR, Ty::I64) => I::I64Xor,
            (B::ShiftLeft, Ty::I64) => I::I64Shl,
            (B::ShiftRight, Ty::I64) => I::I64ShrS,
            (B::Addition, Ty::Str) => {
                self.concat();
                return Ok(());
            }
            (B::Addition, Ty::F64) => I::F64Add,
            (B::Subtraction, Ty::F64) => I::F64Sub,
            (B::Multiplication, Ty::F64) => I::F64Mul,
            (B::Division, Ty::F64) => I::F64Div,
            (B::Division, Ty::I64) => {
                return err(span, "`/` is for f64; for i64 use idiv(a, b)");
            }
            (B::Remainder, Ty::F64) => return err(span, "`%` is for i64 only"),
            (_, t @ Ty::Null(_)) => {
                return err(
                    span,
                    format!(
                        "{} may be null: check `!== null` or use `??`",
                        self.ty_name(t)
                    ),
                );
            }
            (_, t) => {
                return err(
                    span,
                    format!("operator not defined for {}", self.ty_name(t)),
                );
            }
        };
        self.e(i);
        Ok(())
    }

    pub(crate) fn expr(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> R<Ty> {
        if let Some(t) = self.take_typed(e, exp) {
            return Ok(t);
        }
        let mark = self.typed.len();
        let r = self.expr_fresh(e, exp);
        self.typed.truncate(mark);
        r
    }

    fn expr_fresh(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> R<Ty> {
        if let Some(Ty::Fn(k)) = exp {
            return self.escape(e, *k);
        }
        match e {
            Expression::ParenthesizedExpression(p) => self.expr(&p.expression, exp),
            Expression::NumericLiteral(n) => {
                let raw = n.raw.as_ref().map(|r| r.as_str()).unwrap_or("");
                let is_float = raw.contains(['.', 'e', 'E']);
                let want_f = matches!(exp, Some(Ty::F64))
                    || matches!(exp, Some(Ty::Null(t)) if **t == Ty::F64);
                if is_float || want_f {
                    if is_float && matches!(exp, Some(Ty::I64)) {
                        return err(n.span, format!("{raw} is not an i64"));
                    }
                    if !is_float {
                        self.float_lits.push(n.span.start);
                    }
                    self.e(I::F64Const(n.value.into()));
                    Ok(Ty::F64)
                } else {
                    let v: i64 = raw.replace('_', "").parse().map_err(|_| CompileError {
                        msg: format!("bad integer {raw}"),
                        line: 0,
                        col: n.span.start as usize + 1,
                        fix: None,
                    })?;
                    self.e(I::I64Const(v));
                    Ok(Ty::I64)
                }
            }
            Expression::BooleanLiteral(b) => {
                self.e(I::I32Const(b.value as i32));
                Ok(Ty::Bool)
            }
            Expression::NullLiteral(_) => match exp {
                Some(t @ Ty::Null(_)) => {
                    let t = t.clone();
                    self.coerce(&Ty::NullLit, &t);
                    Ok(t)
                }
                _ => Ok(Ty::NullLit),
            },
            Expression::StringLiteral(s) => self.literal(s.value.as_str(), s.span),
            Expression::TemplateLiteral(t) => self.template(t),
            Expression::Identifier(id) => {
                let n = id.name.as_str();
                if n == "undefined" {
                    return err(id.span, "`undefined` does not exist here: use `null`");
                }
                let Some(l) = self.lookup(n).cloned() else {
                    if self.gcx.get(n).is_some() {
                        return err(
                            id.span,
                            format!(
                                "`{n}` is a type parameter, not a value: take a value of type `{n}` as a parameter"
                            ),
                        );
                    }
                    if let Some(r) = self.const_use(n) {
                        return r;
                    }
                    return err(id.span, format!("unknown `{n}`"));
                };
                if l.lam.is_some() {
                    return self.local_fn_value(n, id.span);
                }
                for k in 0..l.ty.vals().len() as u32 {
                    self.e(I::LocalGet(l.idx + k));
                }
                Ok(l.ty)
            }
            Expression::UnaryExpression(u) => match u.operator {
                UnaryOperator::UnaryNegation => {
                    if let Expression::NumericLiteral(_) = unparen(&u.argument) {
                        let t = self.expr(&u.argument, exp)?;
                        match self.code.pop().unwrap() {
                            I::I64Const(v) => self.e(I::I64Const(-v)),
                            I::F64Const(v) => self.e(I::F64Const((-f64::from(v)).into())),
                            _ => unreachable!(),
                        }
                        return Ok(t);
                    }
                    let t = self.expr(&u.argument, exp)?;
                    match t {
                        Ty::I64 => {
                            let x = self.tmp(ValType::I64);
                            self.e(I::LocalSet(x));
                            self.e(I::I64Const(0));
                            self.e(I::LocalGet(x));
                            self.checked(BinaryOperator::Subtraction);
                        }
                        Ty::F64 => self.e(I::F64Neg),
                        t => return err(u.span, format!("cannot negate {}", self.ty_name(&t))),
                    }
                    Ok(t)
                }
                UnaryOperator::LogicalNot => {
                    self.cond(&u.argument)?;
                    self.e(I::I32Eqz);
                    Ok(Ty::Bool)
                }
                UnaryOperator::BitwiseNot => {
                    self.expr_as(&u.argument, &Ty::I64)?;
                    self.e(I::I64Const(-1));
                    self.e(I::I64Xor);
                    Ok(Ty::I64)
                }
                UnaryOperator::Typeof => err(
                    u.span,
                    "`typeof` is not allowed: types are known statically; use `=== null` or `.kind`",
                ),
                _ => err(u.span, "this unary operator is not allowed"),
            },
            Expression::BinaryExpression(b) => self.binary(b, exp),
            Expression::LogicalExpression(l) => self.logical(l, exp),
            Expression::ConditionalExpression(c) => {
                self.cond(&c.test)?;
                let typed =
                    if flexible(self.src, &c.consequent) && !flexible(self.src, &c.alternate) {
                        &c.alternate
                    } else {
                        &c.consequent
                    };
                let t = match exp {
                    Some(w) => w.clone(),
                    None => match self.expr_type_of_code(typed)?.value() {
                        Ty::NullLit => return err(c.span, "conditional needs a type annotation"),
                        t if t.is_ptr() => {
                            let other = if std::ptr::eq(typed, &c.consequent) {
                                &c.alternate
                            } else {
                                &c.consequent
                            };
                            match self.expr_type_of_code(other).map(Ty::value) {
                                Ok(o) if self.assignable(&t, &o) && !self.assignable(&o, &t) => o,
                                _ => t,
                            }
                        }
                        t => t,
                    },
                };
                let bt = self.block_type(&t);
                self.e(I::If(bt));
                self.labels.push(Label::Other);
                self.expr_as(&c.consequent, &t)?;
                self.e(I::Else);
                self.expr_as(&c.alternate, &t)?;
                self.labels.pop();
                self.e(I::End);
                Ok(t)
            }
            Expression::StaticMemberExpression(m) => {
                if m.optional {
                    return err(m.span, "optional chaining `?.` is not supported");
                }
                if let Some("Math") = ident_of(&m.object) {
                    return err(m.span, "Math constants are not supported");
                }
                let ot = self.expr(&m.object, None)?;
                let name = m.property.name.as_str();
                if name == "length" {
                    if ot == Ty::Str {
                        self.str_len();
                        return Ok(Ty::I64);
                    }
                    if let Ty::Array(..) = ot {
                        self.e(I::I32Load(ma(0, 2)));
                        self.e(I::I64ExtendI32U);
                        return Ok(Ty::I64);
                    }
                }
                if let Some(ci) = self.class_of(&ot) {
                    let st = self.classes[ci].st;
                    if self.classes[ci].methods.iter().any(|x| x.name == name) {
                        return err(
                            m.span,
                            format!(
                                "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                            ),
                        );
                    }
                    if let Some(p) = self.structs[st].fields.iter().position(|(n, _)| n == name) {
                        if self.classes[ci].private[p] && self.cur_class != Some(ci) {
                            return err(
                                m.span,
                                format!("`{name}` is private to {}", self.ty_name(&ot)),
                            );
                        }
                    }
                }
                if name == "kind" {
                    if let Ty::Union(u, _) | Ty::Variant(u, _, _) = ot {
                        return err(
                            m.span,
                            format!(
                                "compare `.kind` with a string literal (`x.kind === \"...\"`) or switch on it; {} kinds are not values",
                                self.unions[u].name
                            ),
                        );
                    }
                }
                let (off, ft) = self.field(&ot, name, m.span)?;
                self.load(&ft, off);
                Ok(ft)
            }
            Expression::ComputedMemberExpression(c) => {
                if c.optional {
                    return err(c.span, "optional chaining `?.` is not supported");
                }
                let at = self.expr(&c.object, None)?;
                let Ty::Array(el, _) = at else {
                    return err(c.span, format!("cannot index {}", self.ty_name(&at)));
                };
                let el = *el;
                let arr = self.tmp(ValType::I32);
                self.e(I::LocalSet(arr));
                self.expr_as(&c.expression, &Ty::I64)?;
                let ix = self.tmp(ValType::I64);
                self.e(I::LocalSet(ix));
                let inb = self.tmp(ValType::I32);
                self.e(I::LocalGet(ix));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I64ExtendI32U);
                self.e(I::I64LtU);
                self.e(I::LocalSet(inb));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(8, 2)));
                self.e(I::LocalGet(ix));
                self.e(I::I32WrapI64);
                self.e(I::I32Const(el.elem_shift() as i32));
                self.e(I::I32Shl);
                self.e(I::I32Add);
                self.e(I::I32Const(ZERO_ADDR));
                self.e(I::LocalGet(inb));
                self.e(I::Select);
                self.load(&el, 0);
                if !el.is_ptr() {
                    self.e(I::LocalGet(inb));
                }
                Ok(Ty::Null(Box::new(el)))
            }
            Expression::CallExpression(c) => self.call(c, exp),
            Expression::ObjectExpression(o) => self.object(o, exp),
            Expression::ArrayExpression(a) => self.array(a, exp),
            Expression::TSAsExpression(x) => err(x.span, "`as` is not allowed"),
            Expression::TSNonNullExpression(x) => {
                err(x.span, "`!` is not allowed: check `!== null` or use `??`")
            }
            Expression::TSTypeAssertion(x) => err(x.span, "type assertions are not allowed"),
            Expression::ArrowFunctionExpression(x) => err(
                x.span,
                "a function is not a value here: pass it straight to an array method, `xs.map(x => ...)`, or name it, `const f = (x: T) => ...`, and call it",
            ),
            Expression::FunctionExpression(x) => err(
                x.span,
                "function expressions are not supported: write an arrow function, `(x: T) => ...`",
            ),
            Expression::AssignmentExpression(x) => err(x.span, "assignment is a statement here"),
            Expression::UpdateExpression(x) => err(x.span, "++/-- is a statement here"),
            Expression::NewExpression(x) => self.new_expr(x),
            Expression::ThisExpression(x) => match self.lookup("this").cloned() {
                Some(l) => {
                    self.e(I::LocalGet(l.idx));
                    Ok(l.ty)
                }
                None => err(
                    x.span,
                    "`this` is only allowed inside a class method or constructor",
                ),
            },
            Expression::AwaitExpression(a) => self.await_value(a),
            other => err(other.span(), "expression not supported"),
        }
    }

    pub(crate) fn expr_type_of_code(&mut self, e: &'s Expression<'s>) -> R<Ty> {
        let node = std::ptr::from_ref(e) as usize;
        if let Some(t) = self
            .typed
            .iter()
            .rev()
            .find(|t| t.node == node && t.code.is_some())
        {
            return Ok(t.ty.clone());
        }
        let saved = std::mem::take(&mut self.code);
        let saved_locals = self.locals.len();
        let r = self.expr(e, None);
        let code = std::mem::replace(&mut self.code, saved);
        let t = match r {
            Ok(t) => t,
            Err(e) => {
                self.locals.truncate(saved_locals);
                return Err(e);
            }
        };
        self.typed.push(Typed {
            node,
            scopes: self.scopes.len(),
            ty: t.clone(),
            code: Some(code),
        });
        Ok(t)
    }

    fn take_typed(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> Option<Ty> {
        let node = std::ptr::from_ref(e) as usize;
        let scopes = self.scopes.len();
        let t = self
            .typed
            .iter_mut()
            .rev()
            .find(|t| t.node == node && t.code.is_some())?;
        let fits = match exp {
            None => true,
            Some(Ty::Fn(_)) => false,
            Some(w) => *w == t.ty,
        };
        if !fits || t.scopes != scopes {
            return None;
        }
        let ty = t.ty.clone();
        let code = t.code.take()?;
        self.code.extend(code);
        Some(ty)
    }

    pub(crate) fn binary(&mut self, b: &'s BinaryExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        use BinaryOperator as B;
        match b.operator {
            B::Equality | B::Inequality => {
                return err(b.span, "`==`/`!=` are not allowed: use `===`/`!==`");
            }
            B::In | B::Instanceof => return err(b.span, "`in`/`instanceof` are not allowed"),
            B::Exponential | B::ShiftRightZeroFill => {
                return err(b.span, "this operator is not supported yet");
            }
            _ => {}
        }
        let is_cmp = matches!(
            b.operator,
            B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan
        );
        let is_eq = matches!(b.operator, B::StrictEquality | B::StrictInequality);
        if is_eq {
            let pair = match (unparen(&b.left), unparen(&b.right)) {
                (Expression::StaticMemberExpression(m), Expression::StringLiteral(s))
                | (Expression::StringLiteral(s), Expression::StaticMemberExpression(m))
                    if m.property.name.as_str() == "kind" =>
                {
                    Some((m, s))
                }
                _ => None,
            };
            if let Some((m, lit)) = pair {
                let ot = self.expr(&m.object, None)?;
                let u = match ot {
                    Ty::Union(u, _) | Ty::Variant(u, _, _) => u,
                    t => return err(m.span, format!("{} has no `kind`", self.ty_name(&t))),
                };
                let k = lit.value.as_str().unwrap_or("");
                let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == k) else {
                    return err(
                        lit.span,
                        format!("\"{k}\" is not a kind of {}", self.unions[u].name),
                    );
                };
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(v as i32));
                self.e(if b.operator == B::StrictEquality {
                    I::I32Eq
                } else {
                    I::I32Ne
                });
                return Ok(Ty::Bool);
            }
            let (l_null, r_null) = (
                matches!(unparen(&b.left), Expression::NullLiteral(_)),
                matches!(unparen(&b.right), Expression::NullLiteral(_)),
            );
            if l_null || r_null {
                let side = if l_null { &b.right } else { &b.left };
                let t = self.expr(side, None)?;
                let Ty::Null(inner) = &t else {
                    return err(
                        b.span,
                        format!(
                            "{} is never null; this test is always the same",
                            self.ty_name(&t)
                        ),
                    );
                };
                if !inner.is_ptr() {
                    let tag = self.tmp(ValType::I32);
                    self.e(I::LocalSet(tag));
                    self.e(I::Drop);
                    self.e(I::LocalGet(tag));
                    if b.operator == B::StrictEquality {
                        self.e(I::I32Eqz);
                    }
                } else if b.operator == B::StrictEquality {
                    self.e(I::I32Eqz);
                } else {
                    self.e(I::I32Const(0));
                    self.e(I::I32Ne);
                }
                return Ok(Ty::Bool);
            }
        }
        let left_hint = match b.operator {
            _ if is_cmp || is_eq => None,
            B::Division if exp.is_none() => Some(&Ty::F64),
            _ => exp,
        };
        let add = b.operator == B::Addition;
        let right_decides = flexible(self.src, &b.left) && !flexible(self.src, &b.right);
        let t = if right_decides {
            let (rt, rcode) = self.buffered(|s| s.expr(&b.right, left_hint))?;
            if add && rt == Ty::Str {
                self.mixed_add(&Ty::I64, &rt, b.span)?;
            }
            self.expr_as(&b.left, &rt)?;
            self.code.extend(rcode);
            rt
        } else {
            let lt = self.expr(&b.left, left_hint)?;
            let (rt, rcode) = self.buffered(|s| s.expr(&b.right, Some(&lt)))?;
            if add {
                self.mixed_add(&lt, &rt, b.span)?;
            }
            if matches!((&lt, &rt), (Ty::I64, Ty::F64) | (Ty::F64, Ty::I64)) {
                return err(
                    b.span,
                    format!(
                        "cannot mix {} and {}: convert one side with `toF64(...)` or `toI64(...)`; a number written without a type, like `const k = 2`, is i64",
                        self.ty_name(&lt),
                        self.ty_name(&rt)
                    ),
                );
            }
            self.code.extend(rcode);
            self.fit(&rt, &lt, b.right.span())?;
            lt
        };
        if is_eq && t == Ty::Str {
            self.str_eq(b.operator == B::StrictEquality);
            return Ok(Ty::Bool);
        }
        if is_eq {
            let i = match (&t, b.operator) {
                (Ty::I64, B::StrictEquality) => I::I64Eq,
                (Ty::I64, _) => I::I64Ne,
                (Ty::F64, B::StrictEquality) => I::F64Eq,
                (Ty::F64, _) => I::F64Ne,
                (Ty::Bool, B::StrictEquality) => I::I32Eq,
                (Ty::Bool, _) => I::I32Ne,
                (t, _) => {
                    return err(
                        b.span,
                        format!("cannot compare {} with ===", self.ty_name(t)),
                    );
                }
            };
            self.e(i);
            return Ok(Ty::Bool);
        }
        if is_cmp && t == Ty::Str {
            self.str_order(b.operator);
            return Ok(Ty::Bool);
        }
        if is_cmp {
            let i = match (&t, b.operator) {
                (Ty::I64, B::LessThan) => I::I64LtS,
                (Ty::I64, B::LessEqualThan) => I::I64LeS,
                (Ty::I64, B::GreaterThan) => I::I64GtS,
                (Ty::I64, B::GreaterEqualThan) => I::I64GeS,
                (Ty::F64, B::LessThan) => I::F64Lt,
                (Ty::F64, B::LessEqualThan) => I::F64Le,
                (Ty::F64, B::GreaterThan) => I::F64Gt,
                (Ty::F64, B::GreaterEqualThan) => I::F64Ge,
                (t, _) => return err(b.span, format!("cannot order {}", self.ty_name(t))),
            };
            self.e(i);
            return Ok(Ty::Bool);
        }
        self.arith(b.operator, &t, b.span)?;
        Ok(t)
    }

    pub(crate) fn logical(&mut self, l: &'s LogicalExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        match l.operator {
            LogicalOperator::And | LogicalOperator::Or => {
                self.cond(&l.left)?;
                let is_and = l.operator == LogicalOperator::And;
                self.e(I::If(BlockType::Result(ValType::I32)));
                self.labels.push(Label::Other);
                self.scopes.push(HashMap::new());
                if is_and {
                    let mut nn = vec![];
                    and_nonnull(&l.left, &mut nn);
                    self.narrow_null(&nn);
                    if let Some((n, k, eq)) = kind_test(&l.left) {
                        self.narrow_kind(n, &k, eq);
                    }
                    self.cond(&l.right)?;
                    self.e(I::Else);
                    self.e(I::I32Const(0));
                } else {
                    self.e(I::I32Const(1));
                    self.e(I::Else);
                    let mut isn = vec![];
                    if or_isnull(&l.left, &mut isn) {
                        self.narrow_null(&isn);
                    }
                    self.cond(&l.right)?;
                }
                self.scopes.pop();
                self.labels.pop();
                self.e(I::End);
                Ok(Ty::Bool)
            }
            LogicalOperator::Coalesce => {
                let hint = exp.map(|t| Ty::Null(Box::new(t.clone())));
                let lt = self.expr(&l.left, hint.as_ref())?;
                let Ty::Null(inner) = lt else {
                    return err(
                        l.span,
                        format!("{} is never null; `??` does nothing", self.ty_name(&lt)),
                    );
                };
                let inner = *inner;
                let bt = self.block_type(&inner);
                if inner.is_ptr() {
                    let p = self.tmp(ValType::I32);
                    self.e(I::LocalTee(p));
                    self.e(I::If(bt));
                    self.e(I::LocalGet(p));
                } else {
                    let tag = self.tmp(ValType::I32);
                    let val = self.tmp(inner.scalar_vt().unwrap());
                    self.e(I::LocalSet(tag));
                    self.e(I::LocalSet(val));
                    self.e(I::LocalGet(tag));
                    self.e(I::If(bt));
                    self.e(I::LocalGet(val));
                }
                self.labels.push(Label::Other);
                self.e(I::Else);
                self.expr_as(&l.right, &inner)?;
                self.labels.pop();
                self.e(I::End);
                Ok(inner)
            }
        }
    }

    pub(crate) fn call(&mut self, c: &'s CallExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        if c.optional {
            return err(c.span, "optional call is not supported");
        }
        let mut args = vec![];
        for a in &c.arguments {
            match a.as_expression() {
                Some(e) => args.push(e),
                None => return err(c.span, "spread is not supported"),
            }
        }
        let callee = unparen(&c.callee);
        if let Expression::StaticMemberExpression(m) = callee {
            let method = m.property.name.as_str();
            if c.type_arguments.is_some() {
                return err(
                    c.span,
                    format!("`{method}` takes no type arguments: methods are not generic"),
                );
            }
            if ident_of(&m.object) == Some("Math") {
                let (n, i) = match method {
                    "sqrt" => (1, I::F64Sqrt),
                    "floor" => (1, I::F64Floor),
                    "ceil" => (1, I::F64Ceil),
                    "abs" => (1, I::F64Abs),
                    "trunc" => (1, I::F64Trunc),
                    "min" => (2, I::F64Min),
                    "max" => (2, I::F64Max),
                    _ => return err(m.span, format!("Math.{method} is not supported")),
                };
                if args.len() != n {
                    return err(c.span, format!("Math.{method} takes {n} argument(s)"));
                }
                for a in args {
                    self.expr_as(a, &Ty::F64)?;
                }
                self.e(i);
                return Ok(Ty::F64);
            }
            if method == "push"
                && let at @ Ty::Array(..) = self.expr_type_of_code(&m.object)?
            {
                if args.len() != 1 {
                    return err(c.span, "push takes one value");
                }
                self.check_frozen(&m.object)?;
                self.writable(&m.object, &at)?;
                let Ty::Array(el, _) = self.expr(&m.object, None)? else {
                    unreachable!()
                };
                let el = *el;
                let arr = self.tmp(ValType::I32);
                self.e(I::LocalTee(arr));
                self.e(I::I32Const(1 << el.elem_shift()));
                self.e(I::Call(self.fb + F_RESERVE));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(8, 2)));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(el.elem_shift() as i32));
                self.e(I::I32Shl);
                self.e(I::I32Add);
                let slot = self.tmp(ValType::I32);
                self.e(I::LocalTee(slot));
                self.expr_as(args[0], &el)?;
                self.barrier(&el, slot);
                self.store(&el, 0);
                self.e(I::LocalGet(arr));
                self.e(I::LocalGet(arr));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(1));
                self.e(I::I32Add);
                self.e(I::I32Store(ma(0, 2)));
                return Ok(Ty::Void);
            }
            let ot = self.expr_type_of_code(&m.object)?;
            if ot == Ty::Str {
                return self.string_method(&m.object, method, &args, c.span);
            }
            if method == "join" && matches!(ot, Ty::Array(..)) {
                return self.join(&m.object, &args, c.span);
            }
            if is_array_method(method) && matches!(ot, Ty::Array(..)) {
                return self.array_method(&m.object, method, &args, exp, c.span);
            }
            if let Some(ci) = self.class_of(&ot) {
                let Some(md) = self.classes[ci].methods.iter().find(|x| x.name == method) else {
                    return err(
                        m.span,
                        format!("{} has no method `{method}`", self.ty_name(&ot)),
                    );
                };
                if md.private && self.cur_class != Some(ci) {
                    return err(
                        m.span,
                        format!("`{method}` is private to {}", self.ty_name(&ot)),
                    );
                }
                let sig = md.sig.clone();
                if ot.readonly() {
                    return err(
                        m.span,
                        format!(
                            "{} is readonly, and a method may change it: call methods on a value that is not readonly",
                            self.ty_name(&ot)
                        ),
                    );
                }
                if sig.asy.is_some() {
                    return err(
                        c.span,
                        format!(
                            "`{method}` is async: write `await x.{method}(...)` as its own statement"
                        ),
                    );
                }
                self.expr(&m.object, None)?;
                if args.len() != sig.params.len() {
                    return err(
                        c.span,
                        format!("`{method}` takes {} argument(s)", sig.params.len()),
                    );
                }
                for (a, p) in args.iter().zip(&sig.params) {
                    self.expr_as(a, p)?;
                }
                self.e(I::Call(sig.idx));
                return Ok(sig.ret);
            }
            if let Ty::Res(ri) = ot {
                let Some((_, idx, ps, r)) = self.resources[ri]
                    .methods
                    .iter()
                    .find(|x| x.0 == method)
                    .cloned()
                else {
                    return err(
                        m.span,
                        format!("{} has no method `{method}`", self.resources[ri].name),
                    );
                };
                self.expr(&m.object, None)?;
                if args.len() != ps.len() {
                    return err(c.span, format!("`{method}` takes {} argument(s)", ps.len()));
                }
                for (a, p) in args.iter().zip(&ps) {
                    self.expr_as(a, p)?;
                }
                let mut all = vec![Ty::Res(ri)];
                all.extend(ps.iter().cloned());
                self.call_import(idx, &all, &r);
                return Ok(r);
            }
            return err(m.span, format!("method `{method}` is not supported"));
        }
        let Some(name) = ident_of(callee) else {
            return err(c.span, "only named functions can be called");
        };
        if self.lookup(name).is_none() && self.gfns.contains_key(name) {
            let sig = self.generic_call(name, c.type_arguments.as_deref(), &args, c.span)?;
            if sig.asy.is_some() {
                return err(
                    c.span,
                    format!("`{name}` is async: write `await {name}(...)` as its own statement"),
                );
            }
            if args.len() != sig.params.len() {
                return err(
                    c.span,
                    format!("`{name}` takes {} argument(s)", sig.params.len()),
                );
            }
            for (a, p) in args.iter().zip(&sig.params) {
                self.expr_as(a, p)?;
            }
            self.call_import(sig.idx, &sig.params, &sig.ret);
            return Ok(sig.ret);
        }
        if c.type_arguments.is_some() {
            return err(c.span, format!("`{name}` takes no type arguments"));
        }
        if let Some(k) = self.lookup(name).and_then(|l| l.lam) {
            return self.call_local(k, &args, c.span);
        }
        let simple = |s: &mut Self, ps: &[Ty], r: Ty, ins: Vec<I<'static>>| -> R<Ty> {
            if args.len() != ps.len() {
                return err(c.span, format!("`{name}` takes {} argument(s)", ps.len()));
            }
            for (a, p) in args.iter().zip(ps) {
                s.expr_as(a, p)?;
            }
            for i in ins {
                s.e(i);
            }
            Ok(r)
        };
        match name {
            "toF64" => return simple(self, &[Ty::I64], Ty::F64, vec![I::F64ConvertI64S]),
            "toI64" => return simple(self, &[Ty::F64], Ty::I64, vec![I::I64TruncSatF64S]),
            "idiv" => return simple(self, &[Ty::I64, Ty::I64], Ty::I64, vec![I::I64DivS]),
            "assert" => {
                return simple(
                    self,
                    &[Ty::Bool],
                    Ty::Void,
                    vec![I::I32Eqz, I::If(BlockType::Empty), I::Unreachable, I::End],
                );
            }
            "drop" => {
                if args.len() != 1 {
                    return err(c.span, "drop takes one resource");
                }
                self.check_drop(args[0])?;
                let t = self.expr(args[0], None)?;
                let Ty::Res(ri) = t else {
                    return err(
                        c.span,
                        format!("drop takes a resource, got {}", self.ty_name(&t)),
                    );
                };
                self.e(I::Call(self.resources[ri].drop_idx));
                return Ok(Ty::Void);
            }
            "open" => {
                self.e(I::I32Const(1));
                return simple(
                    self,
                    &[Ty::Str],
                    Ty::Void,
                    vec![I::F64Const(0.0.into()), I::Call(self.fb + F_VPUSH)],
                );
            }
            "text" => {
                self.e(I::I32Const(3));
                return simple(
                    self,
                    &[Ty::Str],
                    Ty::Void,
                    vec![I::F64Const(0.0.into()), I::Call(self.fb + F_VPUSH)],
                );
            }
            "close" => {
                self.e(I::I32Const(2));
                self.e(I::I32Const(0));
                return simple(
                    self,
                    &[],
                    Ty::Void,
                    vec![I::F64Const(0.0.into()), I::Call(self.fb + F_VPUSH)],
                );
            }
            "number" => {
                self.e(I::I32Const(4));
                self.e(I::I32Const(0));
                return simple(self, &[Ty::F64], Ty::Void, vec![I::Call(self.fb + F_VPUSH)]);
            }
            _ => {}
        }
        if let Some(sig) = self
            .host_fns
            .get(name)
            .cloned()
            .or_else(|| self.fns.get(name).cloned())
        {
            if sig.asy.is_some() {
                return err(
                    c.span,
                    format!(
                        "`{name}` is async: write `await {name}(...)` as its own statement (promises cannot be stored or passed yet)"
                    ),
                );
            }
        }
        if let Some(sig) = self.host_fns.get(name).cloned() {
            simple(self, &sig.params, Ty::Void, vec![])?;
            self.call_import(sig.idx, &sig.params, &sig.ret);
            return Ok(sig.ret);
        }
        let Some(sig) = self.fns.get(name).cloned() else {
            return err(c.span, format!("unknown function `{name}`"));
        };
        simple(self, &sig.params, sig.ret.clone(), vec![I::Call(sig.idx)])
    }

    pub(crate) fn object(&mut self, o: &'s ObjectExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        let spread = match o.properties.first() {
            Some(ObjectPropertyKind::SpreadProperty(s)) => Some(&**s),
            _ => None,
        };
        if let Some(ObjectPropertyKind::SpreadProperty(s)) = o
            .properties
            .iter()
            .skip(1)
            .find(|p| matches!(p, ObjectPropertyKind::SpreadProperty(_)))
        {
            return err(
                s.span,
                "a spread comes once, first in the literal: `{ ...o, x: 1 }`",
            );
        }
        let want = match exp {
            Some(Ty::Null(t)) => Some(&**t),
            e => e,
        };
        let from = match spread {
            Some(s) => Some(self.expr_type_of_code(&s.argument)?),
            None => None,
        };
        let cls_t = match (want, &from) {
            (Some(Ty::Struct(i, _)), _) | (None, Some(Ty::Struct(i, _))) => {
                self.structs[*i].cls.map(|_| *i)
            }
            _ => None,
        };
        if let Some(i) = cls_t {
            let n = self.structs[i].name.clone();
            return err(
                o.span,
                format!("{n} is a class: make it with `new {n}(...)`, not an object literal"),
            );
        }
        let (fields, base, rty, tag) = match (want, &from) {
            (Some(Ty::Struct(i, _)), _) | (None, Some(Ty::Struct(i, _))) => (
                self.structs[*i].fields.clone(),
                0u32,
                Ty::Struct(*i, Ro::Mut),
                None,
            ),
            (Some(Ty::Union(..) | Ty::Variant(..)), Some(_)) | (None, Some(_)) => {
                return err(
                    o.span,
                    "a spread copies an object of a named object type; a union value is written out with its `kind`",
                );
            }
            (Some(Ty::Union(u, _)) | Some(Ty::Variant(u, _, _)), None) => {
                let u = *u;
                let kind = o.properties.iter().find_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p) => match (&p.key, &p.value) {
                        (PropertyKey::StaticIdentifier(k), Expression::StringLiteral(s))
                            if k.name.as_str() == "kind" =>
                        {
                            Some(s.value.as_str().unwrap_or("").to_string())
                        }
                        _ => None,
                    },
                    _ => None,
                });
                let Some(kind) = kind else {
                    return err(
                        o.span,
                        format!("{} literal needs `kind: \"...\"`", self.unions[u].name),
                    );
                };
                let Some(v) = self.unions[u].variants.iter().position(|x| x.kind == kind) else {
                    return err(
                        o.span,
                        format!("\"{kind}\" is not a kind of {}", self.unions[u].name),
                    );
                };
                (
                    self.unions[u].variants[v].fields.clone(),
                    8u32,
                    Ty::Variant(u, v, Ro::Mut),
                    Some(v),
                )
            }
            _ => {
                return err(
                    o.span,
                    "object literal needs a known type: annotate the variable or parameter",
                );
            }
        };
        let size = base + 8 * fields.len() as u32;
        let src = match (spread, &from) {
            (Some(s), Some(ft)) => {
                if ft.plain() != rty {
                    return err(
                        s.argument.span(),
                        format!(
                            "expected {}, got {}: a spread copies an object of the same type",
                            self.ty_name(&rty),
                            self.ty_name(ft)
                        ),
                    );
                }
                self.expr(&s.argument, None)?;
                let v = self.tmp(ValType::I32);
                self.e(I::LocalSet(v));
                Some(v)
            }
            _ => None,
        };
        let tid = self.tid_of(&rty);
        self.e(I::I32Const(size.max(8) as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let p = self.tmp(ValType::I32);
        self.e(I::LocalSet(p));
        if let Some(v) = src {
            self.e(I::LocalGet(p));
            self.e(I::LocalGet(v));
            self.e(I::I32Const(size as i32));
            self.e(I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            });
        }
        if let Some(v) = tag {
            self.e(I::LocalGet(p));
            self.e(I::I32Const(v as i32));
            self.e(I::I32Store(ma(0, 2)));
        }
        let mut seen = vec![false; fields.len()];
        let mut given = vec![src.is_some(); fields.len()];
        for prop in &o.properties {
            let prop = match prop {
                ObjectPropertyKind::ObjectProperty(prop) => prop,
                ObjectPropertyKind::MethodProperty(m) => {
                    return err(m.span, "only `name: value` properties");
                }
                ObjectPropertyKind::SpreadProperty(_) => continue,
            };
            if prop.key.is_computed() {
                return err(prop.span, "only `name: value` properties");
            }
            let PropertyKey::StaticIdentifier(k) = &prop.key else {
                return err(prop.span, "property names must be identifiers");
            };
            let n = k.name.as_str();
            if n == "kind" && tag.is_some() {
                continue;
            }
            let Some(fi) = fields.iter().position(|(f, _)| f == n) else {
                return err(
                    prop.span,
                    format!("{} has no field `{n}`", self.ty_name(&rty)),
                );
            };
            if seen[fi] {
                return err(prop.span, format!("`{n}` given twice"));
            }
            seen[fi] = true;
            given[fi] = true;
            self.e(I::LocalGet(p));
            let ft = fields[fi].1.clone();
            self.expr_as(&prop.value, &ft)?;
            self.store(&ft, base + 8 * fi as u32);
        }
        if let Some(fi) = given.iter().position(|s| !s) {
            return err(o.span, format!("missing field `{}`", fields[fi].0));
        }
        self.e(I::LocalGet(p));
        let shared = from.as_ref().is_some_and(Ty::parts_readonly)
            && fields
                .iter()
                .zip(&seen)
                .any(|((_, t), s)| !s && t.deep() != *t);
        match rty {
            Ty::Struct(i, _) if shared => Ok(Ty::Struct(i, Ro::Parts)),
            t => Ok(t),
        }
    }

    pub(crate) fn array(&mut self, a: &'s ArrayExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        let mut elems = vec![];
        let mut spreads = false;
        for el in &a.elements {
            match el {
                ArrayExpressionElement::SpreadElement(s) => {
                    spreads = true;
                    elems.push((&s.argument, Some(s.span)));
                }
                ArrayExpressionElement::Elision(x) => {
                    return err(x.span, "holes are not supported: write every element");
                }
                x => elems.push((x.to_expression(), None)),
            }
        }
        let el_ty = match exp {
            Some(Ty::Array(t, _)) => (**t).clone(),
            _ => match elems.first() {
                None => {
                    return err(a.span, "empty array needs a type: `const a: f64[] = []`");
                }
                Some((e, None)) => self.expr_type_of_code(e)?.value(),
                Some((e, Some(s))) => match self.expr_type_of_code(e)? {
                    Ty::Array(t, _) => *t,
                    t => {
                        return err(
                            *s,
                            format!("`...` spreads an array, not {}", self.ty_name(&t)),
                        );
                    }
                },
            },
        };
        if spreads {
            return self.spread_array(a, &elems, el_ty);
        }
        let n = elems.len() as i32;
        let sh = el_ty.elem_shift() as i32;
        let atid = self.tid_of(&Ty::arr(el_ty.clone()));
        self.e(I::I32Const(12));
        self.e(I::I32Const(atid));
        self.e(I::Call(self.fb + F_ALLOC));
        let h = self.tmp(ValType::I32);
        self.e(I::LocalTee(h));
        self.e(I::I32Const(n));
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::LocalGet(h));
        self.e(I::I32Const(n));
        self.e(I::I32Store(ma(4, 2)));
        self.e(I::LocalGet(h));
        self.e(I::I32Const(n << sh));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let d = self.tmp(ValType::I32);
        self.e(I::LocalTee(d));
        self.e(I::I32Store(ma(8, 2)));
        for (k, (e, _)) in elems.iter().enumerate() {
            self.e(I::LocalGet(d));
            self.expr_as(e, &el_ty)?;
            self.store(&el_ty, (k as u32) << sh);
        }
        self.e(I::LocalGet(h));
        Ok(Ty::arr(el_ty))
    }

    fn spread_array(
        &mut self,
        a: &'s ArrayExpression<'s>,
        elems: &[(&'s Expression<'s>, Option<Span>)],
        el_ty: Ty,
    ) -> R<Ty> {
        let mut parts = vec![];
        let mut ones = 0;
        for (e, spread) in elems {
            if spread.is_none() {
                self.expr_as(e, &el_ty)?;
                let l = self.new_local(&el_ty);
                for k in (0..el_ty.vals().len() as u32).rev() {
                    self.e(I::LocalSet(l + k));
                }
                parts.push((false, l));
                ones += 1;
                continue;
            }
            let at = self.expr(e, None)?;
            let Ty::Array(se, _) = &at else {
                return err(
                    e.span(),
                    format!("`...` spreads an array, not {}", self.ty_name(&at)),
                );
            };
            if !(se.plain() == el_ty.plain() && self.assignable(se, &el_ty)) {
                return self.shallow_copy(a, e, &at, &el_ty, elems.len() == 1);
            }
            let l = self.tmp(ValType::I32);
            self.e(I::LocalSet(l));
            parts.push((true, l));
        }
        let sh = el_ty.elem_shift() as i32;
        let n = self.tmp(ValType::I32);
        let bytes = self.tmp(ValType::I32);
        self.e(I::I64Const(i64::from(ones)));
        for (spread, l) in &parts {
            if *spread {
                self.e(I::LocalGet(*l));
                self.e(I::I64Load32U(ma(0, 2)));
                self.e(I::I64Add);
            }
        }
        self.e(I::I64Const(i64::from(sh)));
        self.e(I::I64Shl);
        self.e(I::Call(self.fb + F_SIZE));
        self.e(I::LocalTee(bytes));
        self.e(I::I32Const(sh));
        self.e(I::I32ShrU);
        self.e(I::LocalSet(n));
        let atid = self.tid_of(&Ty::arr(el_ty.clone()));
        self.e(I::I32Const(12));
        self.e(I::I32Const(atid));
        self.e(I::Call(self.fb + F_ALLOC));
        let h = self.tmp(ValType::I32);
        self.e(I::LocalTee(h));
        self.e(I::LocalGet(n));
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::LocalGet(h));
        self.e(I::LocalGet(n));
        self.e(I::I32Store(ma(4, 2)));
        self.e(I::LocalGet(h));
        self.e(I::LocalGet(bytes));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let at = self.tmp(ValType::I32);
        self.e(I::LocalTee(at));
        self.e(I::I32Store(ma(8, 2)));
        for (spread, l) in parts {
            if spread {
                let len = self.tmp(ValType::I32);
                self.e(I::LocalGet(l));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Const(sh));
                self.e(I::I32Shl);
                self.e(I::LocalSet(len));
                self.e(I::LocalGet(at));
                self.e(I::LocalGet(l));
                self.e(I::I32Load(ma(8, 2)));
                self.e(I::LocalGet(len));
                self.e(I::MemoryCopy {
                    src_mem: 0,
                    dst_mem: 0,
                });
                self.e(I::LocalGet(at));
                self.e(I::LocalGet(len));
                self.e(I::I32Add);
                self.e(I::LocalSet(at));
            } else {
                self.e(I::LocalGet(at));
                for k in 0..el_ty.vals().len() as u32 {
                    self.e(I::LocalGet(l + k));
                }
                self.store(&el_ty, 0);
                self.e(I::LocalGet(at));
                self.e(I::I32Const(1 << sh));
                self.e(I::I32Add);
                self.e(I::LocalSet(at));
            }
        }
        self.e(I::LocalGet(h));
        Ok(Ty::arr(el_ty))
    }
}
