use std::rc::Rc;

use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{Back, Each, EachOp, Target};
use crate::layout::ma;
use crate::types::Ty;

use super::Out;
use super::stmt::element;

struct Walk {
    i: u32,
    x: u32,
    at: u32,
}

impl<'c> Out<'c> {
    pub(crate) fn hold(&mut self, back: &'c Back) -> u32 {
        let Back::Value(f) = back else { return 0 };
        self.expr(f);
        let held = self.tmp(ValType::I32);
        self.e(I::LocalSet(held));
        held
    }

    pub(crate) fn invoke(&mut self, back: &'c Back, held: u32, given: &[(u32, &Ty)]) -> Ty {
        match back {
            Back::Inline(lam) => {
                let before: Vec<u32> = lam.params.iter().map(|p| self.vars[*p]).collect();
                for (p, (at, _)) in lam.params.iter().zip(given) {
                    self.vars[*p] = *at;
                }
                self.lam_body(lam);
                for (p, at) in lam.params.iter().zip(before) {
                    self.vars[*p] = at;
                }
                lam.ret.clone()
            }
            Back::Named(Target::Func(f)) => {
                let func = self.func(*f);
                self.give(&given[..func.params.len()]);
                self.e(I::Call(self.fn_at[*f].idx));
                self.after_call(self.throws.func(*f), &func.ret);
                func.ret.clone()
            }
            Back::Named(Target::Host(h)) => {
                let host = &self.hosts[*h];
                self.give(&given[..host.params.len()]);
                self.call_import(self.host_at[*h].idx, &host.params, &host.ret);
                host.ret.clone()
            }
            Back::Value(f) => {
                let Ty::Fn(k) = f.ty else {
                    unreachable!("only a function is called")
                };
                let sig = Rc::clone(&self.t.fns[k]);
                self.e(I::LocalGet(held));
                self.give(&given[..sig.params.len()]);
                self.indirect(held, k);
                self.after_call(self.throws.value(k), &sig.ret);
                sig.ret.clone()
            }
        }
    }

    fn give(&mut self, given: &[(u32, &Ty)]) {
        for (at, t) in given {
            self.get_vals(*at, t);
        }
    }

    fn walk_open(&mut self, (arr, n): (u32, u32), el: &Ty) -> Walk {
        let i = self.tmp(ValType::I32);
        let x = self.new_local(el);
        let at = self.tmp(ValType::I64);
        for op in [
            I::I32Const(0),
            I::LocalSet(i),
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(i),
            I::LocalGet(n),
            I::I32GeU,
            I::BrIf(1),
        ] {
            self.e(op);
        }
        self.slot_addr(arr, i, el);
        self.load(el, 0);
        self.set_vals(x, el);
        self.e(I::LocalGet(i));
        self.e(I::I64ExtendI32U);
        self.e(I::LocalSet(at));
        Walk { i, x, at }
    }

    fn walk_close(&mut self, w: &Walk) {
        self.step_by(w.i, 1);
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
    }

    pub(crate) fn each(&mut self, each: &'c Each, ty: &Ty) {
        let el = element(&each.list.ty);
        if matches!(each.op, EachOp::Sort | EachOp::ToSorted) {
            self.sort(each, el);
            return;
        }
        let list = self.held_array(&each.list);
        let held = self.hold(&each.back);
        let acc = self.start_each(each, list, el, ty);
        let w = self.walk_open(list, el);
        self.spend();
        let i64 = Ty::I64;
        let given = [(w.x, el), (w.at, &i64)];
        match each.op {
            EachOp::Reduce => {
                let given = [(acc, ty), (w.x, el), (w.at, &i64)];
                let got = self.invoke(&each.back, held, &given);
                self.coerce(&got, ty);
                self.set_vals(acc, ty);
            }
            EachOp::ForEach => {
                let got = self.invoke(&each.back, held, &given);
                self.drop_vals(&got);
            }
            EachOp::Map => {
                let to = element(ty);
                self.slot_addr(acc, w.i, to);
                let got = self.invoke(&each.back, held, &given);
                self.coerce(&got, to);
                self.store(to, 0);
            }
            EachOp::Filter => {
                self.invoke(&each.back, held, &given);
                self.keep_if(acc, w.x, el);
            }
            op => {
                self.invoke(&each.back, held, &given);
                self.stop_at(op, acc, ty, &w, el);
            }
        }
        self.walk_close(&w);
        self.get_vals(acc, ty);
    }

    fn start_each(&mut self, each: &'c Each, (_, n): (u32, u32), el: &Ty, ty: &Ty) -> u32 {
        let made = match each.op {
            EachOp::Map => Some(self.new_array(element(ty), n, n)),
            EachOp::Filter => {
                let zero = self.tmp(ValType::I32);
                self.e(I::I32Const(0));
                self.e(I::LocalSet(zero));
                Some(self.new_array(el, zero, n))
            }
            _ => None,
        };
        if let Some(made) = made {
            return made;
        }
        if let Some(start) = &each.start {
            self.expr(start);
        } else {
            match each.op {
                EachOp::Every => self.e(I::I32Const(1)),
                EachOp::FindIndex => self.e(I::I64Const(-1)),
                _ => {
                    for v in ty.vals() {
                        self.zero(v);
                    }
                }
            }
        }
        let acc = self.new_local(ty);
        self.set_vals(acc, ty);
        acc
    }

    fn keep_if(&mut self, acc: u32, x: u32, el: &Ty) {
        let len = self.tmp(ValType::I32);
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(acc));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(len));
        self.slot_addr(acc, len, el);
        self.get_vals(x, el);
        self.store(el, 0);
        self.add_len(acc);
        self.e(I::End);
    }

    fn stop_at(&mut self, op: EachOp, acc: u32, ty: &Ty, w: &Walk, el: &Ty) {
        if op == EachOp::Every {
            self.e(I::I32Eqz);
        }
        self.e(I::If(BlockType::Empty));
        match op {
            EachOp::Some => self.e(I::I32Const(1)),
            EachOp::Every => self.e(I::I32Const(0)),
            EachOp::Find => {
                self.get_vals(w.x, el);
                self.coerce(el, ty);
            }
            _ => self.e(I::LocalGet(w.at)),
        }
        self.set_vals(acc, ty);
        self.e(I::Br(2));
        self.e(I::End);
    }
}
