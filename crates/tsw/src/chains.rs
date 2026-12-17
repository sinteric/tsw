use std::collections::HashMap;

use oxc_ast::ast::{
    BinaryExpression, BinaryOperator as B, Expression, LogicalExpression, LogicalOperator,
};
use oxc_span::GetSpan;
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::{F_ALLOC, F_SJOIN, TID_RAW, ma};
use crate::syntax::{and_nonnull, flexible, kind_test, or_isnull, unparen};
use crate::types::{Label, Ty};
use crate::{R, err, err_rule};

const JOIN_FROM: usize = 4;

fn is_cmp(op: B) -> bool {
    matches!(
        op,
        B::LessThan | B::LessEqualThan | B::GreaterThan | B::GreaterEqualThan
    )
}

fn is_eq(op: B) -> bool {
    matches!(op, B::StrictEquality | B::StrictInequality)
}

fn left_hint(op: B, exp: Option<&Ty>) -> Option<Ty> {
    match op {
        _ if is_cmp(op) || is_eq(op) => None,
        B::Division if exp.is_none() => Some(Ty::F64),
        _ => exp.cloned(),
    }
}

fn reject_op(b: &BinaryExpression<'_>) -> R<()> {
    match b.operator {
        B::Equality | B::Inequality => err(b.span, "`==`/`!=` are not allowed: use `===`/`!==`"),
        B::In | B::Instanceof => err(b.span, "`in`/`instanceof` are not allowed"),
        B::Exponential | B::ShiftRightZeroFill => err(b.span, "this operator is not supported yet"),
        _ => Ok(()),
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn binary(&mut self, b: &'s BinaryExpression<'s>, exp: Option<&Ty>) -> R<Ty> {
        reject_op(b)?;
        if is_eq(b.operator)
            && let Some(t) = self.eq_special(b)?
        {
            return Ok(t);
        }
        let mut spine: Vec<(&'s BinaryExpression<'s>, Option<Ty>)> = vec![(b, exp.cloned())];
        loop {
            let (n, hint) = spine.last().map(|(n, h)| (*n, h.clone())).unwrap();
            let Expression::BinaryExpression(l) = &n.left else {
                break;
            };
            let lh = left_hint(n.operator, hint.as_ref());
            if is_eq(l.operator) {
                break;
            }
            spine.push((l, lh));
        }
        let k = spine.len();
        let mut flex = vec![false; k];
        flex[k - 1] = flexible(self.src, &spine[k - 1].0.left);
        for i in (0..k - 1).rev() {
            let c = spine[i + 1].0;
            flex[i] = matches!(c.operator, B::Addition | B::Subtraction | B::Multiplication)
                && flex[i + 1]
                && flexible(self.src, &c.right);
        }
        let decides = (0..k).find(|&i| flex[i] && !flexible(self.src, &spine[i].0.right));
        let last = decides.unwrap_or(k - 1);
        for (n, _) in &spine[1..=last] {
            reject_op(n)?;
        }
        let (n, nexp) = &spine[last];
        let lh = left_hint(n.operator, nexp.as_ref());
        let mut lt = if decides.is_some() {
            let (rt, rcode) = self.buffered(|s| s.expr(&n.right, lh.as_ref()))?;
            if rt == Ty::Dec {
                return self.dec_op(n);
            }
            if n.operator == B::Addition && rt == Ty::Str {
                self.mixed_add(&Ty::I64, &rt, n.span)?;
            }
            self.expr_as(&n.left, &rt)?;
            self.code.extend(rcode);
            self.apply_op(n, rt)?
        } else {
            let lt = self.expr(&n.left, lh.as_ref())?;
            self.step(n, lt)?
        };
        let mut i = last;
        while i > 0 {
            let next = i - 1;
            if lt == Ty::Str {
                let run = (0..=next)
                    .rev()
                    .take_while(|&j| spine[j].0.operator == B::Addition)
                    .count();
                if run + 1 >= JOIN_FROM {
                    let nodes: Vec<_> = (next + 1 - run..=next).rev().map(|j| spine[j].0).collect();
                    lt = self.join_run(&nodes)?;
                    i = next + 1 - run;
                    continue;
                }
            }
            lt = self.step(spine[next].0, lt)?;
            i = next;
        }
        Ok(lt)
    }

    fn step(&mut self, n: &'s BinaryExpression<'s>, lt: Ty) -> R<Ty> {
        let lt = match lt {
            Ty::Lits(set) if !is_eq(n.operator) => {
                self.widen(set);
                Ty::Str
            }
            t => t,
        };
        let rt = self.expr(&n.right, (lt != Ty::Dec).then_some(&lt))?;
        if n.operator == B::Addition {
            self.mixed_add(&lt, &rt, n.span)?;
        }
        if lt == Ty::Dec || rt == Ty::Dec {
            return self.dec_op(n);
        }
        if is_eq(n.operator) && (matches!(lt, Ty::Lits(_)) || matches!(rt, Ty::Lits(_))) {
            return self.lits_eq(n, &lt, &rt);
        }
        if matches!((&lt, &rt), (Ty::I64, Ty::F64) | (Ty::F64, Ty::I64)) {
            return err_rule(
                n.span,
                "no-mixed-numbers",
                format!(
                    "cannot mix {} and {}: convert one side with `toF64(...)` or `toI64(...)`; a number written without a type, like `const k = 2`, is i64",
                    self.ty_name(&lt),
                    self.ty_name(&rt)
                ),
            );
        }
        self.fit(&rt, &lt, n.right.span())?;
        self.apply_op(n, lt)
    }

    fn join_run(&mut self, nodes: &[&'s BinaryExpression<'s>]) -> R<Ty> {
        let pieces = nodes.len() as u32 + 1;
        let first = self.tmp(ValType::I32);
        let blk = self.tmp(ValType::I32);
        self.e(I::LocalSet(first));
        self.e(I::I32Const((12 + 4 * pieces) as i32));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(blk));
        self.e(I::I32Const(pieces as i32));
        self.e(I::I32Store(ma(0, 2)));
        self.e(I::LocalGet(blk));
        self.e(I::I32Const(pieces as i32));
        self.e(I::I32Store(ma(4, 2)));
        self.e(I::LocalGet(blk));
        self.e(I::LocalGet(blk));
        self.e(I::I32Const(12));
        self.e(I::I32Add);
        self.e(I::I32Store(ma(8, 2)));
        self.e(I::LocalGet(blk));
        self.e(I::LocalGet(first));
        self.e(I::I32Store(ma(12, 2)));
        for (t, n) in nodes.iter().enumerate() {
            self.e(I::LocalGet(blk));
            let rt = self.expr(&n.right, Some(&Ty::Str))?;
            self.mixed_add(&Ty::Str, &rt, n.span)?;
            self.fit(&rt, &Ty::Str, n.right.span())?;
            self.e(I::I32Store(ma(16 + 4 * t as u32, 2)));
        }
        let empty = self.intern("");
        self.e(I::LocalGet(blk));
        self.e(I::I32Const(empty));
        self.e(I::Call(self.fb + F_SJOIN));
        Ok(Ty::Str)
    }

    fn eq_special(&mut self, b: &'s BinaryExpression<'s>) -> R<Option<Ty>> {
        let pair = match (unparen(&b.left), unparen(&b.right)) {
            (Expression::StaticMemberExpression(m), Expression::StringLiteral(s))
            | (Expression::StringLiteral(s), Expression::StaticMemberExpression(m))
                if m.property.name.as_str() == "kind" =>
            {
                Some((m, s))
            }
            _ => None,
        };
        let pair = match pair {
            Some((m, lit))
                if matches!(
                    self.expr_type_of_code(&m.object)?,
                    Ty::Union(..) | Ty::Variant(..)
                ) =>
            {
                Some((m, lit))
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
                return err_rule(
                    lit.span,
                    "known-kind",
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
            return Ok(Some(Ty::Bool));
        }
        let (l_null, r_null) = (
            matches!(unparen(&b.left), Expression::NullLiteral(_)),
            matches!(unparen(&b.right), Expression::NullLiteral(_)),
        );
        if !(l_null || r_null) {
            return Ok(None);
        }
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
        Ok(Some(Ty::Bool))
    }

    fn lits_eq(&mut self, n: &'s BinaryExpression<'s>, lt: &Ty, rt: &Ty) -> R<Ty> {
        let equal = n.operator == B::StrictEquality;
        match (lt, rt) {
            (Ty::Lits(a), Ty::Lits(b)) => {
                self.both_lits(*a, *b, n.span)?;
                self.e(if equal { I::I32Eq } else { I::I32Ne });
            }
            (Ty::Lits(a), Ty::Str) => {
                let r = self.tmp(ValType::I32);
                self.e(I::LocalSet(r));
                self.widen(*a);
                self.e(I::LocalGet(r));
                self.str_eq(equal);
            }
            (Ty::Str, Ty::Lits(b)) => {
                self.widen(*b);
                self.str_eq(equal);
            }
            (l, r) => {
                return err(
                    n.span,
                    format!(
                        "cannot compare {} with {}",
                        self.ty_name(l),
                        self.ty_name(r)
                    ),
                );
            }
        }
        Ok(Ty::Bool)
    }

    fn apply_op(&mut self, b: &'s BinaryExpression<'s>, t: Ty) -> R<Ty> {
        if is_eq(b.operator) && t == Ty::Str {
            self.str_eq(b.operator == B::StrictEquality);
            return Ok(Ty::Bool);
        }
        if is_eq(b.operator) {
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
        if is_cmp(b.operator) && t == Ty::Str {
            self.str_order(b.operator);
            return Ok(Ty::Bool);
        }
        if is_cmp(b.operator) {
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

    pub(crate) fn and_or(&mut self, l: &'s LogicalExpression<'s>) -> R<Ty> {
        let op = l.operator;
        let is_and = op == LogicalOperator::And;
        let mut spine = vec![l];
        loop {
            let n = *spine.last().unwrap();
            let Expression::LogicalExpression(c) = &n.left else {
                break;
            };
            if c.operator != op {
                break;
            }
            spine.push(c);
        }
        let bottom = *spine.last().unwrap();
        self.cond(&bottom.left)?;
        let mut names = vec![];
        let mut all_null = true;
        if is_and {
            and_nonnull(&bottom.left, &mut names);
        } else {
            all_null = or_isnull(&bottom.left, &mut names);
        }
        for n in spine.iter().rev() {
            self.e(I::If(BlockType::Result(ValType::I32)));
            self.labels.push(Label::Other);
            self.scopes.push(HashMap::new());
            if is_and {
                self.narrow_null(&names);
                if let Some((nm, k, eq)) = kind_test(&n.left) {
                    self.narrow_kind(nm, &k, eq);
                }
                self.cond(&n.right)?;
                self.e(I::Else);
                self.e(I::I32Const(0));
            } else {
                self.e(I::I32Const(1));
                self.e(I::Else);
                if all_null {
                    self.narrow_null(&names);
                }
                self.cond(&n.right)?;
            }
            self.scopes.pop();
            self.labels.pop();
            self.e(I::End);
            if is_and {
                and_nonnull(&n.right, &mut names);
            } else if all_null {
                all_null = or_isnull(&n.right, &mut names);
            }
        }
        Ok(Ty::Bool)
    }
}
