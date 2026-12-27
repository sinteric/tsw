use std::borrow::Cow;

use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::check::Checked;
use crate::ir::{Expr, Func, FuncId, Kind, LocalId, Shape};
use crate::layout::ma;
use crate::types::{StructDef, Ty};
use crate::typetab::Types;

use super::Out;
use super::errors::THROWN;

pub(crate) const RUNNING: i64 = -2;
const CODE: usize = 1;
const HELD: usize = 2;
const CLOSING: usize = 3;

struct Made {
    code: u32,
    func: FuncId,
}

fn made(t: &Types, funcs: &[Option<Func>], on: &Ty) -> Vec<Made> {
    let Ty::Struct(_, ro) = on else {
        unreachable!("only a generator goes on")
    };
    let all = funcs.iter().enumerate().filter_map(|(func, f)| {
        let Shape::Steps(st) = f.as_ref()?.shape else {
            return None;
        };
        Some((func, st))
    });
    let fits = |(code, (func, st)): (u32, (FuncId, usize))| {
        let alike = t.stored_alike(&Ty::Struct(st, *ro), on);
        alike.then_some(Made { code, func })
    };
    (0..).zip(all).filter_map(fits).collect()
}

pub(crate) fn made_for(checked: &Checked, on: &Ty) -> Vec<FuncId> {
    let all = made(&checked.types, &checked.funcs, on);
    all.into_iter().map(|m| m.func).collect()
}

pub(crate) fn flat(fields: &[(String, Ty)]) -> Vec<(String, Ty)> {
    let mut out = vec![];
    for (name, ty) in fields {
        match ty {
            Ty::Null(t, _) if !t.is_ptr() => {
                out.push((name.clone(), (**t).clone()));
                out.push((format!("{name}$there"), Ty::Bool));
            }
            t => out.push((name.clone(), t.clone())),
        }
    }
    out
}

impl<'c> Out<'c> {
    pub(crate) fn steps_frame(&mut self, f: FuncId, st: usize) -> usize {
        let fields = flat(self.t.fields(st));
        let name = format!("{}${f}$steps", self.func(f).name);
        self.t.structs.push(StructDef::of(name, fields).into());
        self.t.structs.len() - 1
    }

    fn steps_struct(&self) -> usize {
        let func = self.func.expect("a function is being written");
        match func.shape {
            Shape::Steps(st) => st,
            _ => unreachable!("only a generator yields"),
        }
    }

    pub(crate) fn head_len(&self, f: &Func) -> u32 {
        match f.shape {
            Shape::Steps(st) => flat(self.t.fields(st)).len() as u32,
            _ => self.result_off() / 8 + f.ret.slots(),
        }
    }

    pub(crate) fn started(&mut self, f: FuncId, fp: u32) {
        let Shape::Steps(st) = self.func(f).shape else {
            self.e(I::LocalGet(fp));
            self.e(I::Call(self.fn_at[f].resume));
            return;
        };
        let before = self.funcs[..f].iter().flatten();
        let code = before
            .filter(|f| matches!(f.shape, Shape::Steps(_)))
            .count();
        self.e(I::LocalGet(fp));
        self.e(I::I64Const(code as i64));
        self.e(I::I64Store(ma(self.field_off(st, CODE), 3)));
    }

    pub(crate) fn generator(&mut self, f: FuncId, kept: &[LocalId]) {
        for id in kept {
            let at = self.var(*id);
            let n = match self.is_cell(*id) {
                true => 1,
                false => self.local_ty(*id).vals().len() as u32,
            };
            for k in 0..n {
                self.e(I::LocalGet(at + k));
            }
        }
        self.e(I::Call(self.fn_at[f].idx));
    }

    pub(crate) fn hand_over(&mut self, x: &'c Expr, k: i64) {
        let st = self.steps_struct();
        let fp = self.fp();
        self.first_time();
        self.e(I::LocalGet(fp));
        self.args(std::slice::from_ref(x));
        self.store(&x.ty, self.field_off(st, HELD));
        self.spill(false);
        self.set_state(k);
        self.e(I::Return);
        self.when_resumed();
        self.e(I::End);
        let closing = self.field_off(st, CLOSING);
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(closing, 2)));
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(fp));
        self.e(I::I32Const(0));
        self.e(I::I32Store(ma(closing, 2)));
        self.return_stmt(None);
        self.e(I::End);
    }

    pub(crate) fn resume(&mut self, on: &'c Expr) {
        let Ty::Struct(st, _) = on.ty else {
            unreachable!("only a generator goes on")
        };
        let all = made(&self.t, self.funcs, &on.ty);
        self.expr(on);
        let at = self.tmp(ValType::I32);
        self.e(I::LocalSet(at));
        self.e(I::Block(BlockType::Empty));
        self.e(I::Block(BlockType::Empty));
        if let (Some(first), Some(last)) = (all.first(), all.last()) {
            let mut ways = vec![all.len() as u32; (last.code - first.code) as usize + 1];
            for (k, m) in (0..).zip(&all) {
                ways[(m.code - first.code) as usize] = k;
                self.e(I::Block(BlockType::Empty));
            }
            self.e(I::LocalGet(at));
            self.e(I::I32Load(ma(self.field_off(st, CODE), 2)));
            self.e(I::I32Const(first.code as i32));
            self.e(I::I32Sub);
            self.e(I::BrTable(Cow::Owned(ways), all.len() as u32));
        }
        for (k, m) in (0..).zip(&all) {
            self.e(I::End);
            self.e(I::LocalGet(at));
            self.e(I::Call(self.fn_at[m.func].resume));
            self.e(I::Br(all.len() as u32 - k));
        }
        self.e(I::End);
        self.e(I::Unreachable);
        self.e(I::End);
        let throws = all.iter().any(|m| self.throws.func(m.func));
        self.passed_on(throws);
    }

    pub(crate) fn close(&mut self, how: LocalId, x: &'c Expr) {
        let Kind::Call(f, _) = x.kind else {
            unreachable!("a generator is closed by a call")
        };
        if !self.throws.func(f) {
            return self.expr(x);
        }
        self.may_throw(true);
        self.expr(x);
        self.e(I::End);
        let how = self.var(how);
        self.e(I::LocalGet(how));
        self.e(I::I32Const(THROWN));
        self.e(I::I32Eq);
        self.e(I::If(BlockType::Empty));
        self.take_error();
        self.e(I::End);
        self.passed_on(true);
    }
}
