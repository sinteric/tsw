use oxc_ast::ast::{BinaryOperator, Expression};
use oxc_span::Span;
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::layout::{
    F_ALLOC, F_CPAT, F_ISWS, F_SAT, F_SBYTE, F_SCASE, F_SCMP, F_SETU, F_SFIND, F_SIZE, F_SJOIN,
    F_SLEN, F_SPAD, F_SREPEAT, F_SSLICE, F_SSPLIT, F_SSUB, F_STRIM, F_SUNITS, F_ULIM, MAX_UNITS,
    STR_HEAD, TID_RAW, ma,
};
use crate::types::Ty;
use crate::{R, err, err_rule};

#[derive(Default)]
pub(crate) struct B {
    c: Vec<I<'static>>,
}

impl B {
    pub(crate) fn i(&mut self, x: I<'static>) -> &mut Self {
        self.c.push(x);
        self
    }
    pub(crate) fn g(&mut self, l: u32) -> &mut Self {
        self.i(I::LocalGet(l))
    }
    pub(crate) fn s(&mut self, l: u32) -> &mut Self {
        self.i(I::LocalSet(l))
    }
    pub(crate) fn t(&mut self, l: u32) -> &mut Self {
        self.i(I::LocalTee(l))
    }
    pub(crate) fn k(&mut self, v: i32) -> &mut Self {
        self.i(I::I32Const(v))
    }
    pub(crate) fn k64(&mut self, v: i64) -> &mut Self {
        self.i(I::I64Const(v))
    }
    pub(crate) fn call(&mut self, fb: u32, f: u32) -> &mut Self {
        self.i(I::Call(fb + f))
    }
    pub(crate) fn len(&mut self, s: u32) -> &mut Self {
        self.g(s).i(I::I32Load(ma(0, 2)))
    }
    pub(crate) fn byte(&mut self, s: u32, at: u32) -> &mut Self {
        self.g(s).g(at).i(I::I32Add).i(I::I32Load8U(ma(8, 0)))
    }
    pub(crate) fn inc(&mut self, l: u32, by: u32) -> &mut Self {
        self.g(l).g(by).i(I::I32Add).s(l)
    }
    pub(crate) fn add1(&mut self, l: u32) -> &mut Self {
        self.g(l).k(1).i(I::I32Add).s(l)
    }
    pub(crate) fn lead(&mut self) -> &mut Self {
        self.k(0xc0).i(I::I32And).k(0x80).i(I::I32Ne)
    }
    pub(crate) fn open(&mut self) -> &mut Self {
        self.i(I::Block(BlockType::Empty))
            .i(I::Loop(BlockType::Empty))
    }
    pub(crate) fn close(&mut self) -> &mut Self {
        self.i(I::Br(0)).i(I::End).i(I::End)
    }
    pub(crate) fn when(&mut self) -> &mut Self {
        self.i(I::If(BlockType::Empty))
    }
    pub(crate) fn end(&mut self) -> &mut Self {
        self.i(I::End)
    }
    pub(crate) fn trap_if(&mut self) -> &mut Self {
        self.when().i(I::Unreachable).end()
    }
    pub(crate) fn ret_if(&mut self, l: u32) -> &mut Self {
        self.when().g(l).i(I::Return).end()
    }
    pub(crate) fn units(&mut self, s: u32) -> &mut Self {
        self.g(s).i(I::I32Load(ma(4, 2)))
    }
    pub(crate) fn ascii(&mut self, s: u32) -> &mut Self {
        self.g(s).i(I::I32Load(ma(4, 2))).len(s).i(I::I32Eq)
    }
    pub(crate) fn copy(&mut self, dst: u32, src: u32, n: u32) -> &mut Self {
        self.g(dst)
            .g(src)
            .k(STR_HEAD)
            .i(I::I32Add)
            .g(n)
            .i(I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            })
            .inc(dst, n)
    }
    pub(crate) fn alloc_str(&mut self, fb: u32, n: u32, p: u32, w: u32) -> &mut Self {
        self.g(n)
            .k(STR_HEAD)
            .i(I::I32Add)
            .k(TID_RAW)
            .call(fb, F_ALLOC)
            .t(p)
            .g(n)
            .i(I::I32Store(ma(0, 2)))
            .g(p)
            .k(STR_HEAD)
            .i(I::I32Add)
            .s(w)
    }
    pub(crate) fn char_len(&mut self, b: u32) -> &mut Self {
        self.k(1)
            .g(b)
            .k(0xc0)
            .i(I::I32GeU)
            .i(I::I32Add)
            .g(b)
            .k(0xe0)
            .i(I::I32GeU)
            .i(I::I32Add)
            .g(b)
            .k(0xf0)
            .i(I::I32GeU)
            .i(I::I32Add)
    }
    pub(crate) fn tail(&mut self, p: u32, off: u32, shift: i32) -> &mut Self {
        self.g(p).i(I::I32Load8U(ma(off, 0))).k(0x3f).i(I::I32And);
        if shift > 0 {
            self.k(shift).i(I::I32Shl);
        }
        self.i(I::I32Or)
    }
    pub(crate) fn done(&self, locals: &[(u32, ValType)]) -> WFunction {
        let mut f = WFunction::new(locals.iter().copied());
        for x in &self.c {
            f.instruction(x);
        }
        f.instruction(&I::End);
        f
    }
}

pub(crate) fn i32s(n: u32) -> [(u32, ValType); 1] {
    [(n, ValType::I32)]
}

fn cp_at() -> WFunction {
    let (s, i, p, b) = (0, 1, 2, 3);
    let mut f = B::default();
    f.g(s).g(i).i(I::I32Add).t(p).i(I::I32Load8U(ma(8, 0))).t(b);
    f.k(0x80).i(I::I32LtU).ret_if(b);
    f.g(b).k(0xe0).i(I::I32LtU).when();
    f.g(b).k(0x1f).i(I::I32And).k(6).i(I::I32Shl).tail(p, 9, 0);
    f.i(I::Return).end();
    f.g(b).k(0xf0).i(I::I32LtU).when();
    f.g(b).k(0x0f).i(I::I32And).k(12).i(I::I32Shl);
    f.tail(p, 9, 6).tail(p, 10, 0).i(I::Return).end();
    f.g(b).k(7).i(I::I32And).k(18).i(I::I32Shl);
    f.tail(p, 9, 12).tail(p, 10, 6).tail(p, 11, 0);
    f.done(&i32s(2))
}

fn is_ws() -> WFunction {
    let cp = 0;
    let mut f = B::default();
    f.g(cp).k(9).i(I::I32Sub).k(4).i(I::I32LeU);
    f.g(cp)
        .k(0x2000)
        .i(I::I32Sub)
        .k(10)
        .i(I::I32LeU)
        .i(I::I32Or);
    for c in [
        0x20, 0xa0, 0x1680, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff,
    ] {
        f.g(cp).k(c).i(I::I32Eq).i(I::I32Or);
    }
    f.done(&[])
}

fn order_key(f: &mut B, fb: u32, s: u32, at: u32, out: u32) {
    f.g(s).g(at).call(fb, F_CPAT).t(out);
    f.g(out).k(0xe000).i(I::I32GeU);
    f.g(out).k(0x10000).i(I::I32LtU).i(I::I32And);
    f.k(20).i(I::I32Shl).i(I::I32Or).s(out);
}

fn sign(f: &mut B, a: u32, b: u32) {
    f.g(a).g(b).i(I::I32GtU).g(a).g(b).i(I::I32LtU).i(I::I32Sub);
}

fn scmp(fb: u32) -> WFunction {
    let (a, b, la, lb, i, n, x, y) = (0, 1, 2, 3, 4, 5, 6, 7);
    let mut f = B::default();
    f.len(a).s(la).len(b).s(lb);
    f.g(la).g(lb).g(la).g(lb).i(I::I32LtU).i(I::Select).s(n);
    f.open();
    f.g(i).k(8).i(I::I32Add).g(n).i(I::I32GtU).i(I::BrIf(1));
    f.g(a).g(i).i(I::I32Add).i(I::I64Load(ma(8, 0)));
    f.g(b).g(i).i(I::I32Add).i(I::I64Load(ma(8, 0)));
    f.i(I::I64Ne).i(I::BrIf(1));
    f.g(i).k(8).i(I::I32Add).s(i).close();
    f.open();
    f.g(i).g(n).i(I::I32GeU).i(I::BrIf(1));
    f.byte(a, i).byte(b, i).i(I::I32Ne).i(I::BrIf(1));
    f.add1(i).close();
    f.g(i).g(n).i(I::I32Eq).when();
    sign(&mut f, la, lb);
    f.i(I::Return).end();
    f.open();
    f.g(i).i(I::I32Eqz).i(I::BrIf(1));
    f.byte(a, i).lead().i(I::BrIf(1));
    f.g(i).k(1).i(I::I32Sub).s(i).close();
    order_key(&mut f, fb, a, i, x);
    order_key(&mut f, fb, b, i, y);
    sign(&mut f, x, y);
    f.done(&i32s(6))
}

fn count_units(f: &mut B, s: u32, i: u32, u: u32, b: u32) {
    f.byte(s, i).t(b).lead().g(u).i(I::I32Add);
    f.g(b).k(0xf0).i(I::I32GeU).i(I::I32Add).s(u);
    f.add1(i);
}

fn byte_at() -> WFunction {
    let (s, k, len, i, u, b, x) = (0, 1, 2, 3, 4, 5, 6);
    let mut f = B::default();
    f.len(s).s(len);
    f.ascii(s).when();
    f.g(k)
        .g(len)
        .g(k)
        .g(len)
        .i(I::I32LtU)
        .i(I::Select)
        .i(I::Return);
    f.end();
    count8(&mut f, s, i, len, u, x, Some(k));
    f.open();
    f.g(u).g(k).i(I::I32GeU).i(I::BrIf(1));
    f.g(i).g(len).i(I::I32GeU).i(I::BrIf(1));
    count_units(&mut f, s, i, u, b);
    f.close();
    f.g(u).g(k).i(I::I32GtU).trap_if();
    f.open();
    f.g(i).g(len).i(I::I32GeU).i(I::BrIf(1));
    f.byte(s, i).lead().i(I::BrIf(1));
    f.add1(i).close();
    f.g(i);
    f.done(&[(4, ValType::I32), (1, ValType::I64)])
}

fn units() -> WFunction {
    let (s, n, i, u, b, x) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.ascii(s).ret_if(n);
    count8(&mut f, s, i, n, u, x, None);
    f.open();
    f.g(i).g(n).i(I::I32GeU).i(I::BrIf(1));
    count_units(&mut f, s, i, u, b);
    f.close();
    f.g(u);
    f.done(&[(3, ValType::I32), (1, ValType::I64)])
}

fn count8(f: &mut B, s: u32, i: u32, n: u32, u: u32, x: u32, cap: Option<u32>) {
    let highs = 0x8080_8080_8080_8080_u64.cast_signed();
    let shl = |f: &mut B, k: i64| {
        f.i(I::LocalGet(x)).i(I::I64Const(k)).i(I::I64Shl);
    };
    f.open();
    f.g(i).k(8).i(I::I32Add).g(n).i(I::I32GtU).i(I::BrIf(1));
    if let Some(k) = cap {
        f.g(u).k(8).i(I::I32Add).g(k).i(I::I32GtU).i(I::BrIf(1));
    }
    f.g(s)
        .g(i)
        .i(I::I32Add)
        .i(I::I64Load(ma(8, 0)))
        .i(I::LocalSet(x));
    f.g(u).k(8).i(I::I32Add);
    f.i(I::LocalGet(x));
    shl(f, 1);
    f.i(I::I64Const(-1)).i(I::I64Xor).i(I::I64And);
    f.i(I::I64Const(highs))
        .i(I::I64And)
        .i(I::I64Popcnt)
        .i(I::I32WrapI64)
        .i(I::I32Sub);
    f.i(I::LocalGet(x));
    shl(f, 1);
    f.i(I::I64And);
    shl(f, 2);
    f.i(I::I64And);
    shl(f, 3);
    f.i(I::I64And);
    f.i(I::I64Const(highs))
        .i(I::I64And)
        .i(I::I64Popcnt)
        .i(I::I32WrapI64)
        .i(I::I32Add)
        .s(u);
    f.g(i).k(8).i(I::I32Add).s(i).close();
}

fn matches_at(f: &mut B, s: u32, t: u32, at: u32, lt: u32, j: u32, miss: u32) {
    f.k(0).s(j);
    f.open();
    f.g(j).k(8).i(I::I32Add).g(lt).i(I::I32GtU).i(I::BrIf(1));
    f.g(s)
        .g(at)
        .i(I::I32Add)
        .g(j)
        .i(I::I32Add)
        .i(I::I64Load(ma(8, 0)));
    f.g(t).g(j).i(I::I32Add).i(I::I64Load(ma(8, 0)));
    f.i(I::I64Ne).i(I::BrIf(miss + 2));
    f.g(j).k(8).i(I::I32Add).s(j).close();
    f.open();
    f.g(j).g(lt).i(I::I32GeU).i(I::BrIf(1));
    f.g(s)
        .g(at)
        .i(I::I32Add)
        .g(j)
        .i(I::I32Add)
        .i(I::I32Load8U(ma(8, 0)));
    f.byte(t, j).i(I::I32Ne).i(I::BrIf(miss + 2));
    f.add1(j).close();
}

fn find() -> WFunction {
    let (s, t, from, ls, lt, j, last, pat, x) = (0, 1, 2, 3, 4, 5, 6, 7, 8);
    let ones = 0x0101_0101_0101_0101_i64;
    let highs = 0x8080_8080_8080_8080_u64.cast_signed();
    let mut f = B::default();
    f.len(s).s(ls).len(t).s(lt);
    f.g(from).g(lt).i(I::I32Add).g(ls).i(I::I32GtU).when();
    f.k(-1).i(I::Return).end();
    f.g(lt).i(I::I32Eqz).ret_if(from);
    f.g(ls).g(lt).i(I::I32Sub).s(last);
    f.g(t)
        .i(I::I32Load8U(ma(8, 0)))
        .i(I::I64ExtendI32U)
        .i(I::I64Const(ones))
        .i(I::I64Mul)
        .i(I::LocalSet(pat));
    f.i(I::Loop(BlockType::Empty));
    f.open();
    f.g(from).k(8).i(I::I32Add).g(ls).i(I::I32GtU).i(I::BrIf(1));
    f.g(s)
        .g(from)
        .i(I::I32Add)
        .i(I::I64Load(ma(8, 0)))
        .i(I::LocalGet(pat))
        .i(I::I64Xor)
        .i(I::LocalTee(x))
        .i(I::I64Const(ones))
        .i(I::I64Sub)
        .i(I::LocalGet(x))
        .i(I::I64Const(-1))
        .i(I::I64Xor)
        .i(I::I64And)
        .i(I::I64Const(highs))
        .i(I::I64And)
        .i(I::LocalTee(x))
        .i(I::I64Eqz)
        .when();
    f.g(from).k(8).i(I::I32Add).s(from).i(I::Br(1)).end();
    f.g(from)
        .i(I::LocalGet(x))
        .i(I::I64Ctz)
        .i(I::I32WrapI64)
        .k(3)
        .i(I::I32ShrU)
        .i(I::I32Add)
        .s(from)
        .i(I::Br(1));
    f.end().end();
    f.g(from).g(last).i(I::I32GtU).when();
    f.k(-1).i(I::Return).end();
    f.i(I::Block(BlockType::Empty));
    matches_at(&mut f, s, t, from, lt, j, 0);
    f.g(from).i(I::Return).end();
    f.add1(from).i(I::Br(0)).end();
    f.k(-1);
    f.done(&[(4, ValType::I32), (2, ValType::I64)])
}

fn at() -> WFunction {
    let (s, t, off, ls, lt, j) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.len(s).s(ls).len(t).s(lt);
    f.g(off).k(0).i(I::I32LtS);
    f.g(off)
        .g(lt)
        .i(I::I32Add)
        .g(ls)
        .i(I::I32GtU)
        .i(I::I32Or)
        .when();
    f.k(0).i(I::Return).end();
    f.i(I::Block(BlockType::Empty));
    matches_at(&mut f, s, t, off, lt, j, 0);
    f.k(1).i(I::Return).end();
    f.k(0);
    f.done(&i32s(3))
}

fn sub(fb: u32) -> WFunction {
    let (s, b0, b1, n, p, w) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.g(b0)
        .i(I::I32Eqz)
        .g(b1)
        .len(s)
        .i(I::I32Eq)
        .i(I::I32And)
        .ret_if(s);
    f.g(b1).g(b0).i(I::I32Sub).s(n);
    f.alloc_str(fb, n, p, w);
    f.g(w).g(s).k(STR_HEAD).i(I::I32Add).g(b0).i(I::I32Add).g(n);
    f.i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.ascii(s).when();
    f.g(p).g(n).i(I::I32Store(ma(4, 2))).g(p).i(I::Return).end();
    f.g(p).call(fb, F_SETU);
    f.done(&i32s(3))
}

fn clamp_index(f: &mut B, x: u32, len: u32, out: u32) {
    f.g(x).k64(0).i(I::I64LtS);
    f.i(I::If(BlockType::Result(ValType::I64)));
    f.g(len).g(x).i(I::I64Add).k64(0);
    f.g(len).g(x).i(I::I64Add).k64(0).i(I::I64GtS).i(I::Select);
    f.i(I::Else);
    f.g(x).g(len).g(x).g(len).i(I::I64LtS).i(I::Select);
    f.end().s(out);
}

fn slice(fb: u32) -> WFunction {
    let (s, a, b, len, from, to) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.g(s).call(fb, F_SLEN).s(len);
    clamp_index(&mut f, a, len, from);
    clamp_index(&mut f, b, len, to);
    f.g(to).g(from).i(I::I64LeS).when();
    f.g(s).k(0).k(0).call(fb, F_SSUB).i(I::Return).end();
    f.g(s);
    f.g(s).g(from).i(I::I32WrapI64).call(fb, F_SBYTE);
    f.g(s).g(to).i(I::I32WrapI64).call(fb, F_SBYTE);
    f.call(fb, F_SSUB);
    f.done(&[(3, ValType::I64)])
}

fn trim(fb: u32) -> WFunction {
    let (s, mode, a, b, k) = (0, 1, 2, 3, 4);
    let mut f = B::default();
    f.len(s).s(b);
    f.g(mode).k(1).i(I::I32And).when();
    f.open();
    f.g(a).g(b).i(I::I32GeU).i(I::BrIf(1));
    f.g(s)
        .g(a)
        .call(fb, F_CPAT)
        .call(fb, F_ISWS)
        .i(I::I32Eqz)
        .i(I::BrIf(1));
    f.byte(s, a).s(k).g(a).char_len(k).i(I::I32Add).s(a);
    f.close();
    f.end();
    f.g(mode).k(2).i(I::I32And).when();
    f.open();
    f.g(a).g(b).i(I::I32GeU).i(I::BrIf(1));
    f.g(b).k(1).i(I::I32Sub).s(k);
    f.open();
    f.byte(s, k).lead().i(I::BrIf(1));
    f.g(k).k(1).i(I::I32Sub).s(k).close();
    f.g(s)
        .g(k)
        .call(fb, F_CPAT)
        .call(fb, F_ISWS)
        .i(I::I32Eqz)
        .i(I::BrIf(1));
    f.g(k).s(b).close();
    f.end();
    f.g(s).g(a).g(b).call(fb, F_SSUB);
    f.done(&i32s(3))
}

fn split(fb: u32) -> WFunction {
    let (s, sep, atid, ls, lt, n, i, p, arr, data, c, k) = (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
    let mut f = B::default();
    f.len(s).s(ls).len(sep).s(lt);
    f.g(lt).i(I::I32Eqz).i(I::If(BlockType::Empty));
    f.open();
    f.g(i).g(ls).i(I::I32GeU).i(I::BrIf(1));
    f.byte(s, i).t(c).k(0xf0).i(I::I32GeU).trap_if();
    f.g(c).lead().g(n).i(I::I32Add).s(n);
    f.add1(i).close();
    f.i(I::Else);
    f.k(1).s(n);
    f.open();
    f.g(s)
        .g(sep)
        .g(i)
        .call(fb, F_SFIND)
        .t(p)
        .k(0)
        .i(I::I32LtS)
        .i(I::BrIf(1));
    f.add1(n).g(p).g(lt).i(I::I32Add).s(i).close();
    f.end();
    f.k(12)
        .g(atid)
        .call(fb, F_ALLOC)
        .t(arr)
        .g(n)
        .i(I::I32Store(ma(0, 2)));
    f.g(arr).g(n).i(I::I32Store(ma(4, 2)));
    f.g(arr)
        .g(n)
        .i(I::I64ExtendI32U)
        .k64(2)
        .i(I::I64Shl)
        .call(fb, F_SIZE)
        .k(TID_RAW)
        .call(fb, F_ALLOC)
        .t(data);
    f.i(I::I32Store(ma(8, 2)));
    f.k(0).s(i);
    f.g(lt).i(I::I32Eqz).i(I::If(BlockType::Empty));
    f.open();
    f.g(i).g(ls).i(I::I32GeU).i(I::BrIf(1));
    f.byte(s, i).s(c);
    f.g(data).g(k).k(2).i(I::I32Shl).i(I::I32Add);
    f.g(s)
        .g(i)
        .g(i)
        .char_len(c)
        .i(I::I32Add)
        .t(p)
        .call(fb, F_SSUB);
    f.i(I::I32Store(ma(0, 2)));
    f.g(p).s(i).add1(k).close();
    f.i(I::Else);
    f.open();
    f.g(s).g(sep).g(i).call(fb, F_SFIND).s(p);
    f.g(data).g(k).k(2).i(I::I32Shl).i(I::I32Add);
    f.g(s)
        .g(i)
        .g(p)
        .g(ls)
        .g(p)
        .k(0)
        .i(I::I32GeS)
        .i(I::Select)
        .call(fb, F_SSUB);
    f.i(I::I32Store(ma(0, 2)));
    f.g(p).k(0).i(I::I32LtS).i(I::BrIf(1));
    f.add1(k).g(p).g(lt).i(I::I32Add).s(i).close();
    f.end();
    f.g(arr);
    f.done(&i32s(9))
}

fn join(fb: u32) -> WFunction {
    let (arr, sep, n, data, ls, tot, k, p, w, e, u) = (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
    let mut f = B::default();
    f.g(arr).i(I::I32Load(ma(0, 2))).s(n);
    f.g(arr).i(I::I32Load(ma(8, 2))).s(data);
    f.len(sep).s(ls);
    f.g(n).i(I::I32Eqz).when();
    f.g(sep).k(0).k(0).call(fb, F_SSUB).i(I::Return).end();
    f.g(ls).g(n).k(1).i(I::I32Sub).i(I::I32Mul).s(tot);
    f.units(sep)
        .i(I::I64ExtendI32U)
        .g(n)
        .k(1)
        .i(I::I32Sub)
        .i(I::I64ExtendI32U)
        .i(I::I64Mul)
        .s(u);
    f.open();
    f.g(k).g(n).i(I::I32GeU).i(I::BrIf(1));
    f.g(data)
        .g(k)
        .k(2)
        .i(I::I32Shl)
        .i(I::I32Add)
        .i(I::I32Load(ma(0, 2)))
        .s(e);
    f.len(e).g(tot).i(I::I32Add).s(tot);
    f.units(e).i(I::I64ExtendI32U).g(u).i(I::I64Add).s(u);
    f.add1(k).close();
    f.g(u).call(fb, F_ULIM).i(I::Drop);
    f.alloc_str(fb, tot, p, w);
    f.g(p).g(u).i(I::I32WrapI64).i(I::I32Store(ma(4, 2)));
    f.k(0).s(k);
    f.open();
    f.g(k).g(n).i(I::I32GeU).i(I::BrIf(1));
    f.g(k).when().copy(w, sep, ls).end();
    f.g(data)
        .g(k)
        .k(2)
        .i(I::I32Shl)
        .i(I::I32Add)
        .i(I::I32Load(ma(0, 2)))
        .s(e);
    f.len(e).s(tot);
    f.copy(w, e, tot);
    f.add1(k).close();
    f.g(p);
    f.done(&[(8, ValType::I32), (1, ValType::I64)])
}

fn pad(fb: u32) -> WFunction {
    let (s, target, fill, start) = (0, 1, 2, 3);
    let (len16, need, fu) = (4, 5, 6);
    let (ls, lf, whole, pb, tot, p, w, k) = (7, 8, 9, 10, 11, 12, 13, 14);
    let mut f = B::default();
    f.g(s).call(fb, F_SLEN).s(len16);
    f.g(target).g(len16).i(I::I64LeS).ret_if(s);
    f.len(fill).t(lf).i(I::I32Eqz).ret_if(s);
    f.g(target).k64(i64::from(MAX_UNITS)).i(I::I64GtS).trap_if();
    f.g(target).g(len16).i(I::I64Sub).s(need);
    f.g(fill).call(fb, F_SLEN).s(fu);
    f.g(need).g(fu).i(I::I64DivU).i(I::I32WrapI64).s(whole);
    f.g(need).g(fu).i(I::I64RemU).i(I::I32WrapI64).s(pb);
    f.g(pb).when().g(fill).g(pb).call(fb, F_SBYTE).s(pb).end();
    f.len(s).s(ls);
    f.g(ls)
        .g(whole)
        .g(lf)
        .i(I::I32Mul)
        .i(I::I32Add)
        .g(pb)
        .i(I::I32Add)
        .s(tot);
    f.alloc_str(fb, tot, p, w);
    f.g(start).i(I::I32Eqz).when().copy(w, s, ls).end();
    f.open();
    f.g(k).g(whole).i(I::I32GeU).i(I::BrIf(1));
    f.copy(w, fill, lf).add1(k).close();
    f.copy(w, fill, pb);
    f.g(start).when().copy(w, s, ls).end();
    f.g(p).call(fb, F_SETU);
    f.done(&[(3, ValType::I64), (8, ValType::I32)])
}

fn repeat(fb: u32) -> WFunction {
    let (s, n, ls, tot, p, w, k, m) = (0, 1, 2, 3, 4, 5, 6, 7);
    let mut f = B::default();
    f.g(n).k64(0).i(I::I64LtS).trap_if();
    f.len(s).t(ls).i(I::I32Eqz).ret_if(s);
    f.g(n).k64(i64::from(MAX_UNITS)).i(I::I64GtS).trap_if();
    f.g(s)
        .call(fb, F_SLEN)
        .g(n)
        .i(I::I64Mul)
        .k64(i64::from(MAX_UNITS))
        .i(I::I64GtS)
        .trap_if();
    f.g(n).i(I::I32WrapI64).t(m).g(ls).i(I::I32Mul).s(tot);
    f.alloc_str(fb, tot, p, w);
    f.g(p).units(s).g(m).i(I::I32Mul).i(I::I32Store(ma(4, 2)));
    f.g(tot).i(I::I32Eqz).ret_if(p);
    f.copy(w, s, ls).g(ls).s(k);
    f.open();
    f.g(k).g(tot).i(I::I32GeU).i(I::BrIf(1));
    f.g(tot).g(k).i(I::I32Sub).s(m);
    f.g(k).g(m).g(k).g(m).i(I::I32LtU).i(I::Select).s(m);
    f.g(w).g(p).k(STR_HEAD).i(I::I32Add).g(m).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.inc(w, m).g(k).g(m).i(I::I32Add).s(k).close();
    f.g(p);
    f.done(&i32s(6))
}

pub(crate) fn bodies(fb: u32) -> Vec<WFunction> {
    vec![
        cp_at(),
        scmp(fb),
        byte_at(),
        units(),
        find(),
        at(),
        sub(fb),
        slice(fb),
        is_ws(),
        trim(fb),
        split(fb),
        join(fb),
        pad(fb),
        repeat(fb),
    ]
}

pub(crate) fn set_units() -> WFunction {
    let (p, n, i, u, b, x) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.len(p).s(n);
    count8(&mut f, p, i, n, u, x, None);
    f.open();
    f.g(i).g(n).i(I::I32GeU).i(I::BrIf(1));
    count_units(&mut f, p, i, u, b);
    f.close();
    f.g(p).g(u).i(I::I32Store(ma(4, 2)));
    f.g(p);
    f.done(&[(4, ValType::I32), (1, ValType::I64)])
}

const STRING_METHODS: &str = "includes, startsWith, endsWith, indexOf, slice, trim, trimStart, trimEnd, split, padStart, padEnd, repeat, toLowerCase, toUpperCase";

fn string_known(method: &str, span: Span) -> R<()> {
    match method {
        "includes" | "startsWith" | "endsWith" | "indexOf" | "slice" | "trim" | "trimStart"
        | "trimEnd" | "split" | "padStart" | "padEnd" | "repeat" | "toLowerCase"
        | "toUpperCase" => Ok(()),
        "localeCompare" => err_rule(
            span,
            "compare-strings-with-operators",
            "localeCompare orders text by the language settings of the machine it runs on, so two machines can disagree: compare with `<`, `a < b ? -1 : a > b ? 1 : 0`",
        ),
        "toLocaleLowerCase" | "toLocaleUpperCase" => err_rule(
            span,
            "change-case-without-locale",
            format!(
                "{method} changes case by the language settings of the machine it runs on, so two machines can disagree: use `{}`",
                if method == "toLocaleLowerCase" {
                    "toLowerCase"
                } else {
                    "toUpperCase"
                }
            ),
        ),
        _ => err_rule(
            span,
            "known-method",
            format!("string has no method `{method}`; strings have {STRING_METHODS}"),
        ),
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn str_order(&mut self, op: BinaryOperator) {
        self.e(I::Call(self.fb + F_SCMP));
        self.e(I::I32Const(0));
        self.e(match op {
            BinaryOperator::LessThan => I::I32LtS,
            BinaryOperator::LessEqualThan => I::I32LeS,
            BinaryOperator::GreaterThan => I::I32GtS,
            _ => I::I32GeS,
        });
    }

    fn str_args(
        &mut self,
        method: &str,
        args: &[&'s Expression<'s>],
        want: &[Ty],
        least: usize,
        span: Span,
    ) -> R<()> {
        if args.len() < least || args.len() > want.len() {
            let shown: Vec<String> = want.iter().map(|t| self.ty_name(t)).collect();
            let count = if least == want.len() {
                format!("{least}")
            } else {
                format!("{least} to {}", want.len())
            };
            return err(
                span,
                format!("{method} takes {count} argument(s): {}", shown.join(", ")),
            );
        }
        for (a, t) in args.iter().zip(want) {
            self.expr_as(a, t)?;
        }
        Ok(())
    }

    pub(crate) fn string_method(
        &mut self,
        object: &'s Expression<'s>,
        method: &str,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        string_known(method, span)?;
        self.expr_as(object, &Ty::Str)?;
        let fb = self.fb;
        match method {
            "includes" | "indexOf" | "startsWith" => self.search(method, args, span),
            "endsWith" => {
                let s = self.tmp(ValType::I32);
                let t = self.tmp(ValType::I32);
                self.e(I::LocalTee(s));
                self.str_args(method, args, &[Ty::Str], 1, span)?;
                self.e(I::LocalTee(t));
                self.e(I::LocalGet(s));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::LocalGet(t));
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Sub);
                self.e(I::Call(fb + F_SAT));
                Ok(Ty::Bool)
            }
            "slice" => {
                self.str_args(method, args, &[Ty::I64, Ty::I64], 0, span)?;
                if args.is_empty() {
                    self.e(I::I64Const(0));
                }
                if args.len() < 2 {
                    self.e(I::I64Const(i64::MAX));
                }
                self.e(I::Call(fb + F_SSLICE));
                Ok(Ty::Str)
            }
            "trim" | "trimStart" | "trimEnd" => {
                self.str_args(method, args, &[], 0, span)?;
                self.e(I::I32Const(match method {
                    "trimStart" => 1,
                    "trimEnd" => 2,
                    _ => 3,
                }));
                self.e(I::Call(fb + F_STRIM));
                Ok(Ty::Str)
            }
            "split" => {
                self.str_args(method, args, &[Ty::Str], 1, span)?;
                let out = Ty::arr(Ty::Str);
                let atid = self.tid_of(&out);
                self.e(I::I32Const(atid));
                self.e(I::Call(fb + F_SSPLIT));
                Ok(out)
            }
            "toLowerCase" | "toUpperCase" => {
                self.str_args(method, args, &[], 0, span)?;
                self.uses_case = true;
                self.e(I::I32Const(i32::from(method == "toUpperCase")));
                self.e(I::Call(fb + F_SCASE));
                Ok(Ty::Str)
            }
            "padStart" | "padEnd" => {
                self.str_args(method, args, &[Ty::I64, Ty::Str], 1, span)?;
                if args.len() == 1 {
                    let space = self.intern(" ");
                    self.e(I::I32Const(space));
                }
                self.e(I::I32Const(i32::from(method == "padStart")));
                self.e(I::Call(fb + F_SPAD));
                Ok(Ty::Str)
            }
            _ => {
                self.str_args(method, args, &[Ty::I64], 1, span)?;
                self.e(I::Call(fb + F_SREPEAT));
                Ok(Ty::Str)
            }
        }
    }

    fn search(&mut self, method: &str, args: &[&'s Expression<'s>], span: Span) -> R<Ty> {
        let fb = self.fb;
        let s = self.tmp(ValType::I32);
        self.e(I::LocalTee(s));
        self.str_args(method, args, &[Ty::Str], 1, span)?;
        self.e(I::I32Const(0));
        if method == "startsWith" {
            self.e(I::Call(fb + F_SAT));
            return Ok(Ty::Bool);
        }
        self.e(I::Call(fb + F_SFIND));
        if method == "includes" {
            self.e(I::I32Const(0));
            self.e(I::I32GeS);
            return Ok(Ty::Bool);
        }
        let p = self.tmp(ValType::I32);
        self.e(I::LocalTee(p));
        self.e(I::I32Const(0));
        self.e(I::I32LtS);
        self.e(I::If(BlockType::Result(ValType::I64)));
        self.e(I::I64Const(-1));
        self.e(I::Else);
        self.e(I::LocalGet(s));
        self.e(I::LocalGet(p));
        self.e(I::Call(fb + F_SUNITS));
        self.e(I::I64ExtendI32U);
        self.e(I::End);
        Ok(Ty::I64)
    }

    pub(crate) fn join(
        &mut self,
        object: &'s Expression<'s>,
        args: &[&'s Expression<'s>],
        span: Span,
    ) -> R<Ty> {
        let Ty::Array(el, _) = self.expr(object, None)? else {
            unreachable!()
        };
        if *el != Ty::Str {
            return err_rule(
                span,
                "join-strings",
                format!(
                    "join puts strings together, and these elements are {}: make them text first with `map`, turning each into a template string, then join",
                    self.ty_name(&el)
                ),
            );
        }
        self.str_args("join", args, &[Ty::Str], 0, span)?;
        if args.is_empty() {
            let comma = self.intern(",");
            self.e(I::I32Const(comma));
        }
        self.e(I::Call(self.fb + F_SJOIN));
        Ok(Ty::Str)
    }
}
