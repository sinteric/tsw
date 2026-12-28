use wasm_encoder::Instruction as I;

use crate::ir::{Expr, Keyed, Kind};
use crate::types::Ty;

use super::Out;

impl<'c> Out<'c> {
    pub(crate) fn keyed(&mut self, k: &'c Keyed, ty: &Ty) {
        if let Some(fields) = plain_fields(k) {
            let ft = self.field_by_key((&k.on, &k.key), &fields);
            self.load(&ft, 0);
            return;
        }
        self.expr(&k.on);
        let at = self.var(k.at);
        self.set_vals(at, &k.on.ty);
        let ids = self.key_ids(&k.key);
        self.expr(&k.key);
        let key = self.tmp(wasm_encoder::ValType::I32);
        self.e(I::LocalSet(key));
        let bt = self.block_type(ty);
        let Some(((_, last), all)) = k.arms.split_last() else {
            self.e(I::Unreachable);
            return;
        };
        for (at, x) in all {
            self.is_one_of(key, &[ids[*at]]);
            self.e(I::If(bt));
            self.expr(x);
            self.e(I::Else);
        }
        self.expr(last);
        for _ in all {
            self.e(I::End);
        }
    }

    fn key_ids(&self, key: &Expr) -> Vec<i32> {
        if key.ty == Ty::Bool {
            return vec![0, 1];
        }
        let set = key.ty.plain_lits().expect("a key names a field");
        self.set_ids(set)
    }

    pub(crate) fn field_by_key(
        &mut self,
        (on, key): (&'c Expr, &'c Expr),
        fields: &[(usize, usize)],
    ) -> Ty {
        let ids = self.key_ids(key);
        let ids: Vec<i32> = fields.iter().map(|(k, _)| ids[*k]).collect();
        let at = fields.iter().map(|(_, i)| self.field_at(&on.ty, *i));
        let (offs, tys): (Vec<u32>, Vec<Ty>) = at.unzip();
        let offs: Vec<i32> = offs.into_iter().map(u32::cast_signed).collect();
        self.expr(on);
        self.expr(key);
        self.select_by(&ids, &offs);
        self.e(I::I32Add);
        tys.into_iter().next().expect("a key names a field")
    }
}

fn plain_fields(k: &Keyed) -> Option<Vec<(usize, usize)>> {
    let field = |(at, x): &(usize, Expr)| match &x.kind {
        Kind::Field(on, i) if matches!(on.kind, Kind::Local(l) if l == k.at) => Some((*at, *i)),
        _ => None,
    };
    let fields: Vec<(usize, usize)> = k.arms.iter().map(field).collect::<Option<_>>()?;
    let ty = |x: &Expr| x.ty.clone();
    let first = ty(&k.arms.first()?.1);
    k.arms.iter().all(|(_, x)| x.ty == first).then_some(fields)
}
