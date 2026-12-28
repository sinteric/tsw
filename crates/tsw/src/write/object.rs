use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::ir::{Expr, Moved, Part as ObjPart, Piece};
use crate::layout::{F_ALLOC, F_RESERVE, F_SIZE, TID_RAW, ma};
use crate::types::{Ro, Ty};

use super::Out;
use super::calm::last_change;

const COPY: I<'static> = I::MemoryCopy {
    src_mem: 0,
    dst_mem: 0,
};

type Slot<'t> = (u32, u32, &'t Ty);

enum Part {
    One(u32),
    Spread(u32),
}

impl<'c> Out<'c> {
    pub(crate) fn object(&mut self, ty: &Ty, parts: &'c [ObjPart]) {
        let st = self.t.members(ty)[0];
        let size = self.struct_size(st) as i32;
        let p = self.new_struct(st);
        for part in parts {
            match part {
                ObjPart::Field(i, x) => {
                    self.e(I::LocalGet(p));
                    self.expr(x);
                    let (off, ty) = self.field_at(ty, *i);
                    self.store(&ty, off);
                }
                ObjPart::All(x) => {
                    self.e(I::LocalGet(p));
                    self.expr(x);
                    self.e(I::I32Const(size));
                    self.e(COPY);
                }
                ObjPart::Some(x, pairs) | ObjPart::Rest(x, pairs) => {
                    self.copy_some((p, ty), x, pairs)
                }
            }
        }
        self.e(I::LocalGet(p));
    }

    fn copy_some(&mut self, (p, ty): (u32, &Ty), x: &'c Expr, pairs: &[Moved]) {
        self.expr(x);
        let from = self.tmp(ValType::I32);
        self.e(I::LocalSet(from));
        let maybe = matches!(x.ty, Ty::Null(..));
        if maybe {
            self.e(I::LocalGet(from));
            self.e(I::If(BlockType::Empty));
        }
        for m in pairs {
            let (at, own) = self.field_at(x.ty.there(), m.from);
            let (to, want) = self.field_at(ty, m.to);
            let (own, want) = ((from, at, &own), (p, to, &want));
            match m.if_there {
                true => self.move_there(own, want),
                false => self.move_field(own, want),
            }
        }
        if !maybe {
            return;
        }
        self.e(I::Else);
        for m in pairs.iter().filter(|m| !m.set_before) {
            let (to, want) = self.field_at(ty, m.to);
            self.e(I::LocalGet(p));
            self.coerce(&Ty::NullLit, &want);
            self.store(&want, to);
        }
        self.e(I::End);
    }

    fn move_field(&mut self, (from, at, own): Slot<'_>, (p, to, want): Slot<'_>) {
        self.e(I::LocalGet(p));
        self.e(I::LocalGet(from));
        self.load(own, at);
        self.coerce(own, want);
        self.store(want, to);
    }

    fn move_there(&mut self, (from, at, own): Slot<'_>, (p, to, want): Slot<'_>) {
        let Ty::Null(there, _) = own else {
            unreachable!("only a field that may be missing is tested")
        };
        self.e(I::LocalGet(from));
        self.load(own, at);
        let v = self.new_local(there);
        if there.is_ptr() {
            self.e(I::LocalTee(v));
        } else {
            let tag = self.tmp(ValType::I32);
            self.e(I::LocalSet(tag));
            self.e(I::LocalSet(v));
            self.e(I::LocalGet(tag));
        }
        self.e(I::If(BlockType::Empty));
        self.e(I::LocalGet(p));
        self.e(I::LocalGet(v));
        self.coerce(there, want);
        self.store(want, to);
        self.e(I::End);
    }

    pub(crate) fn new_struct(&mut self, st: usize) -> u32 {
        let tid = self.tid_of(&Ty::Struct(st, Ro::Mut));
        self.e(I::I32Const(self.struct_size(st) as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let p = self.tmp(ValType::I32);
        self.e(I::LocalSet(p));
        p
    }

    pub(crate) fn new_array(&mut self, el: &Ty, len: u32, cap: u32) -> u32 {
        let tid = self.tid_of(&Ty::arr(el.plain()));
        let h = self.tmp(ValType::I32);
        for i in [
            I::I32Const(12),
            I::I32Const(tid),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(h),
            I::LocalGet(len),
            I::I32Store(ma(0, 2)),
            I::LocalGet(h),
            I::LocalGet(cap),
            I::I32Store(ma(4, 2)),
            I::LocalGet(h),
            I::LocalGet(cap),
            I::I64ExtendI32U,
            I::I64Const(i64::from(el.elem_shift())),
            I::I64Shl,
            I::Call(self.fb + F_SIZE),
            I::I32Const(TID_RAW),
            I::Call(self.fb + F_ALLOC),
            I::I32Store(ma(8, 2)),
        ] {
            self.e(i);
        }
        h
    }

    pub(crate) fn array(&mut self, el: &Ty, pieces: &'c [Piece]) {
        if pieces.iter().any(|p| matches!(p, Piece::Spread(_))) {
            self.spread_array(el, pieces);
            return;
        }
        let n = pieces.len() as i32;
        let shift = el.elem_shift();
        let tid = self.tid_of(&Ty::arr(el.plain()));
        let (h, data) = (self.tmp(ValType::I32), self.tmp(ValType::I32));
        for i in [
            I::I32Const(12),
            I::I32Const(tid),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(h),
            I::I32Const(n),
            I::I32Store(ma(0, 2)),
            I::LocalGet(h),
            I::I32Const(n),
            I::I32Store(ma(4, 2)),
            I::LocalGet(h),
            I::I32Const(n << shift),
            I::I32Const(TID_RAW),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(data),
            I::I32Store(ma(8, 2)),
        ] {
            self.e(i);
        }
        for (k, p) in (0..).zip(pieces) {
            let Piece::One(x) = p else { continue };
            self.e(I::LocalGet(data));
            self.expr(x);
            self.store(el, k << shift);
        }
        self.e(I::LocalGet(h));
    }

    fn part(&mut self, el: &Ty, p: &'c Piece, changed_later: bool) -> Part {
        match p {
            Piece::One(x) => {
                self.expr(x);
                let at = self.new_local(el);
                self.set_vals(at, el);
                Part::One(at)
            }
            Piece::Spread(x) => {
                self.expr(x);
                let at = self.tmp(ValType::I32);
                self.e(I::LocalSet(at));
                Part::Spread(if changed_later {
                    self.whole_copy(at, el)
                } else {
                    at
                })
            }
        }
    }

    fn spread_array(&mut self, el: &Ty, pieces: &'c [Piece]) {
        let last = last_change(pieces);
        let mut parts = vec![];
        for (k, p) in pieces.iter().enumerate() {
            parts.push(self.part(el, p, k < last));
        }
        let ones = parts.iter().filter(|p| matches!(p, Part::One(_))).count();
        let shift = el.elem_shift() as i32;
        let bytes = self.tmp(ValType::I32);
        let n = self.tmp(ValType::I32);
        self.e(I::I64Const(ones as i64));
        for p in &parts {
            if let Part::Spread(at) = p {
                self.e(I::LocalGet(*at));
                self.e(I::I64Load32U(ma(0, 2)));
                self.e(I::I64Add);
            }
        }
        for i in [
            I::I64Const(i64::from(shift)),
            I::I64Shl,
            I::Call(self.fb + F_SIZE),
            I::I32Const(shift),
            I::I32ShrU,
            I::LocalSet(n),
        ] {
            self.e(i);
        }
        let h = self.new_array(el, n, n);
        let at = self.tmp(ValType::I32);
        self.e(I::LocalGet(h));
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalSet(at));
        for p in parts {
            match p {
                Part::One(x) => {
                    self.e(I::LocalGet(at));
                    self.get_vals(x, el);
                    self.store(el, 0);
                    self.e(I::I32Const(1 << shift));
                }
                Part::Spread(x) => {
                    for i in [
                        I::LocalGet(x),
                        I::I32Load(ma(0, 2)),
                        I::I32Const(shift),
                        I::I32Shl,
                        I::LocalSet(bytes),
                        I::LocalGet(at),
                        I::LocalGet(x),
                        I::I32Load(ma(8, 2)),
                        I::LocalGet(bytes),
                        COPY,
                        I::LocalGet(bytes),
                    ] {
                        self.e(i);
                    }
                }
            }
            self.e(I::LocalGet(at));
            self.e(I::I32Add);
            self.e(I::LocalSet(at));
        }
        self.e(I::LocalGet(h));
    }

    pub(crate) fn push(&mut self, on: &'c Expr, x: &'c Expr) -> u32 {
        let el = super::stmt::element(&on.ty);
        self.expr(on);
        let arr = self.tmp(ValType::I32);
        self.e(I::LocalSet(arr));
        self.expr(x);
        let val = self.new_local(el);
        self.set_vals(val, el);
        for i in [
            I::LocalGet(arr),
            I::I32Const(1 << el.elem_shift()),
            I::LocalGet(arr),
            I::I64Load32U(ma(0, 2)),
            I::I64Const(1),
            I::I64Add,
            I::Call(self.fb + F_RESERVE),
            I::LocalGet(arr),
            I::I32Load(ma(8, 2)),
            I::LocalGet(arr),
            I::I32Load(ma(0, 2)),
            I::I32Const(el.elem_shift() as i32),
            I::I32Shl,
            I::I32Add,
        ] {
            self.e(i);
        }
        self.get_vals(val, el);
        self.store(el, 0);
        self.add_len(arr);
        arr
    }

    pub(crate) fn add_len(&mut self, arr: u32) {
        for i in [
            I::LocalGet(arr),
            I::LocalGet(arr),
            I::I32Load(ma(0, 2)),
            I::I32Const(1),
            I::I32Add,
            I::I32Store(ma(0, 2)),
        ] {
            self.e(i);
        }
    }
}
