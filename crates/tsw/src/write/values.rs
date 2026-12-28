use std::rc::Rc;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::check::kept_in_env;
use crate::ir::{Capture, Expr, FuncId, Shape, Src, Target};
use crate::layout::{CHANGES, ENV_MARK, ENV_TID, F_ALLOC, F_THAW, G_SITE, ma};
use crate::runtime::first_with_place;
use crate::sites::TrapKind;
use crate::types::{Ro, Ty};

use super::Out;
use super::fncalls::HOST_FN;
use super::plan::HostAt;
use super::shape::Sig;

#[derive(Clone, Copy)]
struct Slots {
    ty: usize,
    sub: u32,
    func: u32,
}

impl<'c> Out<'c> {
    pub(crate) fn caps(&self, f: FuncId) -> &'c [Capture] {
        match &self.func(f).shape {
            Shape::Value { caps, .. } => caps,
            _ => &[],
        }
    }

    fn changes(&self, f: FuncId) -> bool {
        matches!(self.func(f).shape, Shape::Value { changes: true, .. })
    }

    fn mark_of(&mut self, f: FuncId, copied: &[u32]) {
        if self.changes(f) {
            let (site, _) = self.site(self.cur_span, TrapKind::Changes);
            self.code.extend(site);
            self.e(I::I32Const(CHANGES));
            self.e(I::I32Or);
            return;
        }
        let mark = self.tmp(ValType::I32);
        self.e(I::I32Const(0));
        self.e(I::LocalSet(mark));
        for at in copied {
            self.if_own_fn(*at);
            self.e(I::LocalGet(*at));
            self.e(I::I32Load(ma(ENV_MARK, 2)));
            self.e(I::I32Const(0));
            self.e(I::I32LtS);
            self.e(I::If(BlockType::Empty));
            self.e(I::LocalGet(*at));
            self.e(I::I32Load(ma(ENV_MARK, 2)));
            self.e(I::LocalSet(mark));
            self.e(I::End);
            self.e(I::End);
        }
        self.e(I::LocalGet(mark));
    }

    fn if_own_fn(&mut self, f: u32) {
        self.e(I::LocalGet(f));
        self.e(I::I32Const(3));
        self.e(I::I32And);
        self.e(I::I32Eqz);
        self.e(I::If(BlockType::Empty));
    }

    pub(crate) fn pass_out(&mut self, f: u32) {
        if !self.any_changes {
            return;
        }
        let placed = !self.in_library && !self.cur_span.is_empty();
        let (site, _) = self.site(self.cur_span, TrapKind::Changes);
        self.if_own_fn(f);
        self.e(I::LocalGet(f));
        self.e(I::I32Load(ma(ENV_MARK, 2)));
        self.e(I::I32Const(0));
        self.e(I::I32LtS);
        self.e(I::If(BlockType::Empty));
        self.code.extend(site.clone());
        if !placed {
            let at = self.tmp(ValType::I32);
            self.e(I::LocalTee(at));
            self.e(I::LocalGet(f));
            self.e(I::I32Load(ma(ENV_MARK, 2)));
            self.code.extend(first_with_place(at));
        }
        self.code.extend([I::GlobalSet(G_SITE), I::Unreachable]);
        self.e(I::End);
        self.e(I::LocalGet(f));
        self.code.extend(site);
        self.e(I::I32Store(ma(ENV_MARK, 2)));
        self.e(I::End);
    }

    pub(crate) fn closure(&mut self, f: FuncId) {
        let mut copied = vec![];
        let mut fns = vec![];
        for c in self.caps(f) {
            match &c.src {
                Src::Me => {}
                Src::Cell(id) => copied.push((self.var(*id), ValType::I32)),
                Src::Value(x) => {
                    self.expr(x);
                    let at = self.new_local(&x.ty);
                    self.set_vals(at, &x.ty);
                    copied.extend((at..).zip(x.ty.vals()));
                    fns.extend(matches!(x.ty.there(), Ty::Fn(_) | Ty::Method(_)).then_some(at));
                }
            }
        }
        let slot = self.fn_at[f].slot.expect("a function value has a slot") as i32;
        let env = self.tmp(ValType::I32);
        self.e(I::I32Const(8 + 8 * copied.len() as i32));
        self.e(I::I32Const(ENV_TID + slot));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(env));
        self.e(I::I32Const(slot));
        self.e(I::I32Store(ma(0, 2)));
        if self.any_changes {
            self.e(I::LocalGet(env));
            self.mark_of(f, &fns);
            self.e(I::I32Store(ma(ENV_MARK, 2)));
        }
        for (k, (at, v)) in (1..).zip(copied) {
            self.e(I::LocalGet(env));
            self.e(I::LocalGet(at));
            self.store_vt(v, 8 * k);
        }
        self.e(I::LocalGet(env));
    }

    fn cap_vals(&self, f: FuncId, c: &Capture) -> Vec<ValType> {
        match c.src {
            Src::Cell(_) | Src::Me => vec![ValType::I32],
            Src::Value(_) => self.func(f).locals[c.inner].ty.vals(),
        }
    }

    fn value_params(&self, f: FuncId) -> Vec<ValType> {
        let mut out = vec![ValType::I32];
        out.extend(match self.func(f).shape {
            Shape::Value { ty, .. } | Shape::Named { ty, .. } => {
                self.t.fns[ty].params.iter().flat_map(Ty::vals).collect()
            }
            _ => vec![],
        });
        out
    }

    pub(crate) fn lift(&mut self, f: FuncId) -> (Sig, WFunction) {
        let func = self.func(f);
        let pv = self.value_params(f);
        if func.asy {
            return self.start_lift(f, pv);
        }
        match &func.shape {
            Shape::Named { target, .. } => {
                self.begin_fn(&func.ret);
                self.n_params = pv.len() as u32;
                let host = matches!(target, Target::Host(_));
                self.may_throw(host);
                for k in 1..self.n_params {
                    self.e(I::LocalGet(k));
                }
                match *target {
                    Target::Func(g) => self.e(I::Call(self.fn_at[g].idx)),
                    Target::Host(h) => {
                        let host = &self.hosts[h];
                        self.call_import(self.host_at[h].idx, &host.params, &host.ret);
                    }
                }
                if host {
                    self.e(I::Return);
                    self.end_throwing(&func.ret);
                }
            }
            _ => {
                self.open_fn(f, 1, 0);
                let throws = self.throws.func(f);
                self.may_throw(throws);
                self.bind_caps(f);
                self.whole_body(&func.body);
                if throws {
                    self.end_throwing(&func.ret);
                }
            }
        }
        ((pv, func.ret.vals()), self.end_fn())
    }

    fn bind_caps(&mut self, f: FuncId) {
        let mut off = 8;
        for c in self.caps(f) {
            let at = self.var(c.inner);
            if let Src::Me = c.src {
                self.e(I::LocalGet(0));
                self.e(I::LocalSet(at));
                continue;
            }
            for (k, v) in (at..).zip(self.cap_vals(f, c)) {
                self.e(I::LocalGet(0));
                self.load_vt(v, off);
                self.e(I::LocalSet(k));
                off += 8;
            }
        }
    }

    fn start_lift(&mut self, f: FuncId, pv: Vec<ValType>) -> (Sig, WFunction) {
        let caps = self.caps(f);
        self.begin_fn(&Ty::Void);
        self.n_params = pv.len() as u32;
        let locals = &self.func(f).locals;
        if caps.iter().any(|c| kept_in_env(&locals[c.inner].ty)) {
            self.e(I::LocalGet(0));
            self.e(I::Call(self.fb + F_THAW));
            self.e(I::LocalSet(0));
        }
        let mut off = 8;
        for c in caps {
            if let Src::Me = c.src {
                self.e(I::LocalGet(0));
                continue;
            }
            for v in self.cap_vals(f, c) {
                self.e(I::LocalGet(0));
                self.load_vt(v, off);
                off += 8;
            }
        }
        for k in 1..self.n_params {
            self.e(I::LocalGet(k));
        }
        let at = self.fn_at[self.async_of(f)];
        self.e(I::Call(at.idx));
        ((pv, vec![ValType::I32]), self.end_fn())
    }

    fn async_of(&self, f: FuncId) -> FuncId {
        match self.func(f).shape {
            Shape::Named {
                target: Target::Func(g),
                ..
            } => g,
            _ => f,
        }
    }

    pub(crate) fn lift_resume(&self, f: FuncId) -> (Sig, WFunction) {
        let at = self.fn_at[self.async_of(f)];
        let mut body = WFunction::new([]);
        body.instruction(&I::LocalGet(0));
        body.instruction(&I::Call(at.resume));
        body.instruction(&I::End);
        ((vec![ValType::I32], vec![]), body)
    }

    pub(crate) fn call_value(&mut self, f: &'c Expr, args: &'c [Expr]) {
        let Ty::Fn(k) = f.ty else {
            unreachable!("only a function is called")
        };
        self.expr(f);
        let env = self.tmp(ValType::I32);
        self.e(I::LocalTee(env));
        self.exprs(args);
        if self.in_library && !matches!(self.func, Some(f) if matches!(f.shape, Shape::Through)) {
            self.spend();
        }
        self.indirect(env, k);
        self.after_call(self.throws.value(k), &self.t.fns[k].ret.clone());
    }

    pub(crate) fn wait_value(&mut self, f: &'c Expr, args: &'c [Expr], k: i64) {
        let Ty::Fn(fk) = f.ty else {
            unreachable!("only a function is called")
        };
        let sig = Rc::clone(&self.t.fns[fk]);
        let frame = self.value_frame(&sig.ret);
        let sub = Ty::Struct(frame, Ro::Mut).or_null();
        let slots = Slots {
            ty: fk,
            sub: self.frame_field(format!("$sub{k}"), sub),
            func: self.frame_field(format!("$fn{k}"), Ty::Fn(fk)),
        };
        let crossing = self.crossing.one(&self.t, fk);
        let host = crossing.map(|one| self.call_hosts[&one]);
        self.first_time();
        let env = self.tmp(ValType::I32);
        let fp = self.fp();
        self.args(std::slice::from_ref(f));
        self.e(I::LocalSet(env));
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(env));
        self.e(I::I32Store(ma(slots.func, 2)));
        self.args(args);
        let vals: Vec<ValType> = sig.params.iter().flat_map(Ty::vals).collect();
        let held: Vec<u32> = vals.iter().map(|v| self.tmp(*v)).collect();
        for l in held.iter().rev() {
            self.e(I::LocalSet(*l));
        }
        let push = |s: &mut Self| {
            for l in std::iter::once(&env).chain(&held) {
                s.e(I::LocalGet(*l));
            }
        };
        if let Some(host) = host {
            self.e(I::LocalGet(env));
            self.if_host_fn(BlockType::Empty);
            push(self);
            let mut params = vec![Ty::Fn(fk)];
            params.extend(sig.params.iter().cloned());
            self.lower_args(&params);
            self.asks();
            self.call_host(host.idx);
            self.suspend_unless_ready(k);
            self.e(I::Else);
        }
        push(self);
        self.start_value(vals, slots, env, k);
        if host.is_some() {
            self.e(I::End);
        }
        self.when_resumed();
        self.resume_value(host.is_some(), slots, k);
        self.e(I::End);
        self.value_result(&sig.ret, host, slots);
    }

    fn if_host_fn(&mut self, bt: BlockType) {
        self.e(I::I32Const(HOST_FN));
        self.e(I::I32And);
        self.e(I::If(bt));
    }

    fn frame_i32(&mut self, off: u32) {
        let fp = self.fp();
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(off, 2)));
    }

    fn start_value(&mut self, vals: Vec<ValType>, slots: Slots, env: u32, k: i64) {
        let fp = self.fp();
        let params = [ValType::I32].into_iter().chain(vals).collect();
        let type_index = self.type_idx(params, vec![ValType::I32]);
        self.e(I::LocalGet(env));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::CallIndirect {
            type_index,
            table_index: 0,
        });
        let sub = self.tmp(ValType::I32);
        self.e(I::LocalSet(sub));
        self.passed_on(self.throws.value(slots.ty));
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(sub));
        self.e(I::I32Store(ma(slots.sub, 2)));
        self.suspend_for(sub, k);
    }

    fn resume_value(&mut self, host: bool, slots: Slots, k: i64) {
        if host {
            self.frame_i32(slots.func);
            self.e(I::I32Const(HOST_FN));
            self.e(I::I32And);
            self.e(I::I32Eqz);
            self.e(I::If(BlockType::Empty));
        }
        let type_index = self.type_idx(vec![ValType::I32], vec![]);
        self.go_on_in(slots.sub, |s| {
            s.frame_i32(slots.sub);
            s.frame_i32(slots.func);
            s.e(I::I32Load(ma(0, 2)));
            s.e(I::I32Const(1));
            s.e(I::I32Add);
            s.e(I::CallIndirect {
                type_index,
                table_index: 0,
            });
        });
        let throws = self.throws.value(slots.ty);
        self.passed_on(throws);
        self.sub_failed(slots.sub, throws);
        self.frame_i32(slots.sub);
        self.not_done();
        self.wait_again_if(k);
        if host {
            self.e(I::End);
        }
    }

    fn value_result(&mut self, ret: &Ty, host: Option<HostAt>, slots: Slots) {
        let Some(host) = host else {
            self.sub_result(ret, slots.sub);
            return;
        };
        let result = host.result.expect("an async host function gives a result");
        let vals = ret.vals();
        let bt = match vals[..] {
            [] => BlockType::Empty,
            [v] => BlockType::Result(v),
            _ => BlockType::FunctionType(self.type_idx(vec![], vals)),
        };
        self.frame_i32(slots.func);
        self.if_host_fn(bt);
        self.call_import(result, &[], ret);
        self.e(I::Else);
        self.sub_result(ret, slots.sub);
        self.e(I::End);
    }
}
