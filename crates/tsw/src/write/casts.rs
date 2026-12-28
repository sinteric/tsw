use wasm_encoder::{Instruction as I, ValType};

use crate::folds;
use crate::known::Value;
use crate::mixes::unfolded;
use crate::sites::TrapKind;
use crate::types::{Num, Ty};

use super::Out;
use super::fixed::{Fixed, inside, present};

impl Out<'_> {
    pub(crate) fn cast(&mut self, from: &Ty, to: &Ty) {
        let (from, to) = (&unfolded(from), &unfolded(to));
        if self.t.assignable(from, to) {
            return self.coerce(from, to);
        }
        match (from, to) {
            (Ty::Null(a, _), Ty::Null(b, _)) => self.where_there(a, to, |s| s.cast(a, b)),
            (Ty::Null(a, _), Ty::NullLit) => self.is_nothing(a, true),
            (Ty::Null(..), b) => {
                self.there(from);
                self.cast(from.there(), b);
            }
            (a, Ty::Null(b, _)) => {
                self.cast(a, b);
                if !b.is_ptr() {
                    self.e(I::I32Const(1));
                }
            }
            (Ty::Mix(..), to) => self.cast_parts(from, to),
            (a, Ty::Mix(all)) => {
                let part = all.iter().find(|b| self.t.castable(a, b));
                let part = part.expect("the checker found a part for it");
                self.cast(a, part);
                self.boxed(part);
            }
            (Ty::Str | Ty::Lits(_) | Ty::Forms(_), Ty::Lits(_)) | (Ty::Bool, Ty::Is(_)) => {
                self.coerce(from, to);
            }
            (Ty::Lits(set), Ty::Forms(all)) => {
                self.widen(*set);
                self.check_form(all);
            }
            (Ty::Str | Ty::Forms(_), Ty::Forms(all)) => self.check_form(all),
            (_, Ty::Nums(n, vals)) => {
                let given = from.num().expect("only a number is one of some");
                self.one_of_numbers(given, vals);
                self.num_convert(given, *n);
            }
            (Ty::Made, to) => {
                let p = self.tmp(ValType::I32);
                self.e(I::LocalTee(p));
                self.holds(from, to);
                self.stop_if_zero();
                self.e(I::LocalGet(p));
            }
            _ => self.cast_object(from, to),
        }
    }

    fn cast_parts(&mut self, from: &Ty, to: &Ty) {
        let bt = self.block_type(to);
        self.by_part(from, bt, |s, part, p| {
            if !s.t.castable(part, to) {
                return s.trap(TrapKind::Assert);
            }
            s.e(I::LocalGet(p));
            let same =
                s.t.part_with(to, part)
                    .filter(|_| matches!(to, Ty::Mix(..)));
            if !same.is_some_and(|t| s.t.stored_alike(part, &t)) {
                s.load(part, 0);
                s.cast(part, to);
            }
        });
    }

    fn one_of_numbers(&mut self, n: Num, vals: &[Value]) {
        let x = self.is_among(n, vals);
        self.stop_if_zero();
        self.get_vals(x, &Ty::Num(n));
    }

    pub(crate) fn is_among(&mut self, n: Num, vals: &[Value]) -> u32 {
        let ty = Ty::Num(n);
        let x = self.new_local(&ty);
        self.set_vals(x, &ty);
        for (i, v) in vals.iter().enumerate() {
            self.get_vals(x, &ty);
            match (n, v.number()) {
                (Num::F64, v) => self.e(I::F64Const(v.into())),
                (Num::F32, v) => self.e(I::F32Const((v as f32).into())),
                (n, v) => self.num_const_int(n, v as i128),
            }
            self.num_eq(n, true);
            if i > 0 {
                self.e(I::I32Or);
            }
        }
        x
    }

    pub(crate) fn fixed_cast(&self, v: Fixed, from: &Ty, to: &Ty) -> Option<Fixed> {
        let (from, to) = (&unfolded(from), &unfolded(to));
        if self.t.assignable(from, to) {
            return self.fixed_as(v, from, to);
        }
        match (from, to) {
            (Ty::Null(a, _), Ty::Null(b, _)) => match inside(v) {
                Some(v) => Some(present(self.fixed_cast(v, a, b)?, b)),
                None => Some(Fixed::Nothing),
            },
            (Ty::Null(a, _), b) => self.fixed_cast(inside(v)?, a, b),
            (a, Ty::Null(b, _)) => Some(present(self.fixed_cast(v, a, b)?, b)),
            (Ty::Mix(..), to) => {
                let Fixed::Box(at, inner, part) = &v else {
                    return None;
                };
                let part = self.boxed_part(from, *at, part)?;
                let same = self.t.part_with(to, &part);
                if matches!(to, Ty::Mix(..)) && same.is_some_and(|t| self.t.stored_alike(&part, &t))
                {
                    return Some(v);
                }
                let castable = self.t.castable(&part, to);
                castable.then(|| self.fixed_cast((**inner).clone(), &part, to))?
            }
            (a, Ty::Mix(all)) => {
                let part = all.iter().find(|b| self.t.castable(a, b))?;
                self.fixed_box(self.fixed_cast(v, a, part)?, part)
            }
            (Ty::Str | Ty::Lits(_) | Ty::Forms(_), Ty::Lits(_) | Ty::Forms(_))
            | (Ty::Bool, Ty::Is(_)) => self.fixed_as(v, from, to),
            (_, Ty::Nums(n, vals)) => {
                let Fixed::Bits(x) = v else { return None };
                let x = f64::from_bits(folds::converted(*n, Num::F64, x)?);
                vals.iter().any(|v| v.number() == x).then_some(v)
            }
            _ => self.fixed_member(v, from, to),
        }
    }

    fn fixed_member(&self, v: Fixed, from: &Ty, to: &Ty) -> Option<Fixed> {
        let kept = self.t.cast_members(from, to)?;
        let (Ty::Union(u, _) | Ty::Cases(u, ..)) = kept else {
            return None;
        };
        let tag = &self.t.unions[u].tag;
        let st = self.t.members(from)[0];
        let own = self.part_of(&v, from, self.t.field_named(st, tag)?)?;
        let own = match own {
            Fixed::Bits(own) => own,
            _ => return None,
        };
        let members = self.t.members(&kept);
        let cases = self.t.cases_of(u, |st| members.contains(&st));
        let is_kept = cases.into_iter().any(|v| match self.t.kind_of(u, v) {
            Some(Value::Str(s)) => self.lit_id(&s) as u64 == own,
            Some(Value::Bool(b)) => u64::from(b) == own,
            _ => false,
        });
        is_kept.then_some(v)
    }

    fn cast_object(&mut self, from: &Ty, to: &Ty) {
        if let Some(kept) = self.t.cast_members(from, to) {
            let p = self.tmp(ValType::I32);
            self.e(I::LocalTee(p));
            self.holds(from, &kept);
            self.stop_if_zero();
            self.e(I::LocalGet(p));
            return;
        }
        let Ty::Struct(st, _) = to else {
            unreachable!("the checker refuses any other cast")
        };
        self.still_a(*st);
    }
}
