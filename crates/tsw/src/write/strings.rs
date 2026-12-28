use wasm_encoder::{BlockType, Instruction as I, ValType};

use crate::decops::MAX_SCALE;
use crate::ir::{Bit, ByteOp, DecOp, Expr, Lib, StrOp};
use crate::layout::{
    F_ALLOC, F_CPAT, F_DADD, F_DCMP, F_DDIV, F_DFIX, F_DFROM, F_DMUL, F_DPARSE, F_DROUND, F_DSIGN,
    F_DTOS, F_FTOS, F_ITOS, F_PINT, F_SAT, F_SBYTE, F_SCASE, F_SCHAR, F_SCODE, F_SETU, F_SFIND,
    F_SJOIN, F_SPAD, F_SREPEAT, F_SSLICE, F_SSPLIT, F_SSUB, F_STRIM, F_SUNITS, F_TOFIXED, F_ULIM,
    F_UTF8, STR_HEAD, TID_RAW, ma,
};
use crate::strops::B;
use crate::types::{Num, Ty};

use super::Out;

enum Piece {
    Text(i32, u32),
    Value(u32),
}

impl<'c> Out<'c> {
    fn help(&mut self, f: u32) {
        self.e(I::Call(self.fb + f));
    }

    fn num_text(&mut self, n: Num) {
        if n.is_float() {
            self.uses_ftos = true;
            if n == Num::F32 {
                self.e(I::F64PromoteF32);
            }
            self.e(I::I32Const(i32::from(n == Num::F32)));
            self.help(F_FTOS);
            return;
        }
        if !n.wide() {
            self.e(if n.signed() {
                I::I64ExtendI32S
            } else {
                I::I64ExtendI32U
            });
        }
        self.e(I::I32Const(i32::from(n.signed())));
        self.help(F_ITOS);
    }

    pub(crate) fn text_of(&mut self, t: &Ty) {
        match t {
            Ty::Lits(set) => self.widen(*set),
            Ty::Mix(..) => self.text_of_mix(t),
            Ty::Num(n) | Ty::Nums(n, _) => self.num_text(*n),
            Ty::Places => self.num_text(Num::U8),
            Ty::Dec => {
                self.uses_dec = true;
                self.help(F_DTOS);
            }
            Ty::Bool | Ty::Is(_) => {
                let (yes, no) = (self.intern("true"), self.intern("false"));
                let v = self.tmp(ValType::I32);
                self.e(I::LocalSet(v));
                self.e(I::I32Const(yes));
                self.e(I::I32Const(no));
                self.e(I::LocalGet(v));
                self.e(I::Select);
            }
            _ => {}
        }
    }

    fn pieces(&mut self, bits: &'c [Bit]) -> Vec<Piece> {
        let mut out = vec![];
        for bit in bits {
            out.push(match bit {
                Bit::Text(s) => Piece::Text(self.intern(s), s.len() as u32),
                Bit::Value(x) => {
                    self.expr(x);
                    self.text_of(&x.ty);
                    let v = self.tmp(ValType::I32);
                    self.e(I::LocalSet(v));
                    Piece::Value(v)
                }
            });
        }
        out
    }

    pub(crate) fn template(&mut self, bits: &'c [Bit]) {
        let pieces = self.pieces(bits);
        let fixed = bits.iter().map(|b| match b {
            Bit::Text(s) => s.encode_utf16().count() as i64,
            Bit::Value(_) => 0,
        });
        self.e(I::I64Const(fixed.sum()));
        for p in &pieces {
            if let Piece::Value(v) = p {
                self.e(I::LocalGet(*v));
                self.e(I::I64Load32U(ma(4, 2)));
                self.e(I::I64Add);
            }
        }
        self.help(F_ULIM);
        let units = self.tmp(ValType::I32);
        self.e(I::LocalSet(units));
        let fixed = pieces.iter().map(|p| match p {
            Piece::Text(_, n) => *n as i32,
            Piece::Value(_) => 0,
        });
        self.e(I::I32Const(fixed.sum()));
        for p in &pieces {
            if let Piece::Value(v) = p {
                self.e(I::LocalGet(*v));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Add);
            }
        }
        let [len, out, pos] = [(); 3].map(|()| self.tmp(ValType::I32));
        for i in [
            I::LocalTee(len),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::I32Const(TID_RAW),
            I::Call(self.fb + F_ALLOC),
            I::LocalTee(out),
            I::LocalGet(len),
            I::I32Store(ma(0, 2)),
            I::LocalGet(out),
            I::LocalGet(units),
            I::I32Store(ma(4, 2)),
            I::LocalGet(out),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalSet(pos),
        ] {
            self.e(i);
        }
        for p in &pieces {
            self.put_piece(p, pos, len);
        }
        self.e(I::LocalGet(out));
    }

    fn put_piece(&mut self, p: &Piece, pos: u32, len: u32) {
        self.e(I::LocalGet(pos));
        match p {
            Piece::Text(addr, n) => {
                self.e(I::I32Const(addr + STR_HEAD));
                self.e(I::I32Const(*n as i32));
            }
            Piece::Value(v) => {
                self.e(I::LocalGet(*v));
                self.e(I::I32Const(STR_HEAD));
                self.e(I::I32Add);
                self.e(I::LocalGet(*v));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::LocalTee(len));
            }
        }
        self.e(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        self.e(I::LocalGet(pos));
        self.e(match p {
            Piece::Text(_, n) => I::I32Const(*n as i32),
            Piece::Value(_) => I::LocalGet(len),
        });
        self.e(I::I32Add);
        self.e(I::LocalSet(pos));
    }

    pub(crate) fn number_text(&mut self, lib: Lib) {
        match lib {
            Lib::ParseInt => {
                self.uses_numparse = true;
                self.help(F_PINT);
            }
            Lib::Fixed => {
                self.uses_ftos = true;
                self.uses_numparse = true;
                self.help(F_TOFIXED);
            }
            _ => {
                let (n, ok) = (self.tmp(ValType::I64), self.tmp(ValType::I32));
                for i in [
                    I::LocalTee(n),
                    I::I64Const(i64::from(MAX_SCALE)),
                    I::I64LeU,
                    I::LocalSet(ok),
                    I::LocalGet(n),
                    I::I32WrapI64,
                    I::I32Const(0),
                    I::LocalGet(ok),
                    I::Select,
                    I::LocalGet(ok),
                ] {
                    self.e(i);
                }
            }
        }
    }

    pub(crate) fn decimal_op(&mut self, op: DecOp, args: &'c [Expr]) {
        self.uses_dec = true;
        self.exprs(args);
        match op {
            DecOp::Add | DecOp::Sub => {
                self.e(I::I32Const(i32::from(op == DecOp::Sub)));
                self.help(F_DADD);
            }
            DecOp::Mul => self.help(F_DMUL),
            DecOp::Div => self.help(F_DDIV),
            DecOp::Round => self.help(F_DROUND),
            DecOp::Neg | DecOp::Abs => {
                self.e(I::I32Const(i32::from(op == DecOp::Abs)));
                self.help(F_DSIGN);
            }
            DecOp::Text => self.help(F_DTOS),
            DecOp::Fixed => {
                self.e(I::I64ExtendI32U);
                self.help(F_DFIX);
            }
            DecOp::Parse => self.help(F_DPARSE),
            DecOp::From => self.help(F_DFROM),
            DecOp::Cmp => {
                self.help(F_DCMP);
                self.e(I::I64ExtendI32S);
            }
            DecOp::Eq | DecOp::Lt | DecOp::Le | DecOp::Gt | DecOp::Ge => {
                self.help(F_DCMP);
                self.e(I::I32Const(0));
                self.e(match op {
                    DecOp::Eq => I::I32Eq,
                    DecOp::Lt => I::I32LtS,
                    DecOp::Le => I::I32LeS,
                    DecOp::Gt => I::I32GtS,
                    _ => I::I32GeS,
                });
            }
        }
    }

    pub(crate) fn string_op(&mut self, op: StrOp, args: &'c [Expr]) {
        match op {
            StrOp::Includes | StrOp::IndexOf | StrOp::StartsWith | StrOp::EndsWith => {
                self.string_search(op, args);
                return;
            }
            _ => self.exprs(args),
        }
        match op {
            StrOp::Slice => {
                if args.len() < 2 {
                    self.e(I::I64Const(0));
                }
                if args.len() < 3 {
                    self.e(I::I64Const(i64::MAX));
                }
                self.help(F_SSLICE);
            }
            StrOp::Trim | StrOp::TrimStart | StrOp::TrimEnd => {
                self.e(I::I32Const(match op {
                    StrOp::TrimStart => 1,
                    StrOp::TrimEnd => 2,
                    _ => 3,
                }));
                self.help(F_STRIM);
            }
            StrOp::Split => {
                let tid = self.tid_of(&Ty::arr(Ty::Str));
                self.e(I::I32Const(tid));
                self.help(F_SSPLIT);
            }
            StrOp::Lower | StrOp::Upper => {
                self.uses_case = true;
                self.e(I::I32Const(i32::from(op == StrOp::Upper)));
                self.help(F_SCASE);
            }
            StrOp::PadStart | StrOp::PadEnd => {
                if args.len() < 3 {
                    let space = self.intern(" ");
                    self.e(I::I32Const(space));
                }
                self.e(I::I32Const(i32::from(op == StrOp::PadStart)));
                self.help(F_SPAD);
            }
            StrOp::At => self.help(F_SCHAR),
            _ => self.help(F_SREPEAT),
        }
    }

    pub(crate) fn byte_op(&mut self, op: ByteOp, args: &'c [Expr]) {
        for a in args {
            self.expr(a);
            if a.ty == Ty::I64 && op != ByteOp::Char {
                self.e(I::I32WrapI64);
            }
        }
        if op == ByteOp::Byte {
            self.e(I::I32Add);
        }
        self.e(match op {
            ByteOp::Length => I::I64Load32U(ma(0, 2)),
            ByteOp::Find => I::Call(self.fb + F_SFIND),
            ByteOp::Holds => I::Call(self.fb + F_SAT),
            ByteOp::Place => I::Call(self.fb + F_SBYTE),
            ByteOp::Units => I::Call(self.fb + F_SUNITS),
            ByteOp::Cut => I::Call(self.fb + F_SSUB),
            ByteOp::Code => I::Call(self.fb + F_CPAT),
            ByteOp::Byte => I::I64Load8U(ma(STR_HEAD as u32, 0)),
            ByteOp::Char => I::Call(self.fb + F_SCODE),
            ByteOp::Written => return self.written_bytes(),
            ByteOp::Listed => return self.listed_bytes(),
            ByteOp::IsUtf8 => return self.is_utf8(),
        });
        if matches!(
            op,
            ByteOp::Find | ByteOp::Place | ByteOp::Units | ByteOp::Code
        ) {
            self.e(I::I64ExtendI32S);
        }
    }

    fn written_bytes(&mut self) {
        let [list, size, out, whole] = [(); 4].map(|()| self.tmp(ValType::I32));
        let mut code = B::default();
        code.s(list).g(list).i(I::I32Load(ma(0, 2))).s(size);
        code.alloc_str(self.fb, size, out, whole);
        code.g(whole).g(list).i(I::I32Load(ma(8, 2))).g(size);
        code.i(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        code.g(out).call(self.fb, F_SETU);
        for i in code.into_code() {
            self.e(i);
        }
    }

    fn listed_bytes(&mut self) {
        let (text, size) = (self.tmp(ValType::I32), self.tmp(ValType::I32));
        let mut code = B::default();
        code.s(text).g(text).i(I::I32Load(ma(0, 2))).s(size);
        for i in code.into_code() {
            self.e(i);
        }
        let list = self.new_array(&Ty::Num(Num::U8), size, size);
        let mut code = B::default();
        code.g(list).i(I::I32Load(ma(8, 2)));
        code.g(text).k(STR_HEAD).i(I::I32Add).g(size);
        code.i(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
        code.g(list);
        for i in code.into_code() {
            self.e(i);
        }
    }

    fn is_utf8(&mut self) {
        let list = self.tmp(ValType::I32);
        let mut code = B::default();
        code.s(list).g(list).i(I::I32Load(ma(8, 2)));
        code.g(list).i(I::I32Load(ma(0, 2))).call(self.fb, F_UTF8);
        code.k(0).i(I::I32GeS);
        for i in code.into_code() {
            self.e(i);
        }
    }

    pub(crate) fn next_character(&mut self, s: u32, at: u32) {
        let (from, first) = (self.tmp(ValType::I32), self.tmp(ValType::I32));
        self.e(I::LocalGet(at));
        self.e(I::I32WrapI64);
        self.e(I::LocalSet(from));
        let mut code = B::default();
        code.byte(s, from).s(first);
        code.g(s).g(from).g(from).char_len(first).i(I::I32Add);
        code.call(self.fb, F_SSUB).t(first);
        code.g(at).g(first).i(I::I64Load32U(ma(0, 2)));
        code.i(I::I64Add).s(at);
        for i in code.into_code() {
            self.e(i);
        }
    }

    fn string_search(&mut self, op: StrOp, args: &'c [Expr]) {
        let s = self.tmp(ValType::I32);
        self.look_before(&args[0], &args[1]);
        self.e(I::LocalTee(s));
        self.look_at(&args[1]);
        if op == StrOp::EndsWith {
            let t = self.tmp(ValType::I32);
            for i in [
                I::LocalTee(t),
                I::LocalGet(s),
                I::I32Load(ma(0, 2)),
                I::LocalGet(t),
                I::I32Load(ma(0, 2)),
                I::I32Sub,
            ] {
                self.e(i);
            }
            self.help(F_SAT);
            return;
        }
        self.e(I::I32Const(0));
        if op == StrOp::StartsWith {
            self.help(F_SAT);
            return;
        }
        self.help(F_SFIND);
        if op == StrOp::Includes {
            self.e(I::I32Const(0));
            self.e(I::I32GeS);
            return;
        }
        let p = self.tmp(ValType::I32);
        for i in [
            I::LocalTee(p),
            I::I32Const(0),
            I::I32LtS,
            I::If(BlockType::Result(ValType::I64)),
            I::I64Const(-1),
            I::Else,
            I::LocalGet(s),
            I::LocalGet(p),
            I::Call(self.fb + F_SUNITS),
            I::I64ExtendI32U,
            I::End,
        ] {
            self.e(i);
        }
    }

    pub(crate) fn join_array(&mut self, args: &'c [Expr]) {
        self.exprs(args);
        if args.len() < 2 {
            let comma = self.intern(",");
            self.e(I::I32Const(comma));
        }
        self.help(F_SJOIN);
    }
}
