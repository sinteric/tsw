use std::rc::Rc;

use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{Back, Each, EachOp, Target, Walked};
use crate::layout::ma;
use crate::types::Ty;

use super::Out;
use super::calm::back_may_change_lists;
use super::stmt::element;

#[derive(Clone, Copy)]
struct List {
    at: u32,
    n: u32,
    shrinks: bool,
}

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
                for (p, one) in lam.params.iter().zip(given) {
                    self.vars[*p] = self.taken_as(one, self.local_ty(*p));
                }
                self.lam_body(lam);
                for (p, at) in lam.params.iter().zip(before) {
                    self.vars[*p] = at;
                }
                lam.ret.clone()
            }
            Back::Named(Target::Func(f)) => {
                let func = self.func(*f);
                self.give(given, func.params.iter().map(|p| &func.locals[*p].ty));
                self.e(I::Call(self.fn_at[*f].idx));
                self.after_call(self.throws.func(*f), &func.ret);
                func.ret.clone()
            }
            Back::Named(Target::Host(h)) => {
                let host = &self.hosts[*h];
                self.give(given, host.params.iter());
                self.call_import(self.host_at[*h].idx, &host.params, &host.ret);
                host.ret.clone()
            }
            Back::Value(f) => {
                let Ty::Fn(k) = f.ty else {
                    unreachable!("only a function is called")
                };
                let sig = Rc::clone(&self.t.fns[k]);
                self.e(I::LocalGet(held));
                self.give(given, sig.params.iter());
                self.indirect(held, k);
                self.after_call(self.throws.value(k), &sig.ret);
                sig.ret.clone()
            }
        }
    }

    fn give<'t>(&mut self, given: &[(u32, &Ty)], params: impl Iterator<Item = &'t Ty>) {
        for ((at, t), want) in given.iter().zip(params) {
            self.get_vals(*at, t);
            self.coerce(t, want);
        }
    }

    fn taken_as(&mut self, (at, t): &(u32, &Ty), want: &Ty) -> u32 {
        if self.t.stored_alike(t, want) {
            return *at;
        }
        let own = self.new_local(want);
        self.get_vals(*at, t);
        self.coerce(t, want);
        self.set_vals(own, want);
        own
    }

    fn walk_open(&mut self, list: List, from: i32, el: &Ty) -> Walk {
        let i = self.tmp(ValType::I32);
        let x = self.new_local(el);
        let at = self.tmp(ValType::I64);
        for op in [
            I::I32Const(from),
            I::LocalSet(i),
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(i),
            I::LocalGet(list.n),
            I::I32GeU,
            I::BrIf(1),
        ] {
            self.e(op);
        }
        if list.shrinks {
            self.e(I::LocalGet(i));
            self.e(I::LocalGet(list.at));
            self.e(I::I32Load(ma(0, 2)));
            self.e(I::I32GeU);
            self.e(I::BrIf(1));
        }
        self.slot_addr(list.at, i, el);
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

    pub(crate) fn walk(&mut self, w: &'c Walked) {
        self.expr(&w.walk);
        self.set_local(w.held);
        let back = self.hold(&w.back);
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.expr(&w.step);
        self.e(I::I32Eqz);
        self.e(I::BrIf(1));
        self.spend();
        let mut given = vec![];
        for x in &w.given {
            self.expr(x);
            let at = self.new_local(&x.ty);
            self.set_vals(at, &x.ty);
            given.push((at, &x.ty));
        }
        let got = self.invoke(&w.back, back, &given);
        self.drop_vals(&got);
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
        let at = self.held_list(&each.list);
        let held = self.hold(&each.back);
        let first = each.start.as_ref().map(|x| {
            self.expr(x);
            let acc = self.new_local(ty);
            self.set_vals(acc, ty);
            acc
        });
        let list = List {
            at,
            n: self.count_of(at),
            shrinks: back_may_change_lists(each),
        };
        let from = i32::from(each.op == EachOp::Reduce && first.is_none());
        let acc = first.unwrap_or_else(|| self.start_each(each.op, &list, el, ty));
        let w = self.walk_open(list, from, el);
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
                self.keep_if(acc, w.x, el, element(ty));
            }
            op => {
                self.invoke(&each.back, held, &given);
                self.stop_at(op, acc, ty, &w, el);
            }
        }
        self.walk_close(&w);
        if list.shrinks && each.op == EachOp::Map {
            self.e(I::LocalGet(acc));
            self.e(I::LocalGet(w.i));
            self.e(I::I32Store(ma(0, 2)));
        }
        self.get_vals(acc, ty);
    }

    fn start_each(&mut self, op: EachOp, list: &List, el: &Ty, ty: &Ty) -> u32 {
        let n = list.n;
        let made = match op {
            EachOp::Map => Some(self.new_array(element(ty), n, n)),
            EachOp::Filter => {
                let zero = self.tmp(ValType::I32);
                self.e(I::I32Const(0));
                self.e(I::LocalSet(zero));
                Some(self.new_array(element(ty), zero, n))
            }
            _ => None,
        };
        if let Some(made) = made {
            return made;
        }
        match op {
            EachOp::Every => self.e(I::I32Const(1)),
            EachOp::FindIndex => self.e(I::I64Const(-1)),
            EachOp::Reduce => {
                self.e(I::LocalGet(n));
                self.stop_if_zero();
                let zero = self.tmp(ValType::I32);
                self.e(I::I32Const(0));
                self.e(I::LocalSet(zero));
                self.slot_addr(list.at, zero, el);
                self.load(el, 0);
                self.coerce(el, ty);
            }
            _ => {
                for v in ty.vals() {
                    self.zero(v);
                }
            }
        }
        let acc = self.new_local(ty);
        self.set_vals(acc, ty);
        acc
    }

    fn keep_if(&mut self, acc: u32, x: u32, el: &Ty, to: &Ty) {
        let len = self.tmp(ValType::I32);
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(acc));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(len));
        self.slot_addr(acc, len, to);
        self.get_vals(x, el);
        self.cast(el, to);
        self.store(to, 0);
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
                if self.t.assignable(el, ty) {
                    self.coerce(el, ty);
                } else {
                    self.cast(el, ty.there());
                    self.coerce(ty.there(), ty);
                }
            }
            _ => self.e(I::LocalGet(w.at)),
        }
        self.set_vals(acc, ty);
        self.e(I::Br(2));
        self.e(I::End);
    }
}
