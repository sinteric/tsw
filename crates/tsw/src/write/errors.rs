use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::ir::{Catch, Expr, Finally, PartId};
use crate::layout::{
    F_ALLOC, F_CONCAT, F_LIFT_STR, F_NOTE, F_RAISE, F_THROW, G_DEPTH, G_ERROR, G_SITE, G_THROWN,
    G_THROWN_DEPTH, ma,
};
use crate::sites::TrapKind;
use crate::types::{Ro, Ty};
use crate::typetab::{ERROR_MESSAGE, ERROR_NAME, ERROR_SITE};

use super::Out;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Label {
    Finally,
    Throw,
    Ret,
    Break,
    Continue,
    Part(PartId),
}

#[derive(Clone, Copy)]
pub(crate) struct Placed {
    label: Label,
    depth: u32,
}

pub(crate) struct OpenFinally {
    how: u32,
    ret: Option<(u32, Ty)>,
    used: Vec<Label>,
}

impl OpenFinally {
    fn code_of(&mut self, to: Label) -> i32 {
        let at = self.used.iter().position(|l| *l == to);
        let at = at.unwrap_or_else(|| {
            self.used.push(to);
            self.used.len() - 1
        });
        JUMPED + at as i32
    }
}

const DONE: i32 = 0;
pub(crate) const THROWN: i32 = 1;
const JUMPED: i32 = 2;
pub(crate) const HEAD: i32 = 8;

impl<'c> Out<'c> {
    pub(crate) fn label(&mut self, label: Label) {
        let depth = self.depth;
        self.labels.push(Placed { label, depth });
    }

    pub(crate) fn close_labels(&mut self) {
        while self.labels.last().is_some_and(|l| l.depth > self.depth) {
            self.labels.pop();
        }
    }

    fn place(&self, to: Label) -> Option<Placed> {
        let ends = |l: &&Placed| l.label == to || l.label == Label::Finally;
        self.labels.iter().rev().find(ends).copied()
    }

    fn way_to(&mut self, to: Label) -> u32 {
        let at = self.place(to).expect("a jump has a place to go");
        if at.label == Label::Finally {
            let open = self.finals.last_mut().expect("the finally is open");
            let code = open.code_of(to);
            if to != Label::Throw {
                let how = open.how;
                self.e(I::I32Const(code));
                self.e(I::LocalSet(how));
            }
        }
        self.depth - at.depth
    }

    pub(crate) fn jump(&mut self, to: Label) {
        let way = self.way_to(to);
        self.e(I::Br(way));
    }

    pub(crate) fn return_stmt(&mut self, x: Option<&'c Expr>) {
        let frame = self.asy.as_ref().filter(|_| self.in_lams == 0);
        if let (Some(fp), Some(x)) = (frame.map(|a| a.fp), x) {
            self.e(I::LocalGet(fp));
            self.expr(x);
            self.store(&x.ty, self.result_off());
            self.leave(&Ty::Void);
            return;
        }
        if let Some(x) = x {
            self.expr(x);
        }
        self.leave(x.map_or(&Ty::Void, |x| &x.ty));
    }

    fn leave(&mut self, ty: &Ty) {
        if let Some(at) = self.place(Label::Ret) {
            if at.label == Label::Finally && !ty.vals().is_empty() {
                self.save_result(ty);
            }
            self.jump(Label::Ret);
            return;
        }
        if self.asy.is_some() {
            self.set_state(-1);
        }
        self.e(I::Return);
    }

    fn save_result(&mut self, ty: &Ty) {
        let open = self.finals.last().expect("the finally is open");
        let at = match &open.ret {
            Some((at, _)) => *at,
            None => {
                let at = self.new_local(ty);
                let open = self.finals.last_mut().expect("the finally is open");
                open.ret = Some((at, ty.clone()));
                at
            }
        };
        self.set_vals(at, ty);
    }

    pub(crate) fn may_throw(&mut self, throws: bool) {
        if throws {
            self.e(I::Block(BlockType::Empty));
            self.label(Label::Throw);
        }
    }

    pub(crate) fn end_throwing(&mut self, ret: &Ty) {
        self.e(I::End);
        for v in ret.vals() {
            self.zero(v);
        }
    }

    pub(crate) fn passed_on(&mut self, throws: bool) {
        if throws {
            self.e(I::GlobalGet(G_ERROR));
            let way = self.way_to(Label::Throw);
            self.e(I::BrIf(way));
        }
    }

    pub(crate) fn after_call(&mut self, throws: bool, ret: &Ty) {
        match (throws, ret) {
            (true, Ty::Never) => self.jump(Label::Throw),
            (false, Ty::Never) => self.e(I::Unreachable),
            _ => self.passed_on(throws),
        }
    }

    pub(crate) fn raised_out(&mut self, throws: bool) {
        if throws {
            self.e(I::GlobalGet(G_ERROR));
            self.e(I::If(BlockType::Empty));
            self.code.push(I::Call(self.fb + F_RAISE));
            self.code.push(I::Unreachable);
            self.e(I::End);
        }
    }

    pub(crate) fn handed_out(&mut self, throws: bool, ret: &Ty) {
        if throws {
            self.e(I::GlobalGet(G_ERROR));
            self.e(I::If(BlockType::Empty));
            self.code.push(I::Call(self.fb + F_NOTE));
            for v in self.lowered(ret) {
                self.zero(v);
            }
            self.e(I::Return);
            self.e(I::End);
        }
    }

    pub(crate) fn take_error(&mut self) {
        for g in [G_ERROR, G_THROWN] {
            self.e(I::I32Const(0));
            self.e(I::GlobalSet(g));
        }
    }

    pub(crate) fn throw(&mut self, x: &'c Expr) {
        self.expr(x);
        let (site, _) = self.site(self.cur_span, TrapKind::Thrown);
        self.code.extend(site);
        self.code.push(I::Call(self.fb + F_THROW));
        self.jump(Label::Throw);
    }

    pub(crate) fn catch(&mut self, c: &'c Catch, n: i64) {
        self.e(I::Block(BlockType::Empty));
        let after = self.depth;
        self.may_throw(true);
        self.stmts(&c.body);
        let way = self.depth - after;
        if n > 0 {
            self.rs_zero();
            self.e(I::BrIf(way));
        } else {
            self.e(I::Br(way));
        }
        self.e(I::End);
        let base = self.shown.len();
        self.guarded_if(n > 0, |s| {
            if let Some(id) = c.err {
                s.e(I::GlobalGet(G_ERROR));
                if *s.local_ty(id) == Ty::Unknown {
                    s.boxed(&Ty::Made);
                }
                s.start_local(id);
            }
            s.take_error();
        });
        self.shown.extend(c.err);
        self.stmts(&c.handler);
        self.shown.truncate(base);
        self.e(I::End);
    }

    pub(crate) fn finally(&mut self, f: &'c Finally, n: i64) {
        let (how, err) = (self.var(f.how), self.var(f.err));
        let base = self.shown.len();
        self.guarded_if(n > 0, |s| {
            s.e(I::I32Const(THROWN));
            s.e(I::LocalSet(how));
        });
        self.shown.push(f.how);
        self.e(I::Block(BlockType::Empty));
        self.label(Label::Finally);
        self.finals.push(OpenFinally {
            how,
            ret: None,
            used: vec![],
        });
        self.stmts(&f.body);
        self.guarded_if(n > 0, |s| {
            s.e(I::I32Const(DONE));
            s.e(I::LocalSet(how));
        });
        self.e(I::End);
        let open = self.finals.pop().expect("the finally opened above");
        self.guarded_if(n > 0, |s| {
            s.e(I::GlobalGet(G_ERROR));
            s.e(I::LocalSet(err));
            s.take_error();
        });
        self.shown.push(f.err);
        self.stmts(&f.last);
        self.guarded_if(n > 0, |s| s.go_on(&open, err));
        self.shown.truncate(base);
    }

    fn go_on(&mut self, open: &OpenFinally, err: u32) {
        for (code, to) in (JUMPED..).zip(&open.used) {
            let code = if *to == Label::Throw { THROWN } else { code };
            self.e(I::LocalGet(open.how));
            self.e(I::I32Const(code));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            match to {
                Label::Ret => {
                    if let Some((at, ty)) = &open.ret {
                        self.get_vals(*at, ty);
                        self.leave(ty);
                    } else {
                        self.leave(&Ty::Void);
                    }
                }
                Label::Throw => {
                    self.e(I::LocalGet(err));
                    self.code.push(I::I32Const(0));
                    self.code.push(I::Call(self.fb + F_THROW));
                    self.jump(Label::Throw);
                }
                to => self.jump(*to),
            }
            self.e(I::End);
        }
    }

    pub(crate) fn is_a(&mut self, on: &'c Expr, class: usize) {
        self.expr(on);
        let maybe = matches!(on.ty, Ty::Null(..));
        if class == self.t.error {
            if maybe {
                self.e(I::I32Const(0));
                self.e(I::I32Ne);
            } else {
                self.e(I::Drop);
                self.e(I::I32Const(1));
            }
            return;
        }
        let at = self.tmp(ValType::I32);
        self.e(I::LocalSet(at));
        if maybe {
            self.e(I::LocalGet(at));
            self.e(I::If(BlockType::Result(ValType::I32)));
        }
        self.made_as(at, class);
        if maybe {
            self.e(I::Else);
            self.e(I::I32Const(0));
            self.e(I::End);
        }
    }

    fn made_as(&mut self, at: u32, class: usize) {
        let all = self.t.made_from(class);
        let tid = self.tmp(ValType::I32);
        self.e(I::LocalGet(at));
        self.e(I::I32Const(HEAD));
        self.e(I::I32Sub);
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(tid));
        for (k, st) in all.into_iter().enumerate() {
            let own = self.tid_of(&Ty::Struct(st, Ro::Mut));
            self.e(I::LocalGet(tid));
            self.e(I::I32Const(own));
            self.e(I::I32Eq);
            if k > 0 {
                self.e(I::I32Or);
            }
        }
    }

    pub(crate) fn still_a(&mut self, st: usize) {
        let Some(class) = self.t.structs[st].cls.filter(|c| *c != self.t.error) else {
            return;
        };
        let at = self.tmp(ValType::I32);
        self.e(I::LocalSet(at));
        self.made_as(at, class);
        self.stop_if_zero();
        self.e(I::LocalGet(at));
    }

    pub(crate) fn error_text(&mut self, on: &'c Expr) {
        self.expr(on);
        let at = self.tmp(ValType::I32);
        self.e(I::LocalSet(at));
        let [name, message] = [ERROR_NAME, ERROR_MESSAGE].map(|i| {
            let off = self.error_off(i);
            let text = self.tmp(ValType::I32);
            self.e(I::LocalGet(at));
            self.e(I::I32Load(ma(off, 2)));
            self.e(I::LocalSet(text));
            text
        });
        let between = self.intern(": ");
        let one = BlockType::Result(ValType::I32);
        for i in [
            I::LocalGet(message),
            I::I32Load(ma(0, 2)),
            I::I32Eqz,
            I::If(one),
            I::LocalGet(name),
            I::Else,
            I::LocalGet(name),
            I::I32Load(ma(0, 2)),
            I::I32Eqz,
            I::If(one),
            I::LocalGet(message),
            I::Else,
            I::LocalGet(name),
            I::I32Const(between),
            I::Call(self.fb + F_CONCAT),
            I::LocalGet(message),
            I::Call(self.fb + F_CONCAT),
            I::End,
            I::End,
        ] {
            self.e(i);
        }
    }

    fn error_off(&self, i: usize) -> u32 {
        self.field_off(self.t.classes[self.t.error].st, i)
    }

    pub(crate) fn throw_fn(&self) -> WFunction {
        let mut f = WFunction::new([]);
        if self.throws.used {
            let site = ma(self.error_off(ERROR_SITE), 2);
            for i in [
                I::LocalGet(0),
                I::I32Load(site),
                I::I32Eqz,
                I::If(BlockType::Empty),
                I::LocalGet(0),
                I::LocalGet(1),
                I::I32Store(site),
                I::End,
                I::LocalGet(0),
                I::GlobalSet(G_ERROR),
            ] {
                f.instruction(&i);
            }
            if self.call_stack {
                f.instruction(&I::GlobalGet(G_DEPTH));
                f.instruction(&I::GlobalSet(G_THROWN_DEPTH));
            }
        }
        f.instruction(&I::End);
        f
    }

    pub(crate) fn note_fn(&self, area: Option<i32>) -> WFunction {
        let mut f = WFunction::new([(2, ValType::I32)]);
        if let Some(area) = area {
            let (err, text) = (0, 1);
            f.instruction(&I::GlobalGet(G_ERROR));
            f.instruction(&I::LocalSet(err));
            for (k, i) in (0..).zip([ERROR_NAME, ERROR_MESSAGE]) {
                for i in [
                    I::LocalGet(err),
                    I::I32Load(ma(self.error_off(i), 2)),
                    I::LocalSet(text),
                    I::I32Const(area),
                    I::LocalGet(text),
                    I::I32Const(crate::layout::STR_HEAD),
                    I::I32Add,
                    I::I32Store(ma(8 * k, 2)),
                    I::I32Const(area),
                    I::LocalGet(text),
                    I::I32Load(ma(0, 2)),
                    I::I32Store(ma(8 * k + 4, 2)),
                ] {
                    f.instruction(&i);
                }
            }
            for i in [
                I::I32Const(area),
                I::LocalGet(err),
                I::I32Store(ma(16, 2)),
                I::I32Const(area),
                I::LocalGet(err),
                I::I32Load(ma(self.error_off(ERROR_SITE), 2)),
                I::I32Store(ma(20, 2)),
                I::I32Const(area),
                I::GlobalSet(G_THROWN),
            ] {
                f.instruction(&i);
            }
            if self.call_stack {
                f.instruction(&I::I32Const(area));
                f.instruction(&I::GlobalGet(G_THROWN_DEPTH));
                f.instruction(&I::I32Store(ma(24, 2)));
            }
        }
        f.instruction(&I::End);
        f
    }

    pub(crate) fn raise_fn(&self) -> WFunction {
        let mut f = WFunction::new([]);
        if self.throws.used {
            for i in [
                I::Call(self.fb + F_NOTE),
                I::GlobalGet(G_ERROR),
                I::I32Load(ma(self.error_off(ERROR_SITE), 2)),
                I::GlobalSet(G_SITE),
                I::I32Const(0),
                I::GlobalSet(G_ERROR),
            ] {
                f.instruction(&i);
            }
            if self.call_stack {
                f.instruction(&I::GlobalGet(G_THROWN_DEPTH));
                f.instruction(&I::GlobalSet(G_DEPTH));
            }
        }
        f.instruction(&I::Unreachable);
        f.instruction(&I::End);
        f
    }

    pub(crate) fn new_error_fn(&self) -> WFunction {
        let mut f = WFunction::new([(1, ValType::I32)]);
        if !self.throws.used {
            f.instruction(&I::Unreachable);
            f.instruction(&I::End);
            return f;
        }
        let size = self.struct_size(self.t.classes[self.t.error].st) as i32;
        let made = 4;
        for i in [
            I::I32Const(size),
            I::I32Const(self.error_tid),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(made),
            I::I32Const(0),
            I::I32Const(size),
            I::MemoryFill(0),
        ] {
            f.instruction(&i);
        }
        for (k, field) in (0..).zip([ERROR_NAME, ERROR_MESSAGE]) {
            for i in [
                I::LocalGet(made),
                I::LocalGet(2 * k),
                I::LocalGet(2 * k + 1),
                I::Call(self.fb + F_LIFT_STR),
                I::I32Store(ma(self.error_off(field), 2)),
            ] {
                f.instruction(&i);
            }
        }
        f.instruction(&I::LocalGet(made));
        f.instruction(&I::End);
        f
    }

    pub(crate) fn give_fn(&self) -> WFunction {
        let mut f = WFunction::new([]);
        for i in [
            I::I32Const(0),
            I::GlobalSet(G_THROWN),
            I::I32Const(0),
            I::GlobalSet(G_ERROR),
            I::LocalGet(0),
            I::If(BlockType::Empty),
            I::LocalGet(0),
            I::GlobalGet(G_SITE),
            I::Call(self.fb + F_THROW),
            I::End,
            I::End,
        ] {
            f.instruction(&i);
        }
        f
    }
}
