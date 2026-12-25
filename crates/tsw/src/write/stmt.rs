use oxc_ast::ast::BinaryOperator;
use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{ArmTest, Expr, ForOf, LocalId, Loop, On, Place, Stmt, StmtKind, Switch};
use crate::layout::{F_ALLOC, F_CONCAT, ma};
use crate::types::Ty;

use super::asyncs::waits;
use super::{Label, Out};

impl<'c> Out<'c> {
    pub(crate) fn stmts(&mut self, ss: &'c [Stmt]) {
        let base = self.shown.len();
        let group = self.asy.is_some() && !self.guarded;
        let mut open = false;
        for s in ss {
            if group {
                let waits = waits(s) > 0;
                if !waits && !open {
                    self.guard_open();
                    open = true;
                } else if waits && open {
                    self.guard_close();
                    open = false;
                }
            }
            self.stmt(s);
        }
        if open {
            self.guard_close();
        }
        self.shown.truncate(base);
    }

    fn stmt(&mut self, s: &'c Stmt) {
        let prev = std::mem::replace(&mut self.cur_span, s.span);
        self.stmt_at(s);
        self.cur_span = prev;
    }

    fn stmt_at(&mut self, s: &'c Stmt) {
        match &s.kind {
            StmtKind::Let(id, x) => {
                self.expr(x);
                self.start_local(*id);
                self.shown.push(*id);
            }
            StmtKind::Wait(id, w) => self.wait(*id, w),
            StmtKind::Set(place, x) => self.set(place, x),
            StmtKind::Bump(place, op, x) => self.bump(place, *op, x),
            StmtKind::Expr(x) => {
                self.expr(x);
                for _ in x.ty.vals() {
                    self.e(I::Drop);
                }
            }
            StmtKind::If(test, then, or) => self.if_stmt(test, then, or),
            StmtKind::Loop(l) => self.loop_stmt(l, waits(s)),
            StmtKind::Each(f) => self.for_of(f, waits(s)),
            StmtKind::Switch(sw) => self.switch(sw, waits(s)),
            StmtKind::Break => self.jump(Label::Break),
            StmtKind::Continue => self.jump(Label::Continue),
            StmtKind::Return(x) => self.return_stmt(x.as_ref()),
            StmtKind::Block(ss) => self.stmts(ss),
        }
    }

    pub(crate) fn jump(&mut self, to: Label) {
        let depth = self.labels.iter().rev().position(|l| *l == to);
        let depth = depth.expect("a jump has a place to go");
        self.e(I::Br(depth as u32));
    }

    pub(crate) fn start_local(&mut self, id: LocalId) {
        let ty = self.local_ty(id);
        let at = self.var(id);
        if !self.is_cell(id) {
            self.set_vals(at, ty);
            return;
        }
        let vals = self.new_local(ty);
        self.set_vals(vals, ty);
        let cell = self.cell_ty(ty);
        let tid = self.tid_of(&cell);
        self.e(I::I32Const(8 * ty.slots() as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        self.e(I::LocalTee(at));
        self.get_vals(vals, ty);
        self.store(ty, 0);
    }

    pub(crate) fn get_local(&mut self, id: LocalId) {
        let ty = self.local_ty(id);
        let at = self.var(id);
        if self.is_cell(id) {
            self.e(I::LocalGet(at));
            self.load(ty, 0);
        } else {
            self.get_vals(at, ty);
        }
    }

    pub(crate) fn set_local(&mut self, id: LocalId) {
        let ty = self.local_ty(id);
        let at = self.var(id);
        if !self.is_cell(id) {
            self.set_vals(at, ty);
            return;
        }
        let vals = self.new_local(ty);
        self.set_vals(vals, ty);
        self.e(I::LocalGet(at));
        self.get_vals(vals, ty);
        self.store(ty, 0);
    }

    fn set(&mut self, place: &'c Place, x: &'c Expr) {
        match place {
            Place::Local(id) => {
                self.expr(x);
                self.set_local(*id);
            }
            Place::Field(on, i) => self.change_field(on, *i, None, x),
            Place::Index(on, at) => self.change_index(on, at, None, x),
        }
    }

    fn bump(&mut self, place: &'c Place, op: BinaryOperator, x: &'c Expr) {
        match place {
            Place::Local(id) => {
                self.get_local(*id);
                self.expr(x);
                self.arith(op, self.local_ty(*id));
                self.set_local(*id);
            }
            Place::Field(on, i) => self.change_field(on, *i, Some(op), x),
            Place::Index(on, at) => self.change_index(on, at, Some(op), x),
        }
    }

    pub(crate) fn arith(&mut self, op: BinaryOperator, t: &Ty) {
        match t {
            Ty::Num(n) => self.num_arith(op, *n),
            Ty::Str => self.e(I::Call(self.fb + F_CONCAT)),
            _ => unreachable!("only numbers and strings have operators"),
        }
    }

    fn change_field(&mut self, on: &'c Expr, i: usize, op: Option<BinaryOperator>, x: &'c Expr) {
        self.expr(on);
        let (off, ft) = self.field_at(&on.ty, i);
        let addr = self.tmp(ValType::I32);
        self.e(I::LocalTee(addr));
        if let Some(op) = op {
            self.e(I::LocalGet(addr));
            self.load(&ft, off);
            self.expr(x);
            self.arith(op, &ft);
        } else {
            self.expr(x);
        }
        self.store(&ft, off);
    }

    fn change_index(
        &mut self,
        on: &'c Expr,
        at: &'c Expr,
        op: Option<BinaryOperator>,
        x: &'c Expr,
    ) {
        let el = element(&on.ty).clone();
        self.expr(on);
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        self.expr(at);
        let ix = self.tmp(ValType::I64);
        self.e(I::LocalSet(ix));
        let val = self.new_local(&el);
        if let Some(op) = op {
            self.check_index(arr, ix);
            self.index_addr(arr, ix, &el);
            self.load(&el, 0);
            self.expr(x);
            self.arith(op, &el);
            self.set_vals(val, &el);
        } else {
            self.expr(x);
            self.set_vals(val, &el);
            self.check_index(arr, ix);
        }
        self.index_addr(arr, ix, &el);
        self.get_vals(val, &el);
        self.store(&el, 0);
    }

    fn check_index(&mut self, arr: u32, ix: u32) {
        self.e(I::LocalGet(ix));
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::I64ExtendI32U);
        self.e(I::I64GeU);
        self.e(I::If(BlockType::Empty));
        self.e(I::Unreachable);
        self.e(I::End);
    }

    pub(crate) fn index_addr(&mut self, arr: u32, ix: u32, el: &Ty) {
        self.e(I::LocalGet(arr));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalGet(ix));
        self.e(I::I32WrapI64);
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
    }

    fn return_stmt(&mut self, x: Option<&'c Expr>) {
        if self.in_lams > 0 {
            if let Some(x) = x {
                self.expr(x);
            }
            self.jump(Label::Ret);
            return;
        }
        let Some(fp) = self.asy.as_ref().map(|a| a.fp) else {
            if let Some(x) = x {
                self.expr(x);
            }
            self.e(I::Return);
            return;
        };
        if let Some(x) = x {
            self.e(I::LocalGet(fp));
            self.expr(x);
            self.store(&x.ty, 8);
        }
        self.set_state(-1);
        self.e(I::Return);
    }

    fn if_stmt(&mut self, test: &'c Expr, then: &'c [Stmt], or: &'c [Stmt]) {
        self.test_or_rewind(Some(test), count(then), count(then) + count(or));
        self.e(I::If(BlockType::Empty));
        self.labels.push(Label::Other);
        self.stmts(then);
        if !or.is_empty() {
            self.e(I::Else);
            self.stmts(or);
        }
        self.labels.pop();
        self.e(I::End);
    }

    fn test_or_rewind(&mut self, test: Option<&'c Expr>, inside: i64, all: i64) {
        let test = |s: &mut Self| match test {
            Some(x) => s.expr(x),
            None => s.e(I::I32Const(1)),
        };
        if self.asy.is_some() && all > 0 {
            let lo = self.next_state();
            self.rewind_cond(lo, inside, test);
        } else {
            test(self);
        }
    }

    fn do_while(&mut self, l: &'c Loop, n: i64) {
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        if n > 0 {
            self.test_or_rewind(None, n, n);
            self.e(I::I32Eqz);
            self.e(I::BrIf(0));
        }
        self.e(I::Loop(BlockType::Empty));
        self.spend();
        self.labels.push(Label::Other);
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Continue);
        self.stmts(&l.body);
        self.labels.pop();
        self.e(I::End);
        if let Some(test) = &l.test {
            self.expr(test);
            self.e(I::BrIf(0));
        }
        self.labels.pop();
        self.e(I::End);
        self.labels.pop();
        self.e(I::End);
    }

    fn loop_stmt(&mut self, l: &'c Loop, n: i64) {
        if l.after {
            return self.do_while(l, n);
        }
        let whole = !l.step.is_empty();
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        self.e(I::Loop(BlockType::Empty));
        self.spend();
        self.labels
            .push(if whole { Label::Other } else { Label::Continue });
        if l.test.is_some() || n > 0 {
            self.test_or_rewind(l.test.as_ref(), n, n);
            self.e(I::I32Eqz);
            self.e(I::BrIf(1));
        }
        if whole {
            self.e(I::Block(BlockType::Empty));
            self.labels.push(Label::Continue);
        }
        self.stmts(&l.body);
        if whole {
            self.labels.pop();
            self.e(I::End);
            self.stmts(&l.step);
        }
        self.end_loop();
    }

    fn end_loop(&mut self) {
        self.e(I::Br(0));
        self.labels.pop();
        self.e(I::End);
        self.labels.pop();
        self.e(I::End);
    }

    fn guarded_if(&mut self, on: bool, work: impl FnOnce(&mut Self)) {
        if on {
            self.guard_open();
        }
        work(self);
        if on {
            self.guard_close();
        }
    }

    fn for_of(&mut self, f: &'c ForOf, n: i64) {
        let base = self.shown.len();
        let (arr, i) = (self.var(f.held), self.var(f.at));
        let el = self.local_ty(f.item);
        self.guarded_if(n > 0, |s| {
            s.expr(&f.list);
            s.e(I::LocalSet(arr));
            s.e(I::I64Const(0));
            s.e(I::LocalSet(i));
        });
        self.shown.extend([f.held, f.at]);
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        self.e(I::Loop(BlockType::Empty));
        self.spend();
        self.labels.push(Label::Other);
        let more = |s: &mut Self| {
            s.e(I::LocalGet(i));
            s.e(I::LocalGet(arr));
            s.e(I::I32Load(ma(0, 2)));
            s.e(I::I64ExtendI32U);
            s.e(I::I64LtU);
        };
        if n > 0 {
            let lo = self.next_state();
            self.rewind_cond(lo, n, more);
        } else {
            more(self);
        }
        self.e(I::I32Eqz);
        self.e(I::BrIf(1));
        self.guarded_if(n > 0, |s| {
            s.index_addr(arr, i, el);
            s.load(el, 0);
            s.start_local(f.item);
        });
        self.shown.push(f.item);
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Continue);
        self.stmts(&f.body);
        self.labels.pop();
        self.e(I::End);
        self.e(I::LocalGet(i));
        self.e(I::I64Const(1));
        self.e(I::I64Add);
        self.e(I::LocalSet(i));
        self.end_loop();
        self.shown.truncate(base);
    }

    fn switch(&mut self, sw: &'c Switch, n: i64) {
        let tag = self.tmp(ValType::I32);
        let mut ids = vec![];
        match &sw.on {
            On::Tests => {}
            On::Lit(x) => {
                self.expr(x);
                self.e(I::LocalSet(tag));
                let set = x.ty.plain_lits().expect("a switch on literals");
                ids = self.set_ids(set);
            }
        }
        self.e(I::Block(BlockType::Empty));
        self.labels.push(Label::Break);
        let arms = sw.arms.iter().map(|a| (Some(&a.test), &a.body));
        for (test, body) in arms.chain(sw.rest.iter().map(|body| (None, body))) {
            let test = |s: &mut Self| match test {
                Some(ArmTest::Cases(tests)) => {
                    let own: Vec<i32> = tests.iter().map(|k| ids[*k]).collect();
                    s.is_one_of(tag, &own);
                }
                Some(ArmTest::When(x)) => s.expr(x),
                None => s.e(I::I32Const(1)),
            };
            if n > 0 {
                let lo = self.next_state();
                self.rewind_cond(lo, count(body), test);
            } else {
                test(self);
            }
            self.e(I::If(BlockType::Empty));
            self.labels.push(Label::Other);
            self.stmts(body);
            self.labels.pop();
            self.e(I::End);
        }
        self.labels.pop();
        self.e(I::End);
    }

    pub(crate) fn is_one_of(&mut self, tag: u32, ids: &[i32]) {
        for (n, id) in ids.iter().enumerate() {
            self.e(I::LocalGet(tag));
            self.e(I::I32Const(*id));
            self.e(I::I32Eq);
            if n > 0 {
                self.e(I::I32Or);
            }
        }
    }
}

pub(crate) fn count(ss: &[Stmt]) -> i64 {
    ss.iter().map(waits).sum()
}

pub(crate) fn element(t: &Ty) -> &Ty {
    match t {
        Ty::Array(el, ..) => el,
        _ => unreachable!("only an array has elements"),
    }
}
