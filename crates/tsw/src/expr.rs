use std::collections::HashMap;

use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, BinaryOperator, CallExpression,
    ComputedMemberExpression, ConditionalExpression, Expression, IdentifierReference,
    LogicalExpression, LogicalOperator, NumericLiteral, ObjectExpression, ObjectPropertyKind,
    PropertyKey, SpreadElement, StaticMemberExpression, UnaryExpression, UnaryOperator,
};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::arrays::is_value_method;
use crate::closures::is_array_method;
use crate::cx::{Cx, too_deep_msg};
use crate::layout::{F_ALLOC, F_RESERVE, F_SIZE, TID_RAW, ZERO_ADDR, ma};
use crate::sites::TrapKind;
use crate::syntax::{and_nonnull, flexible, ident_of, or_isnull, plain_args, unparen};
use crate::types::{Label, Ro, Ty, slot_off, slots_size};
use crate::{R, err, err_rule, err_rule_fix};

type Shape = (Vec<(String, Ty)>, u32, Ty, Option<usize>);

impl<'s> Cx<'s> {
    pub(crate) fn field(&self, ot: &Ty, name: &str, span: Span) -> R<(u32, Ty)> {
        let fs = match ot {
            Ty::Struct(i, _) => &self.structs[*i].fields,
            Ty::Variant(u, v, _) => &self.unions[*u].variants[*v].fields,
            Ty::Union(u, _) => {
                return err_rule(
                    span,
                    "check-kind-first",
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
            Some(p) if ot.parts_readonly() => Ok((base + slot_off(fs, p), fs[p].1.deep())),
            Some(p) => Ok((base + slot_off(fs, p), fs[p].1.clone())),
            None => err(span, format!("{} has no field `{name}`", self.ty_name(ot))),
        }
    }

    pub(crate) fn load(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::Null(x) if !x.is_ptr() => {
                let a = self.tmp(ValType::I32);
                self.e(I::LocalTee(a));
                self.load(x, off);
                self.e(I::LocalGet(a));
                self.e(I::I32Load(ma(off + 8, 2)));
            }
            Ty::I64 => self.e(I::I64Load(ma(off, 3))),
            Ty::F64 => self.e(I::F64Load(ma(off, 3))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    pub(crate) fn store(&mut self, t: &Ty, off: u32) {
        match t {
            Ty::Null(x) if !x.is_ptr() => {
                let f = self.tmp(ValType::I32);
                let v = self.tmp(x.scalar_vt().unwrap());
                let a = self.tmp(ValType::I32);
                self.e(I::LocalSet(f));
                self.e(I::LocalSet(v));
                self.e(I::LocalTee(a));
                self.e(I::LocalGet(v));
                self.store(x, off);
                self.e(I::LocalGet(a));
                self.e(I::LocalGet(f));
                self.e(I::I32Store(ma(off + 8, 2)));
            }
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
            (Ty::Lits(a), Ty::Lits(b)) => self.lits_fit(*a, *b),
            (Ty::Lits(_), Ty::Str) => true,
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
            (Ty::Lits(a), Ty::Lits(b)) => self.remap(*a, *b),
            (Ty::Lits(a), Ty::Str) => self.widen(*a),
            (Ty::Null(x), Ty::Null(y)) if x.plain_lits().is_some() => {
                let (x, y) = ((**x).clone(), (**y).clone());
                let tag = self.tmp(ValType::I32);
                self.e(I::LocalSet(tag));
                match (&x, &y) {
                    (Ty::Lits(a), Ty::Lits(b)) => {
                        self.remap(*a, *b);
                        self.e(I::LocalGet(tag));
                    }
                    (Ty::Lits(a), Ty::Str) => {
                        self.widen(*a);
                        self.e(I::I32Const(0));
                        self.e(I::LocalGet(tag));
                        self.e(I::Select);
                    }
                    _ => self.e(I::LocalGet(tag)),
                }
            }
            (Ty::Lits(a), Ty::Null(t)) => {
                let t = (**t).clone();
                self.coerce(&Ty::Lits(*a), &t);
                if !t.is_ptr() {
                    self.e(I::I32Const(1));
                }
            }
            (Ty::NullLit, Ty::Null(t)) => {
                if let Some(v) = t.scalar_vt() {
                    self.zero(v);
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
        if let Ty::Arms(k) = want {
            return self.arm_arg(e, *k);
        }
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
            if let Some(e) = self.lits_mismatch(&got, want, span) {
                return Err(e);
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

    fn ck_locals(&mut self) -> [u32; 3] {
        match self.ck {
            Some(c) => c,
            None => {
                let c = [
                    self.tmp(ValType::I64),
                    self.tmp(ValType::I64),
                    self.tmp(ValType::I64),
                ];
                self.ck = Some(c);
                c
            }
        }
    }

    pub(crate) fn checked(&mut self, op: BinaryOperator) {
        let [a, b, r] = self.ck_locals();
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
                self.trap(TrapKind::Overflow);
                self.e(I::End);
            }
            _ => {
                self.e(I::LocalGet(a));
                self.e(I::I64Eqz);
                self.e(I::I32Eqz);
                self.e(I::If(BlockType::Empty));
                self.e(I::LocalGet(r));
                self.e(I::LocalGet(a));
                self.marked(TrapKind::Overflow, I::I64DivS);
                self.e(I::LocalGet(b));
                self.e(I::I64Ne);
                self.e(I::If(BlockType::Empty));
                self.trap(TrapKind::Overflow);
                self.e(I::End);
                self.e(I::End);
            }
        }
        self.e(I::LocalGet(r));
    }

    fn idiv(&mut self) {
        let [a, b, _] = self.ck_locals();
        self.e(I::LocalSet(b));
        self.e(I::LocalSet(a));
        self.e(I::LocalGet(a));
        self.e(I::I64Const(i64::MIN));
        self.e(I::I64Eq);
        self.e(I::LocalGet(b));
        self.e(I::I64Const(-1));
        self.e(I::I64Eq);
        self.e(I::I32And);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(a));
        self.e(I::LocalGet(b));
        self.marked(TrapKind::Divide, I::I64DivS);
    }

    fn shift(&mut self, op: BinaryOperator) {
        if let Some(&I::I64Const(k)) = self.code.last()
            && (0..64).contains(&k)
        {
            self.shift_by(op, k);
            return;
        }
        let [a, b, r] = self.ck_locals();
        self.e(I::LocalSet(b));
        self.e(I::LocalSet(a));
        self.e(I::LocalGet(b));
        self.e(I::I64Const(63));
        self.e(I::I64GtU);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Shift);
        self.e(I::End);
        self.e(I::LocalGet(a));
        self.e(I::LocalGet(b));
        if op == BinaryOperator::ShiftRight {
            self.e(I::I64ShrS);
            return;
        }
        self.e(I::I64Shl);
        self.e(I::LocalTee(r));
        self.e(I::LocalGet(b));
        self.e(I::I64ShrS);
        self.e(I::LocalGet(a));
        self.e(I::I64Ne);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
        self.e(I::LocalGet(r));
    }

    fn shift_by(&mut self, op: BinaryOperator, k: i64) {
        if op == BinaryOperator::ShiftRight {
            self.e(I::I64ShrS);
            return;
        }
        self.code.pop();
        let [a, _, r] = self.ck_locals();
        self.e(I::LocalTee(a));
        self.e(I::I64Const(k));
        self.e(I::I64Shl);
        self.e(I::LocalTee(r));
        self.e(I::I64Const(k));
        self.e(I::I64ShrS);
        self.e(I::LocalGet(a));
        self.e(I::I64Ne);
        self.e(I::If(BlockType::Empty));
        self.trap(TrapKind::Overflow);
        self.e(I::End);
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
            (B::ShiftLeft | B::ShiftRight, Ty::I64) => {
                self.shift(op);
                return Ok(());
            }
            (B::Addition, Ty::Str) => {
                self.concat();
                return Ok(());
            }
            (B::Addition, Ty::F64) => I::F64Add,
            (B::Subtraction, Ty::F64) => I::F64Sub,
            (B::Multiplication, Ty::F64) => I::F64Mul,
            (B::Division, Ty::F64) => I::F64Div,
            (B::Division, Ty::I64) => {
                return err_rule(
                    span,
                    "int-division",
                    "`/` is for f64; for i64 use idiv(a, b)",
                );
            }
            (B::Remainder, Ty::F64) => {
                return err_rule(span, "f64-remainder", "`%` is for i64 only");
            }
            (_, Ty::Dec) => {
                return err_rule(
                    span,
                    "decimal-methods",
                    format!(
                        "`{}` does not work on decimal: assign the result of a method, like `total = total.add(x)`",
                        op.as_str()
                    ),
                );
            }
            (_, t @ Ty::Null(_)) => {
                return err_rule(
                    span,
                    "index-is-nullable",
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
        if matches!(i, I::I64RemS) {
            self.marked(TrapKind::Divide, i);
        } else {
            self.e(i);
        }
        Ok(())
    }

    pub(crate) fn expr(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> R<Ty> {
        if let Some(t) = self.walked(e, exp) {
            return Ok(t);
        }
        let prev = std::mem::replace(&mut self.cur_span, e.span());
        let t = self.expr_fresh(e, exp);
        self.cur_span = prev;
        let t = t?;
        if t.too_deep() {
            return err(e.span(), too_deep_msg());
        }
        self.walk_done(e, exp, &t);
        Ok(t)
    }

    fn num_lit(&mut self, n: &'s NumericLiteral<'s>, exp: Option<&Ty>) -> R<Ty> {
        if matches!(exp, Some(Ty::Dec)) || matches!(exp, Some(Ty::Null(t)) if **t == Ty::Dec) {
            return self.dec_number(n.span);
        }
        let raw = n.raw.as_ref().map_or("", oxc_ast::ast::Str::as_str);
        let is_float = crate::syntax::float_text(raw);
        let want_f =
            matches!(exp, Some(Ty::F64)) || matches!(exp, Some(Ty::Null(t)) if **t == Ty::F64);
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
            let Some(v) = crate::syntax::int_text(raw).and_then(|v| i64::try_from(v).ok()) else {
                return err(
                    n.span,
                    format!(
                        "{raw} does not fit in an i64, whose largest value is 9223372036854775807"
                    ),
                );
            };
            self.e(I::I64Const(v));
            Ok(Ty::I64)
        }
    }

    fn ident_value(&mut self, id: &'s IdentifierReference<'s>, exp: Option<&Ty>) -> R<Ty> {
        let n = id.name.as_str();
        if n == "undefined" {
            return err_rule(
                id.span,
                "no-undefined",
                "`undefined` does not exist here: use `null`",
            );
        }
        let Some(l) = self.lookup(n).cloned() else {
            if self.gcx.get(n).is_some() {
                return err_rule(
                    id.span,
                    "type-parameter-not-value",
                    format!(
                        "`{n}` is a type parameter, not a value: take a value of type `{n}` as a parameter"
                    ),
                );
            }
            if let Some(r) = self.const_use(n, exp, id.span) {
                return r;
            }
            return err(id.span, format!("unknown `{n}`"));
        };
        if l.lam.is_some() {
            return self.local_fn_value(n, id.span);
        }
        if let Some(r) = self.lit_use(l.lit.as_deref(), exp, id.span) {
            return r;
        }
        for k in 0..l.ty.vals().len() as u32 {
            self.e(I::LocalGet(l.idx + k));
        }
        Ok(l.ty)
    }

    fn ternary(&mut self, c: &'s ConditionalExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        self.cond(&c.test)?;
        let then_first = !(flexible(self.src, &c.consequent) && !flexible(self.src, &c.alternate));
        let t = match exp {
            Some(w) => w.clone(),
            None => {
                let typed = self.arm_type(c, then_first)?;
                let other = self.arm_type(c, !then_first);
                match typed {
                    Ty::NullLit => match other {
                        Ok(Ty::NullLit) | Err(_) => {
                            return err(c.span, "conditional needs a type annotation");
                        }
                        Ok(Ty::Null(o)) => Ty::Null(o),
                        Ok(o) => Ty::Null(Box::new(o)),
                    },
                    t if other.as_ref().is_ok_and(|o| *o == Ty::NullLit) => match t {
                        Ty::Null(_) => t,
                        t => Ty::Null(Box::new(t)),
                    },
                    t if t.is_ptr() => match other {
                        Ok(o) if self.assignable(&t, &o) && !self.assignable(&o, &t) => o,
                        _ => t,
                    },
                    Ty::Lits(set) => {
                        let arm = if then_first {
                            &c.alternate
                        } else {
                            &c.consequent
                        };
                        if self.in_arm(&c.test, !then_first, |me| me.leaves_set(arm, set))? {
                            Ty::Str
                        } else {
                            Ty::Lits(set)
                        }
                    }
                    t => t,
                }
            }
        };
        let bt = self.block_type(&t);
        self.e(I::If(bt));
        self.labels.push(Label::Other);
        self.in_arm(&c.test, true, |me| me.expr_as(&c.consequent, &t))?;
        self.e(I::Else);
        self.in_arm(&c.test, false, |me| me.expr_as(&c.alternate, &t))?;
        self.labels.pop();
        self.e(I::End);
        Ok(t)
    }

    fn arm_type(&mut self, c: &'s ConditionalExpression<'s>, then: bool) -> R<Ty> {
        let arm = if then { &c.consequent } else { &c.alternate };
        if matches!(unparen(arm), Expression::NullLiteral(_)) {
            return Ok(Ty::NullLit);
        }
        self.in_arm(&c.test, then, |me| me.expr_type_of_code(arm).map(Ty::value))
    }

    fn in_arm<T>(
        &mut self,
        test: &'s Expression<'s>,
        then: bool,
        f: impl FnOnce(&mut Self) -> R<T>,
    ) -> R<T> {
        let mut names = vec![];
        let narrow = if then {
            and_nonnull(test, &mut names);
            true
        } else {
            or_isnull(test, &mut names)
        };
        if names.is_empty() || !narrow {
            return f(self);
        }
        self.scopes.push(HashMap::new());
        self.narrow_null(&names);
        let r = f(self);
        self.scopes.pop();
        r
    }

    pub(crate) fn this_expr(&mut self, span: Span) -> R<Ty> {
        match self.lookup("this").cloned() {
            Some(l) => {
                self.e(I::LocalGet(l.idx));
                Ok(l.ty)
            }
            None => err_rule(
                span,
                "this-in-methods",
                "`this` is only allowed inside a class method or constructor",
            ),
        }
    }

    fn static_member(&mut self, m: &'s StaticMemberExpression<'s>) -> R<Ty> {
        if m.optional {
            return err(m.span, "optional chaining `?.` is not supported");
        }
        if let Some("Math") = ident_of(&m.object) {
            return err(m.span, "Math constants are not supported");
        }
        self.set_before_read(m)?;
        let ot = if matches!(unparen(&m.object), Expression::ThisExpression(_)) {
            self.this_expr(m.object.span())?
        } else {
            self.expr(&m.object, None)?
        };
        let name = m.property.name.as_str();
        if name == "length" {
            if let Ty::Lits(set) = ot {
                self.widen(set);
                self.str_len();
                return Ok(Ty::I64);
            }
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
                return err_rule(
                    m.span,
                    "no-detached-method",
                    format!(
                        "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                    ),
                );
            }
            if let Some(p) = self.structs[st].fields.iter().position(|(n, _)| n == name)
                && self.classes[ci].private[p]
                && self.cur_class != Some(ci)
            {
                return err_rule(
                    m.span,
                    "private-stays-inside",
                    format!("`{name}` is private to {}", self.ty_name(&ot)),
                );
            }
        }
        if name == "kind"
            && let Ty::Union(u, _) | Ty::Variant(u, _, _) = ot
        {
            return err_rule(
                m.span,
                "kind-is-not-a-value",
                format!(
                    "compare `.kind` with a string literal (`x.kind === \"...\"`) or switch on it; {} kinds are not values",
                    self.unions[u].name
                ),
            );
        }
        let (off, ft) = self.field(&ot, name, m.span)?;
        self.load(&ft, off);
        Ok(ft)
    }

    fn index_get(&mut self, c: &'s ComputedMemberExpression<'s>) -> R<Ty> {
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
        if let Ty::Null(x) = &el
            && !x.is_ptr()
        {
            let f = self.tmp(ValType::I32);
            let v = self.tmp(x.scalar_vt().unwrap());
            self.e(I::LocalSet(f));
            self.e(I::LocalSet(v));
            self.e(I::LocalGet(v));
            self.zero(x.scalar_vt().unwrap());
            self.e(I::LocalGet(inb));
            self.e(I::Select);
            self.e(I::LocalGet(f));
            self.e(I::LocalGet(inb));
            self.e(I::I32And);
        } else if el.scalar_vt().is_some() {
            self.e(I::LocalGet(inb));
        }
        Ok(el.or_null())
    }

    fn unary_expr(&mut self, u: &'s UnaryExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        match u.operator {
            UnaryOperator::UnaryNegation => {
                if let Expression::NumericLiteral(_) = unparen(&u.argument) {
                    if matches!(exp, Some(Ty::Dec))
                        || matches!(exp, Some(Ty::Null(t)) if **t == Ty::Dec)
                    {
                        return self.dec_number(u.span);
                    }
                    if let Expression::NumericLiteral(n) = unparen(&u.argument)
                        && let Some(raw) = n.raw.as_ref().map(oxc_ast::ast::Str::as_str)
                        && crate::syntax::int_text(raw) == Some(i64::MIN.unsigned_abs())
                        && !matches!(exp, Some(Ty::F64))
                        && !matches!(exp, Some(Ty::Null(t)) if **t == Ty::F64)
                    {
                        self.e(I::I64Const(i64::MIN));
                        return Ok(Ty::I64);
                    }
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
                    Ty::Dec => {
                        let a = self.text(u.argument.span());
                        let fix = format!("({a}).neg()");
                        return err_rule_fix(
                            u.span,
                            "decimal-methods",
                            format!("unary `-` does not work on decimal: write `{fix}`"),
                            Some((u.span, fix)),
                        );
                    }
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
        }
    }

    fn expr_fresh(&mut self, e: &'s Expression<'s>, exp: Option<&Ty>) -> R<Ty> {
        if let Some(Ty::Fn(k)) = exp {
            return self.escape(e, *k);
        }
        match e {
            Expression::ParenthesizedExpression(p) => self.expr(&p.expression, exp),
            Expression::NumericLiteral(n) => self.num_lit(n, exp),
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
            Expression::StringLiteral(s) => match exp.map(Ty::plain_lits) {
                Some(Some(set)) => self.lit_const(set, s.value.as_str().unwrap_or(""), s.span),
                _ => self.literal(s.value.as_str(), s.span),
            },
            Expression::TemplateLiteral(t) => self.template(t),
            Expression::Identifier(id) => self.ident_value(id, exp),
            Expression::UnaryExpression(u) => self.unary_expr(u, exp),
            Expression::BinaryExpression(b) => self.binary(b, exp),
            Expression::LogicalExpression(l) => self.logical(l, exp),
            Expression::ConditionalExpression(c) => self.ternary(c, exp),
            Expression::StaticMemberExpression(m) => self.static_member(m),
            Expression::ComputedMemberExpression(c) => self.index_get(c),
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
            Expression::ThisExpression(x) => {
                self.check_this_ready(x.span)?;
                self.this_expr(x.span)
            }
            Expression::AwaitExpression(a) => self.await_value(a),
            Expression::ChainExpression(ch) => self.optional_chain(ch),
            other => err(other.span(), "expression not supported"),
        }
    }

    pub(crate) fn logical(&mut self, l: &'s LogicalExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        match l.operator {
            LogicalOperator::And | LogicalOperator::Or => self.and_or(l),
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
                let wide = match &inner {
                    Ty::Lits(set)
                        if exp == Some(&Ty::Str) || self.leaves_set(&l.right, *set)? =>
                    {
                        Some(*set)
                    }
                    _ => None,
                };
                let out = if wide.is_some() {
                    Ty::Str
                } else {
                    inner.clone()
                };
                let bt = self.block_type(&out);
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
                    if let Some(set) = wide {
                        self.widen(set);
                    }
                }
                self.labels.push(Label::Other);
                self.e(I::Else);
                self.expr_as(&l.right, &out)?;
                self.labels.pop();
                self.e(I::End);
                Ok(out)
            }
        }
    }

    pub(crate) fn call(&mut self, c: &'s CallExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        if c.optional {
            return err(c.span, "optional call is not supported");
        }
        let args = plain_args(c)?;
        let callee = unparen(&c.callee);
        if let Some(name) = self.space_fn(callee) {
            return self.fn_call(c, name, &args);
        }
        if let Expression::StaticMemberExpression(m) = callee {
            return self.method_call(c, m, &args, exp);
        }
        let Some(name) = ident_of(callee) else {
            return err(c.span, "only named functions can be called");
        };
        self.fn_call(c, name, &args)
    }

    fn method_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: &[&'s Expression<'s>],
        exp: Option<&Ty>,
    ) -> R<Ty> {
        let method = m.property.name.as_str();
        if matches!(method, "then" | "catch" | "finally")
            && let Expression::CallExpression(inner) = unparen(&m.object)
            && let Some(name) = ident_of(unparen(&inner.callee))
            && self
                .host_fns
                .get(name)
                .or_else(|| self.fns.get(name))
                .is_some_and(|s| s.asy.is_some())
        {
            if self.asy.is_none() || !self.lam_stack.is_empty() {
                return self.unawaited(inner.span, name, false);
            }
            return err_rule(
                m.property.span,
                "no-then",
                format!(
                    "a promise has no `.{method}`: write `const v = await {name}(...);` as its own statement, then use `v`"
                ),
            );
        }
        if c.type_arguments.is_some() {
            return err(
                c.span,
                format!("`{method}` takes no type arguments: methods are not generic"),
            );
        }
        if ident_of(&m.object) == Some("Math") {
            return self.math_call(c, m, args);
        }
        if method == "push"
            && let at @ Ty::Array(..) = self.expr_type_of_code(&m.object)?
        {
            return self.push_call(c, m, &at, args);
        }
        let ot = self.expr_type_of_code(&m.object)?;
        if method == "toFixed" && matches!(ot, Ty::F64 | Ty::I64 | Ty::Dec) {
            return self.fixed_call(&m.object, &ot, args, c.span);
        }
        if ot == Ty::Dec {
            return self.dec_method(&m.object, method, args, c.span);
        }
        if ot == Ty::Str || matches!(ot, Ty::Lits(_)) {
            return self.string_method(&m.object, method, args, c.span);
        }
        if method == "join" && matches!(ot, Ty::Array(..)) {
            return self.join(&m.object, args, c.span);
        }
        if is_value_method(method) && matches!(ot, Ty::Array(..)) {
            return self.array_value_method(&m.object, method, args, c.span);
        }
        if is_array_method(method) && matches!(ot, Ty::Array(..)) {
            return self.array_method(&m.object, method, args, exp, c.span);
        }
        if let Some(ci) = self.class_of(&ot) {
            return self.class_method_call(c, m, ci, &ot, args);
        }
        if let Ty::Res(ri) = ot {
            return self.res_method_call(c, m, ri, args);
        }
        err(m.span, format!("method `{method}` is not supported"))
    }

    fn math_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        let method = m.property.name.as_str();
        let (n, i) = match method {
            "sqrt" => (1, I::F64Sqrt),
            "floor" => (1, I::F64Floor),
            "ceil" => (1, I::F64Ceil),
            "abs" => (1, I::F64Abs),
            "trunc" => (1, I::F64Trunc),
            "min" => (2, I::F64Min),
            "max" => (2, I::F64Max),
            "round" => (1, I::Nop),
            _ => return err(m.span, format!("Math.{method} is not supported")),
        };
        if args.len() != n {
            return err(c.span, format!("Math.{method} takes {n} argument(s)"));
        }
        for a in args {
            self.expr_as(a, &Ty::F64)?;
        }
        if method == "round" {
            self.js_round();
        } else {
            self.e(i);
        }
        Ok(Ty::F64)
    }

    fn push_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        at: &Ty,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        if args.len() != 1 {
            return err(c.span, "push takes one value");
        }
        self.check_frozen(&m.object)?;
        self.writable(&m.object, at)?;
        let Ty::Array(el, _) = self.expr(&m.object, None)? else {
            unreachable!()
        };
        let el = *el;
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        self.expr_as(args[0], &el)?;
        let val = self.new_local(&el);
        self.set_vals(val, &el);
        self.e(I::LocalGet(arr));
        self.e(I::I32Const(1 << el.elem_shift()));
        self.e(I::Call(self.fb + F_RESERVE));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
        for k in 0..el.vals().len() as u32 {
            self.e(I::LocalGet(val + k));
        }
        self.store(&el, 0);
        self.e(I::LocalGet(arr));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::I32Store(ma(0, 2)));
        Ok(Ty::Void)
    }

    fn class_method_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        ci: usize,
        ot: &Ty,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        let method = m.property.name.as_str();
        let Some(md) = self.classes[ci].methods.iter().find(|x| x.name == method) else {
            return err_rule(
                m.span,
                "known-method",
                format!("{} has no method `{method}`", self.ty_name(ot)),
            );
        };
        if md.private && self.cur_class != Some(ci) {
            return err_rule(
                m.span,
                "private-stays-inside",
                format!("`{method}` is private to {}", self.ty_name(ot)),
            );
        }
        let sig = md.sig.clone();
        if ot.readonly() {
            return err(
                m.span,
                format!(
                    "{} is readonly, and a method may change it: call methods on a value that is not readonly",
                    self.ty_name(ot)
                ),
            );
        }
        if sig.asy.is_some() {
            let obj = ident_of(&m.object).unwrap_or("x");
            return self.unawaited(c.span, &format!("{obj}.{method}"), true);
        }
        self.expr(&m.object, None)?;
        if !self.args_fit(Some(sig.idx), args.len(), sig.params.len()) {
            return err(
                c.span,
                format!("`{method}` takes {} argument(s)", sig.params.len()),
            );
        }
        for (a, p) in args.iter().zip(&sig.params) {
            self.expr_as(a, p)?;
        }
        self.fill_defaults(Some(sig.idx), args.len(), &sig.params, c.span)?;
        self.e(I::Call(sig.idx));
        Ok(sig.ret)
    }

    fn res_method_call(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        ri: usize,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        let method = m.property.name.as_str();
        if self.resources[ri].asy_methods.iter().any(|x| x.0 == method) {
            let obj = self.ty_name(&Ty::Res(ri));
            return self.unawaited(c.span, &format!("{obj}.{method}"), true);
        }
        let Some((_, idx, ps, r)) = self.resources[ri]
            .methods
            .iter()
            .find(|x| x.0 == method)
            .cloned()
        else {
            return err_rule(
                m.span,
                "known-method",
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
        Ok(r)
    }

    fn fn_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &'s str,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        if self.lookup(name).is_none() && self.gfns.contains_key(name) {
            return self.generic_fn_call(c, name, args);
        }
        if c.type_arguments.is_some() {
            return err(c.span, format!("`{name}` takes no type arguments"));
        }
        if let Some(l) = self.lookup(name) {
            return match l.lam {
                Some(k) => self.call_local(k, args, c.span),
                None => err(
                    c.callee.span(),
                    format!(
                        "`{name}` here is a value of type {}, not a function: rename it to call the function `{name}`",
                        self.ty_name(&l.ty.clone())
                    ),
                ),
            };
        }
        if let Some(r) = self.builtin_call(c, name, args) {
            return r;
        }
        if let Some(sig) = self
            .host_fns
            .get(name)
            .cloned()
            .or_else(|| self.fns.get(name).cloned())
            && sig.asy.is_some()
        {
            return self.unawaited(c.span, name, false);
        }
        if let Some(sig) = self.host_fns.get(name).cloned() {
            self.simple_call(c, name, args, &sig.params, Ty::Void, vec![])?;
            self.call_import(sig.idx, &sig.params, &sig.ret);
            return Ok(sig.ret);
        }
        let Some(sig) = self.fns.get(name).cloned() else {
            return err(c.span, format!("unknown function `{name}`"));
        };
        self.simple_call(
            c,
            name,
            args,
            &sig.params,
            sig.ret.clone(),
            vec![I::Call(sig.idx)],
        )
    }

    fn generic_fn_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &'s str,
        args: &[&'s Expression<'s>],
    ) -> R<Ty> {
        let sig = self.generic_call(name, c.type_arguments.as_deref(), args, c.span)?;
        if sig.asy.is_some() {
            return self.unawaited(c.span, name, false);
        }
        if !self.args_fit(Some(sig.idx), args.len(), sig.params.len()) {
            return err(
                c.span,
                format!("`{name}` takes {} argument(s)", sig.params.len()),
            );
        }
        for (a, p) in args.iter().zip(&sig.params) {
            self.expr_as(a, p)?;
        }
        self.fill_defaults(Some(sig.idx), args.len(), &sig.params, c.span)?;
        self.call_import(sig.idx, &sig.params, &sig.ret);
        Ok(sig.ret)
    }

    fn simple_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: &[&'s Expression<'s>],
        ps: &[Ty],
        r: Ty,
        ins: Vec<I<'static>>,
    ) -> R<Ty> {
        let fid = match ins.as_slice() {
            [I::Call(k)] => Some(*k),
            _ => None,
        };
        if !self.args_fit(fid, args.len(), ps.len()) {
            return err(c.span, format!("`{name}` takes {} argument(s)", ps.len()));
        }
        for (a, p) in args.iter().zip(ps) {
            self.expr_as(a, p)?;
        }
        self.fill_defaults(fid, args.len(), ps, c.span)?;
        for i in ins {
            match i {
                I::I64TruncF64S => self.marked(TrapKind::Convert, i),
                I::I64DivS => self.idiv(),
                I::Unreachable => self.trap(TrapKind::Assert),
                _ => self.e(i),
            }
        }
        Ok(r)
    }

    fn builtin_call(
        &mut self,
        c: &'s CallExpression<'s>,
        name: &str,
        args: &[&'s Expression<'s>],
    ) -> Option<R<Ty>> {
        let (ps, r, ins): (&[Ty], Ty, Vec<I<'static>>) = match name {
            "toF64" => (&[Ty::I64], Ty::F64, vec![I::F64ConvertI64S]),
            "toI64" => (&[Ty::F64], Ty::I64, vec![I::I64TruncF64S]),
            "idiv" => (&[Ty::I64, Ty::I64], Ty::I64, vec![I::I64DivS]),
            "assert" => (
                &[Ty::Bool],
                Ty::Void,
                vec![I::I32Eqz, I::If(BlockType::Empty), I::Unreachable, I::End],
            ),
            "drop" => return Some(self.drop_call(c, args)),
            "decimal" | "parseDecimal" | "toDecimal" => {
                return Some(self.dec_builtin(c, name, args));
            }
            "parseInt" | "parseFloat" | "Number" => return Some(self.parse_call(c, name, args)),
            "places" => return Some(self.places_call(c, args)),
            _ => return None,
        };
        Some(self.simple_call(c, name, args, ps, r, ins))
    }

    fn drop_call(&mut self, c: &'s CallExpression<'s>, args: &[&'s Expression<'s>]) -> R<Ty> {
        if args.len() != 1 {
            return err(c.span, "drop takes one resource");
        }
        self.check_drop(args[0])?;
        let t = self.expr(args[0], None)?;
        let Ty::Res(ri) = t else {
            return err_rule(
                c.span,
                "drop-resources-only",
                format!("drop takes a resource, got {}", self.ty_name(&t)),
            );
        };
        self.e(I::Call(self.resources[ri].drop_idx));
        Ok(Ty::Void)
    }

    fn object_shape(
        &self,
        o: &'s ObjectExpression<'s>,
        want: Option<&Ty>,
        from: Option<&Ty>,
    ) -> R<Shape> {
        let cls_t = match (want, from) {
            (Some(Ty::Struct(i, _)), _) | (None, Some(Ty::Struct(i, _))) => {
                self.structs[*i].cls.map(|_| *i)
            }
            _ => None,
        };
        if let Some(i) = cls_t {
            let n = self.structs[i].name.clone();
            return err_rule(
                o.span,
                "new-for-classes",
                format!("{n} is a class: make it with `new {n}(...)`, not an object literal"),
            );
        }
        Ok(match (want, from) {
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
                            Some(s.value.as_str().unwrap_or("").to_owned())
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
                    return err_rule(
                        o.span,
                        "known-kind",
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
        })
    }

    fn spread_source(
        &mut self,
        spread: Option<&'s SpreadElement<'s>>,
        from: Option<&Ty>,
        rty: &Ty,
    ) -> R<Option<u32>> {
        Ok(match (spread, from) {
            (Some(s), Some(ft)) => {
                if ft.plain() != *rty {
                    return err(
                        s.argument.span(),
                        format!(
                            "expected {}, got {}: a spread copies an object of the same type",
                            self.ty_name(rty),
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
        })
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
        let (fields, base, rty, tag) = self.object_shape(o, want, from.as_ref())?;
        let size = base + slots_size(&fields);
        let src = self.spread_source(spread, from.as_ref(), &rty)?;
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
            self.store(&ft, base + slot_off(&fields, fi));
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
        let exp = match exp {
            Some(Ty::Null(t)) => Some(&**t),
            e => e,
        };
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
