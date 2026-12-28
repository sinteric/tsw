use std::collections::HashMap;
use std::rc::Rc;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::ir::{Expr, FuncId, HostId, LocalId, Shape, Stmt, StmtKind, Wait};
use crate::layout::{F_ALLOC, ma};
use crate::types::{Ro, Ty};

use super::Out;
use super::shape::Sig;
use super::steps::{RUNNING, flat};
use super::stmt::count;

pub(crate) struct AsyncOut {
    pub(crate) frame: usize,
    pub(crate) fp: u32,
    pub(crate) rs: u32,
    pub(crate) next: i64,
    pub(crate) slots: HashMap<LocalId, u32>,
}

fn result_fields(ret: &Ty, head: &mut Vec<(String, Ty)>) {
    match ret {
        Ty::Void | Ty::Never => head.push(("$ret".into(), Ty::I64)),
        Ty::Null(x, _) if !x.is_ptr() => {
            head.push(("$ret".into(), (**x).clone()));
            head.push(("$rett".into(), Ty::Bool));
        }
        t => head.push(("$ret".into(), t.clone())),
    }
}

pub(crate) fn waits(s: &Stmt) -> i64 {
    match &s.kind {
        StmtKind::Wait(..) => 1,
        StmtKind::If(_, a, b) => count(a) + count(b),
        StmtKind::Loop(l) => count(&l.body) + count(&l.step),
        StmtKind::Each(f) => count(&f.body),
        StmtKind::Switch(sw) => {
            let arms = sw.arms.iter().map(|a| count(&a.before) + count(&a.body));
            let arms: i64 = arms.sum();
            arms + sw.rest.as_ref().map_or(0, |b| count(b))
        }
        StmtKind::Block(ss) | StmtKind::Part(_, ss) => count(ss),
        StmtKind::Catch(c) => count(&c.body) + count(&c.handler),
        StmtKind::Finally(f) => count(&f.body) + count(&f.last),
        _ => 0,
    }
}

impl<'c> Out<'c> {
    pub(crate) fn frame_head(&self, ret: &Ty) -> Vec<(String, Ty)> {
        let mut head = match &self.together {
            Some(all) => flat(self.t.fields(all.call)),
            None => vec![("$state".into(), Ty::I64)],
        };
        result_fields(ret, &mut head);
        head
    }

    pub(crate) fn result_off(&self) -> u32 {
        match &self.together {
            Some(all) => 8 * flat(self.t.fields(all.call)).len() as u32,
            None => 8,
        }
    }

    fn kept_ty(&mut self, id: LocalId) -> Ty {
        let ty = self.local_ty(id);
        if self.is_cell(id) {
            self.cell_ty(ty)
        } else {
            ty.clone()
        }
    }

    fn slot_for(&mut self, id: LocalId) -> (u32, Ty) {
        let ty = self.kept_ty(id);
        let a = self.asy.as_mut().expect("only an async function has slots");
        if let Some(at) = a.slots.get(&id) {
            return (*at, ty);
        }
        let fields = &mut Rc::make_mut(&mut self.t.structs[a.frame]).fields;
        let at = fields.len() as u32;
        a.slots.insert(id, at);
        match &ty {
            Ty::Null(t, _) if !t.is_ptr() => {
                fields.push((format!("$v{id}"), (**t).clone()));
                fields.push((format!("$v{id}t"), Ty::Bool));
            }
            t => fields.push((format!("$v{id}"), t.clone())),
        }
        (at, ty)
    }

    pub(crate) fn frame_field(&mut self, name: String, ty: Ty) -> u32 {
        let frame = self.asy.as_ref().map(|a| a.frame);
        let frame = frame.expect("only an async function has a frame");
        let fields = &mut Rc::make_mut(&mut self.t.structs[frame]).fields;
        fields.push((name, ty));
        8 * (fields.len() as u32 - 1)
    }

    pub(crate) fn store_vt(&mut self, v: ValType, off: u32) {
        match v {
            ValType::I64 => self.e(I::I64Store(ma(off, 3))),
            ValType::F64 => self.e(I::F64Store(ma(off, 3))),
            ValType::F32 => self.e(I::F32Store(ma(off, 2))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    pub(crate) fn load_vt(&mut self, v: ValType, off: u32) {
        match v {
            ValType::I64 => self.e(I::I64Load(ma(off, 3))),
            ValType::F64 => self.e(I::F64Load(ma(off, 3))),
            ValType::F32 => self.e(I::F32Load(ma(off, 2))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    fn restore(&mut self, id: LocalId) {
        let fp = self.fp();
        let (at, ty) = self.slot_for(id);
        let idx = self.var(id);
        for (k, v) in (0..).zip(ty.vals()) {
            self.e(I::LocalGet(fp));
            self.load_vt(v, 8 * (at + k));
            self.e(I::LocalSet(idx + k));
        }
    }

    pub(crate) fn spill(&mut self, restore: bool) {
        let fp = self.fp();
        for id in self.shown.clone() {
            if restore {
                self.restore(id);
                continue;
            }
            self.settle(id);
            let (at, ty) = self.slot_for(id);
            let idx = self.var(id);
            for (k, v) in (0..).zip(ty.vals()) {
                self.e(I::LocalGet(fp));
                self.e(I::LocalGet(idx + k));
                self.store_vt(v, 8 * (at + k));
            }
        }
    }

    fn asy(&self) -> &AsyncOut {
        self.asy
            .as_ref()
            .expect("an async function is being written")
    }

    pub(crate) fn fp(&self) -> u32 {
        self.asy().fp
    }

    pub(crate) fn set_state(&mut self, k: i64) {
        let fp = self.fp();
        self.e(I::LocalGet(fp));
        self.e(I::I64Const(k));
        self.e(I::I64Store(ma(0, 3)));
    }

    pub(crate) fn rs_zero(&mut self) {
        let rs = self.asy().rs;
        self.e(I::LocalGet(rs));
        self.e(I::I64Eqz);
    }

    fn in_range(&mut self, lo: i64, n: i64) {
        if n == 0 {
            self.e(I::I32Const(0));
            return;
        }
        let rs = self.asy().rs;
        self.e(I::LocalGet(rs));
        self.e(I::I64Const(lo));
        self.e(I::I64GeS);
        self.e(I::LocalGet(rs));
        self.e(I::I64Const(lo + n - 1));
        self.e(I::I64LeS);
        self.e(I::I32And);
    }

    pub(crate) fn next_state(&self) -> i64 {
        self.asy().next
    }

    pub(crate) fn rewind_cond(&mut self, lo: i64, n: i64, normal: impl FnOnce(&mut Self)) {
        self.rs_zero();
        self.e(I::If(BlockType::Result(ValType::I32)));
        normal(self);
        self.e(I::Else);
        self.in_range(lo, n);
        self.e(I::End);
    }

    pub(crate) fn guard_open(&mut self) {
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        self.guarded = true;
    }

    pub(crate) fn guard_close(&mut self) {
        self.guarded = false;
        self.e(I::End);
    }

    fn given(&self, f: FuncId) -> Vec<LocalId> {
        let func = self.func(f);
        let mut out = vec![];
        if let Shape::Value { caps, .. } = &func.shape {
            out.extend(caps.iter().map(|c| c.inner));
        }
        out.extend(&func.params);
        out
    }

    pub(crate) fn async_body(&mut self, f: FuncId) -> (Sig, WFunction) {
        self.open_fn(f, 0, 1);
        let rs = self.tmp(ValType::I64);
        self.asy = Some(AsyncOut {
            frame: self.fn_at[f].frame,
            fp: 0,
            rs,
            next: 1,
            slots: HashMap::new(),
        });
        self.shown = self.given(f);
        self.e(I::LocalGet(0));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::LocalSet(rs));
        if let Shape::Steps(_) = self.func(f).shape {
            self.set_state(RUNNING);
        }
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        for id in self.shown.clone() {
            self.restore(id);
        }
        self.e(I::End);
        let func = self.func(f);
        let throws = self.throws.func(f);
        self.may_throw(throws);
        self.stmts(&func.body);
        if func.ret == Ty::Void {
            self.set_state(-1);
        } else {
            self.e(I::Unreachable);
        }
        if throws {
            self.e(I::Return);
            self.e(I::End);
            self.failed(f);
        }
        ((vec![ValType::I32], vec![]), self.end_fn())
    }

    pub(crate) fn async_start(&mut self, f: FuncId) -> (Sig, WFunction) {
        let at = self.fn_at[f];
        let ids = self.given(f);
        let func = self.func(f);
        let mut pv = vec![];
        for id in ids {
            let l = &func.locals[id];
            if l.cell {
                pv.push(ValType::I32);
            } else {
                pv.extend(l.ty.vals());
            }
        }
        self.begin_fn(&Ty::Void);
        self.n_params = pv.len() as u32;
        let fp = self.tmp(ValType::I32);
        let size = 8 * self.t.structs[at.frame].fields.len() as i32;
        let tid = self.tid_of(&Ty::Struct(at.frame, Ro::Mut));
        self.e(I::I32Const(size));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(fp));
        self.e(I::I32Const(0));
        self.e(I::I32Const(size));
        self.e(I::MemoryFill(0));
        let first = self.head_len(func);
        for (k, v) in (0..).zip(&pv) {
            self.e(I::LocalGet(fp));
            self.e(I::LocalGet(k));
            self.store_vt(*v, 8 * (first + k));
        }
        self.known_by(f, fp);
        self.started(f, fp);
        self.e(I::LocalGet(fp));
        ((pv, vec![ValType::I32]), self.end_fn())
    }

    pub(crate) fn async_result(&mut self, f: FuncId) -> (Sig, WFunction) {
        let ret = &self.func(f).ret;
        self.begin_fn(ret);
        self.n_params = 1;
        self.e(I::LocalGet(0));
        if matches!(ret, Ty::Void | Ty::Never) {
            self.e(I::Drop);
        } else {
            self.load(ret, self.result_off());
        }
        ((vec![ValType::I32], ret.vals()), self.end_fn())
    }

    pub(crate) fn wait(&mut self, id: Option<LocalId>, w: &'c Wait) {
        let k = self.next_state();
        self.rs_zero();
        self.in_range(k, 1);
        self.e(I::I32Or);
        self.e(I::If(BlockType::Empty));
        self.asy
            .as_mut()
            .expect("only an async function waits")
            .next += 1;
        match w {
            Wait::Call(f, args) => self.wait_call(*f, args, k),
            Wait::Host(h, args) => self.wait_host(*h, args, k),
            Wait::Value(f, args) => self.wait_value(f, args, k),
            Wait::Yield(x) => self.hand_over(x, k),
            Wait::Group(x) => self.wait_group(x, k),
            Wait::All(_) => unreachable!("calls that run together are begun first"),
        }
        if let Some(id) = id {
            self.start_local(id);
        }
        self.e(I::End);
        self.shown.extend(id);
    }

    pub(crate) fn first_time(&mut self) {
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
    }

    pub(crate) fn when_resumed(&mut self) {
        self.e(I::Else);
        self.spill(true);
        self.e(I::I64Const(0));
        let rs = self.asy().rs;
        self.e(I::LocalSet(rs));
    }

    pub(crate) fn args(&mut self, args: &'c [Expr]) {
        let guarded = std::mem::replace(&mut self.guarded, true);
        for a in args {
            self.expr(a);
        }
        self.guarded = guarded;
    }

    pub(crate) fn suspend_if(&mut self, k: i64) {
        self.e(I::If(BlockType::Empty));
        self.spill(false);
        self.set_state(k);
        self.e(I::Return);
        self.e(I::End);
    }

    pub(crate) fn wait_again_if(&mut self, k: i64) {
        self.e(I::If(BlockType::Empty));
        self.set_state(k);
        self.e(I::Return);
        self.e(I::End);
    }

    pub(crate) fn not_done(&mut self) {
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Const(-1));
        self.e(I::I64Ne);
    }

    pub(crate) fn suspend_unless_ready(&mut self, k: i64) {
        self.unless_ready();
        self.suspend_if(k);
    }

    pub(crate) fn suspend_for(&mut self, sub: u32, k: i64) {
        self.sub_waits(sub);
        self.suspend_if(k);
    }

    fn wait_host(&mut self, h: HostId, args: &'c [Expr], k: i64) {
        let at = self.host_at[h];
        let host = &self.hosts[h];
        self.first_time();
        self.args(args);
        self.lower_args(&host.params);
        self.asks();
        self.call_host(at.idx);
        self.suspend_unless_ready(k);
        self.when_resumed();
        self.e(I::End);
        let result = at.result.expect("an async host function gives a result");
        self.call_import(result, &[], &host.ret);
    }

    fn wait_call(&mut self, f: FuncId, args: &'c [Expr], k: i64) {
        let at = self.fn_at[f];
        let ret = &self.func(f).ret;
        let fp = self.fp();
        let sub_ty = Ty::Struct(at.frame, Ro::Mut).or_null();
        let sub_off = self.frame_field(format!("$sub{k}"), sub_ty);
        self.first_time();
        self.args(args);
        self.e(I::Call(at.idx));
        let sub = self.tmp(ValType::I32);
        self.e(I::LocalSet(sub));
        let throws = self.throws.func(f);
        self.passed_on(throws);
        self.e(I::LocalGet(fp));
        self.e(I::LocalGet(sub));
        self.e(I::I32Store(ma(sub_off, 2)));
        self.suspend_for(sub, k);
        self.when_resumed();
        self.go_on_in(sub_off, |s| {
            s.e(I::LocalGet(fp));
            s.e(I::I32Load(ma(sub_off, 2)));
            s.e(I::Call(at.resume));
        });
        self.passed_on(throws);
        self.sub_failed(sub_off, throws);
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.not_done();
        self.wait_again_if(k);
        self.e(I::End);
        self.sub_result(ret, sub_off);
    }

    pub(crate) fn sub_result(&mut self, ret: &Ty, sub_off: u32) {
        if *ret == Ty::Void {
            return;
        }
        if *ret == Ty::Never {
            self.e(I::Unreachable);
            return;
        }
        let fp = self.fp();
        self.e(I::LocalGet(fp));
        self.e(I::I32Load(ma(sub_off, 2)));
        self.load(ret, self.result_off());
    }
}
