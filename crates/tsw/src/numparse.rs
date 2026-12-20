use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::layout::{F_ALLOC, F_FTOS, STR_HEAD, TID_RAW, ma};
use crate::strops::B;
use crate::text::umul;

const SPLIT: i32 = 19;
const EXACT: i64 = 1 << 53;
const MANT: i64 = (1 << 52) - 1;
const BILLION: i64 = 1_000_000_000;
const EXP_CAP: i32 = 100_000;

fn r64() -> BlockType {
    BlockType::Result(ValType::I64)
}

fn shr128(f: &mut B, hi: u32, lo: u32, r: u32) {
    f.g(r).k(128).i(I::I32GeU).i(I::If(r64())).k64(0).i(I::Else);
    f.g(r).k(64).i(I::I32GeU).i(I::If(r64()));
    f.g(hi)
        .g(r)
        .k(64)
        .i(I::I32Sub)
        .i(I::I64ExtendI32U)
        .i(I::I64ShrU);
    f.i(I::Else)
        .g(r)
        .i(I::I32Eqz)
        .i(I::If(r64()))
        .g(lo)
        .i(I::Else);
    f.g(lo).g(r).i(I::I64ExtendI32U).i(I::I64ShrU);
    f.g(hi)
        .k(64)
        .g(r)
        .i(I::I32Sub)
        .i(I::I64ExtendI32U)
        .i(I::I64Shl);
    f.i(I::I64Or).end().end().end();
}

fn count(f: &mut B, v: u32, w: u32, c: u32) {
    f.k(1).s(c).g(v).s(w);
    f.open();
    f.g(w).k64(10).i(I::I64DivU).t(w).i(I::I64Eqz).i(I::BrIf(1));
    f.add1(c);
    f.close();
}

fn put(f: &mut B, p: u32, v: u32, c: u32) {
    f.open();
    f.g(c).i(I::I32Eqz).i(I::BrIf(1));
    f.g(p).k(1).i(I::I32Sub).t(p);
    f.g(v)
        .k64(10)
        .i(I::I64RemU)
        .i(I::I32WrapI64)
        .k(48)
        .i(I::I32Add);
    f.i(I::I32Store8(ma(0, 0)));
    f.g(v).k64(10).i(I::I64DivU).s(v);
    f.g(c).k(1).i(I::I32Sub).s(c);
    f.close();
}

fn store_char(f: &mut B, p: u32, ch: u8) {
    f.g(p)
        .k(1)
        .i(I::I32Sub)
        .t(p)
        .k(i32::from(ch))
        .i(I::I32Store8(ma(0, 0)));
}

fn fraction(f: &mut B, l: &Fixed) {
    f.g(l.fr).i(I::I64ReinterpretF64).s(l.bits);
    f.g(l.bits).k64(MANT).i(I::I64And).s(l.k);
    f.g(l.bits).k64(52).i(I::I64ShrU).i(I::I32WrapI64).s(l.r);
    f.g(l.r).when();
    f.g(l.k).k64(1 << 52).i(I::I64Or).s(l.k);
    f.k(1075).g(l.r).i(I::I32Sub).s(l.j);
    f.i(I::Else).k(1074).s(l.j).end();
    f.k64(1).s(l.p5).k64(1).s(l.p10);
    f.k64(1).s(l.p5b).k64(1).s(l.p10b).k(0).s(l.c);
    f.open();
    f.g(l.c).g(1).i(I::I32GeS).i(I::BrIf(1));
    f.g(l.c).k(SPLIT).i(I::I32LtS).when();
    f.g(l.p5).k64(5).i(I::I64Mul).s(l.p5);
    f.g(l.p10).k64(10).i(I::I64Mul).s(l.p10);
    f.i(I::Else);
    f.g(l.p5b).k64(5).i(I::I64Mul).s(l.p5b);
    f.g(l.p10b).k64(10).i(I::I64Mul).s(l.p10b);
    f.end();
    f.add1(l.c);
    f.close();
    for x in umul(l.k, l.p5, l.lo, l.hi, l.t) {
        f.i(x);
    }
    f.g(1).k(SPLIT).i(I::I32GtS).when();
    for x in umul(l.lo, l.p5b, l.w, l.v, l.t) {
        f.i(x);
    }
    f.g(l.hi).g(l.p5b).i(I::I64Mul).g(l.v).i(I::I64Add).s(l.hi);
    f.g(l.w).s(l.lo);
    f.end();
    f.g(l.j).g(1).i(I::I32Sub).s(l.s);
    f.g(l.s).s(l.r);
    shr128(f, l.hi, l.lo, l.r);
    f.s(l.n);
    shr128(f, l.zero, l.hi, l.r);
    f.s(l.nhi);
    f.g(l.s).k(1).i(I::I32Sub).s(l.r);
    shr128(f, l.hi, l.lo, l.r);
    f.k64(1).i(I::I64And).s(l.w);
    f.g(l.n).g(l.w).i(I::I64Add).t(l.n);
    f.g(l.w)
        .i(I::I64LtU)
        .i(I::I64ExtendI32U)
        .g(l.nhi)
        .i(I::I64Add)
        .s(l.nhi);
    f.g(l.p10).s(l.plo).k64(0).s(l.phi);
    f.g(1).k(SPLIT).i(I::I32GtS).when();
    for x in umul(l.p10, l.p10b, l.plo, l.phi, l.t) {
        f.i(x);
    }
    f.end();
    f.g(l.n)
        .g(l.plo)
        .i(I::I64Eq)
        .g(l.nhi)
        .g(l.phi)
        .i(I::I64Eq)
        .i(I::I32And)
        .when();
    f.k64(0).s(l.n).k64(0).s(l.nhi);
    f.g(l.b)
        .k64(1)
        .i(I::I64Add)
        .t(l.b)
        .k64(BILLION)
        .i(I::I64Eq)
        .when();
    f.k64(0).s(l.b).g(l.a).k64(1).i(I::I64Add).s(l.a);
    f.end().end();
}

fn digits(f: &mut B, l: &Fixed) {
    f.g(l.nhi).i(I::I64Eqz).when();
    f.g(l.n).s(l.v).g(1).s(l.c);
    put(f, l.p, l.v, l.c);
    f.i(I::Else);
    f.g(1).s(l.rc);
    f.open();
    f.g(l.rc).k(0).i(I::I32LeS).i(I::BrIf(1));
    f.g(l.nhi).k64(BILLION).i(I::I64RemU).s(l.cur);
    f.g(l.nhi).k64(BILLION).i(I::I64DivU).s(l.nhi);
    f.g(l.cur)
        .k64(32)
        .i(I::I64Shl)
        .g(l.n)
        .k64(32)
        .i(I::I64ShrU)
        .i(I::I64Or)
        .s(l.cur);
    f.g(l.cur).k64(BILLION).i(I::I64DivU).s(l.q);
    f.g(l.cur)
        .k64(BILLION)
        .i(I::I64RemU)
        .k64(32)
        .i(I::I64Shl)
        .g(l.n)
        .k64(0xffff_ffff)
        .i(I::I64And)
        .i(I::I64Or)
        .s(l.cur);
    f.g(l.q)
        .k64(32)
        .i(I::I64Shl)
        .g(l.cur)
        .k64(BILLION)
        .i(I::I64DivU)
        .i(I::I64Or)
        .s(l.n);
    f.g(l.cur).k64(BILLION).i(I::I64RemU).s(l.v);
    f.g(l.rc).k(9).g(l.rc).k(9).i(I::I32LtS).i(I::Select).s(l.c);
    f.g(l.rc).g(l.c).i(I::I32Sub).s(l.rc);
    put(f, l.p, l.v, l.c);
    f.close();
    f.end();
}

struct Fixed {
    bits: u32,
    k: u32,
    hi: u32,
    lo: u32,
    n: u32,
    a: u32,
    b: u32,
    p5: u32,
    p10: u32,
    w: u32,
    v: u32,
    t: u32,
    neg: u32,
    j: u32,
    s: u32,
    len: u32,
    out: u32,
    p: u32,
    c: u32,
    r: u32,
    ilen: u32,
    ax: u32,
    fr: u32,
    nhi: u32,
    p5b: u32,
    p10b: u32,
    zero: u32,
    cur: u32,
    q: u32,
    plo: u32,
    phi: u32,
    rc: u32,
}

const FIXED: Fixed = Fixed {
    bits: 2,
    k: 3,
    hi: 4,
    lo: 5,
    n: 6,
    a: 7,
    b: 8,
    p5: 9,
    p10: 10,
    w: 11,
    v: 12,
    t: 13,
    neg: 23,
    j: 24,
    s: 25,
    len: 26,
    out: 27,
    p: 28,
    c: 29,
    r: 30,
    ilen: 31,
    ax: 32,
    fr: 33,
    nhi: 34,
    p5b: 35,
    p10b: 36,
    zero: 37,
    cur: 38,
    q: 39,
    plo: 40,
    phi: 41,
    rc: 42,
};

fn whole(f: &mut B, l: &Fixed) {
    f.g(l.ax).i(I::I64ReinterpretF64).s(l.bits);
    f.g(l.bits)
        .k64(MANT)
        .i(I::I64And)
        .k64(1 << 52)
        .i(I::I64Or)
        .s(l.k);
    f.g(l.bits)
        .k64(52)
        .i(I::I64ShrU)
        .k64(1075)
        .i(I::I64Sub)
        .s(l.w);
    f.g(l.k)
        .k64(BILLION)
        .i(I::I64DivU)
        .g(l.w)
        .i(I::I64Shl)
        .s(l.a);
    f.g(l.k)
        .k64(BILLION)
        .i(I::I64RemU)
        .g(l.w)
        .i(I::I64Shl)
        .s(l.b);
    f.g(l.a)
        .g(l.b)
        .k64(BILLION)
        .i(I::I64DivU)
        .i(I::I64Add)
        .s(l.a);
    f.g(l.b).k64(BILLION).i(I::I64RemU).s(l.b);
}

fn write(f: &mut B, fb: u32, l: &Fixed) {
    f.g(l.a).i(I::I64Eqz).when();
    f.g(l.b).s(l.v);
    count(f, l.v, l.w, l.c);
    f.g(l.c).s(l.ilen);
    f.i(I::Else);
    f.g(l.a).s(l.v);
    count(f, l.v, l.w, l.c);
    f.g(l.c).k(9).i(I::I32Add).s(l.ilen);
    f.end();
    f.g(l.neg).g(l.ilen).i(I::I32Add);
    f.g(1).k(1).i(I::I32Add).k(0).g(1).i(I::Select);
    f.i(I::I32Add).s(l.len);
    f.g(l.len)
        .k(STR_HEAD)
        .i(I::I32Add)
        .k(TID_RAW)
        .call(fb, F_ALLOC)
        .s(l.out);
    f.g(l.out).g(l.len).i(I::I32Store(ma(0, 2)));
    f.g(l.out).g(l.len).i(I::I32Store(ma(4, 2)));
    f.g(l.out)
        .k(STR_HEAD)
        .i(I::I32Add)
        .g(l.len)
        .i(I::I32Add)
        .s(l.p);
    digits(f, l);
    f.g(1).when();
    store_char(f, l.p, b'.');
    f.end();
    f.g(l.a).i(I::I64Eqz).when();
    f.g(l.b).s(l.v).g(l.ilen).s(l.c);
    put(f, l.p, l.v, l.c);
    f.i(I::Else);
    f.g(l.b).s(l.v).k(9).s(l.c);
    put(f, l.p, l.v, l.c);
    f.g(l.a).s(l.v).g(l.ilen).k(9).i(I::I32Sub).s(l.c);
    put(f, l.p, l.v, l.c);
    f.end();
    f.g(l.neg).when();
    store_char(f, l.p, b'-');
    f.end();
    f.g(l.out);
}

fn to_fixed(fb: u32) -> WFunction {
    let l = &FIXED;
    let mut f = B::default();
    f.g(0)
        .i(I::F64Abs)
        .i(I::F64Const(1e21.into()))
        .i(I::F64Lt)
        .i(I::I32Eqz);
    f.when().g(0).k(0).call(fb, F_FTOS).i(I::Return).end();
    f.g(0).i(I::F64Const(0.0.into())).i(I::F64Lt).s(l.neg);
    f.g(0).i(I::F64Abs).s(l.ax);
    f.k64(0).s(l.n).k64(0).s(l.nhi);
    f.g(l.ax)
        .i(I::F64Const((EXACT as f64).into()))
        .i(I::F64Ge)
        .when();
    whole(&mut f, l);
    f.i(I::Else);
    f.g(l.ax)
        .i(I::I64TruncF64U)
        .t(l.v)
        .k64(BILLION)
        .i(I::I64DivU)
        .s(l.a);
    f.g(l.v).k64(BILLION).i(I::I64RemU).s(l.b);
    f.g(l.ax).g(l.v).i(I::F64ConvertI64U).i(I::F64Sub).s(l.fr);
    f.g(l.fr).i(I::F64Const(0.0.into())).i(I::F64Ne).when();
    fraction(&mut f, l);
    f.end().end();
    write(&mut f, fb, l);
    f.done(&[
        (21, ValType::I64),
        (9, ValType::I32),
        (2, ValType::F64),
        (8, ValType::I64),
        (1, ValType::I32),
    ])
}

fn null_i64(f: &mut B) {
    f.k64(0).k(0).i(I::Return);
}

fn parse_int() -> WFunction {
    let (s, i, len, c, neg, v, lim, d) = (0, 1, 2, 3, 4, 5, 6, 7);
    let mut f = B::default();
    f.len(s).t(len).i(I::I32Eqz).when();
    null_i64(&mut f);
    f.end();
    f.byte(s, i).s(c);
    f.g(c).k(i32::from(b'-')).i(I::I32Eq).s(neg);
    f.g(neg)
        .g(c)
        .k(i32::from(b'+'))
        .i(I::I32Eq)
        .i(I::I32Or)
        .s(i);
    f.g(i).g(len).i(I::I32Eq).when();
    null_i64(&mut f);
    f.end();
    f.k64(i64::MAX)
        .g(neg)
        .i(I::I64ExtendI32U)
        .i(I::I64Add)
        .s(lim);
    f.open();
    f.g(i).g(len).i(I::I32GeU).i(I::BrIf(1));
    f.byte(s, i)
        .k(i32::from(b'0'))
        .i(I::I32Sub)
        .t(c)
        .k(10)
        .i(I::I32GeU)
        .when();
    null_i64(&mut f);
    f.end();
    f.g(c).i(I::I64ExtendI32U).s(d);
    f.g(v)
        .g(lim)
        .g(d)
        .i(I::I64Sub)
        .k64(10)
        .i(I::I64DivU)
        .i(I::I64GtU)
        .when();
    null_i64(&mut f);
    f.end();
    f.g(v).k64(10).i(I::I64Mul).g(d).i(I::I64Add).s(v);
    f.add1(i);
    f.close();
    f.k64(0).g(v).i(I::I64Sub).g(v).g(neg).i(I::Select).k(1);
    f.done(&[(4, ValType::I32), (3, ValType::I64)])
}

struct Num {
    s: u32,
    i: u32,
    len: u32,
    c: u32,
    neg: u32,
    nd: u32,
    pend: u32,
    fd: u32,
    ex: u32,
    eneg: u32,
    e: u32,
    w: u32,
    p: u32,
}

const NUM: Num = Num {
    s: 0,
    i: 1,
    len: 2,
    c: 3,
    neg: 4,
    nd: 5,
    pend: 6,
    fd: 7,
    ex: 8,
    eneg: 9,
    e: 10,
    w: 11,
    p: 12,
};

fn null_f64(f: &mut B) {
    f.i(I::F64Const(0.0.into())).k(0).i(I::Return);
}

fn grow(f: &mut B, w: u32) {
    f.g(w).k64(EXACT / 10).i(I::I64GtU).when();
    null_f64(f);
    f.end();
    f.g(w).k64(10).i(I::I64Mul).s(w);
}

fn mantissa(f: &mut B, l: &Num, frac: bool) {
    f.open();
    f.g(l.i).g(l.len).i(I::I32GeU).i(I::BrIf(1));
    f.byte(l.s, l.i)
        .k(i32::from(b'0'))
        .i(I::I32Sub)
        .t(l.c)
        .k(10)
        .i(I::I32GeU)
        .i(I::BrIf(1));
    f.add1(l.nd).add1(l.i);
    if frac {
        f.add1(l.fd);
    }
    f.g(l.c).i(I::I32Eqz).when();
    f.g(l.w).i(I::I64Eqz).i(I::I32Eqz).when().add1(l.pend).end();
    f.i(I::Else);
    f.add1(l.pend);
    f.open();
    f.g(l.pend).i(I::I32Eqz).i(I::BrIf(1));
    grow(f, l.w);
    f.g(l.pend).k(1).i(I::I32Sub).s(l.pend);
    f.close();
    f.g(l.w)
        .g(l.c)
        .i(I::I64ExtendI32U)
        .i(I::I64Add)
        .t(l.w)
        .k64(EXACT)
        .i(I::I64GtU)
        .when();
    null_f64(f);
    f.end();
    f.end();
    f.close();
}

fn at_is(f: &mut B, l: &Num, ch: u8) {
    f.g(l.i).g(l.len).i(I::I32LtU).when();
    f.byte(l.s, l.i).k(i32::from(ch)).i(I::I32Eq).s(l.c);
    f.i(I::Else).k(0).s(l.c).end();
}

fn exponent(f: &mut B, l: &Num) {
    f.g(l.i).g(l.len).i(I::I32LtU).when();
    f.byte(l.s, l.i)
        .k(0x20)
        .i(I::I32Or)
        .k(i32::from(b'e'))
        .i(I::I32Eq)
        .when();
    f.add1(l.i);
    at_is(f, l, b'-');
    f.g(l.c).s(l.eneg);
    at_is(f, l, b'+');
    f.g(l.c).g(l.eneg).i(I::I32Or).g(l.i).i(I::I32Add).s(l.i);
    f.g(l.i).s(l.e);
    f.open();
    f.g(l.i).g(l.len).i(I::I32GeU).i(I::BrIf(1));
    f.byte(l.s, l.i)
        .k(i32::from(b'0'))
        .i(I::I32Sub)
        .t(l.c)
        .k(10)
        .i(I::I32GeU)
        .i(I::BrIf(1));
    f.g(l.ex).k(EXP_CAP).i(I::I32LtS).when();
    f.g(l.ex).k(10).i(I::I32Mul).g(l.c).i(I::I32Add).s(l.ex);
    f.end();
    f.add1(l.i);
    f.close();
    f.g(l.i).g(l.e).i(I::I32Eq).when();
    null_f64(f);
    f.end();
    f.end().end();
}

fn parse_num() -> WFunction {
    let l = &NUM;
    let mut f = B::default();
    f.len(l.s).t(l.len).i(I::I32Eqz).when();
    null_f64(&mut f);
    f.end();
    f.byte(l.s, l.i).s(l.c);
    f.g(l.c).k(i32::from(b'-')).i(I::I32Eq).s(l.neg);
    f.g(l.neg)
        .g(l.c)
        .k(i32::from(b'+'))
        .i(I::I32Eq)
        .i(I::I32Or)
        .s(l.i);
    mantissa(&mut f, l, false);
    at_is(&mut f, l, b'.');
    f.g(l.c).g(l.i).i(I::I32Add).s(l.i);
    mantissa(&mut f, l, true);
    f.g(l.nd).i(I::I32Eqz).when();
    null_f64(&mut f);
    f.end();
    exponent(&mut f, l);
    f.g(l.i).g(l.len).i(I::I32Ne).when();
    null_f64(&mut f);
    f.end();
    f.g(l.w).i(I::I64Eqz).when();
    f.i(I::F64Const((-0.0).into()))
        .i(I::F64Const(0.0.into()))
        .g(l.neg)
        .i(I::Select);
    f.k(1).i(I::Return).end();
    f.g(l.pend).g(l.fd).i(I::I32Sub);
    f.k(0).g(l.ex).i(I::I32Sub).g(l.ex).g(l.eneg).i(I::Select);
    f.i(I::I32Add).s(l.e);
    f.open();
    f.g(l.e).k(22).i(I::I32LeS).i(I::BrIf(1));
    grow(&mut f, l.w);
    f.g(l.e).k(1).i(I::I32Sub).s(l.e);
    f.close();
    f.g(l.e).k(-22).i(I::I32LtS).when();
    null_f64(&mut f);
    f.end();
    f.i(I::F64Const(1.0.into())).s(l.p);
    f.k(0)
        .g(l.e)
        .i(I::I32Sub)
        .g(l.e)
        .g(l.e)
        .k(0)
        .i(I::I32LtS)
        .i(I::Select)
        .s(l.c);
    f.open();
    f.g(l.c).i(I::I32Eqz).i(I::BrIf(1));
    f.g(l.p).i(I::F64Const(10.0.into())).i(I::F64Mul).s(l.p);
    f.g(l.c).k(1).i(I::I32Sub).s(l.c);
    f.close();
    f.g(l.e)
        .k(0)
        .i(I::I32LtS)
        .i(I::If(BlockType::Result(ValType::F64)));
    f.g(l.w).i(I::F64ConvertI64U).g(l.p).i(I::F64Div);
    f.i(I::Else);
    f.g(l.w).i(I::F64ConvertI64U).g(l.p).i(I::F64Mul);
    f.end().s(l.p);
    f.g(l.p).i(I::F64Neg).g(l.p).g(l.neg).i(I::Select);
    f.k(1);
    f.done(&[(10, ValType::I32), (1, ValType::I64), (1, ValType::F64)])
}

pub(crate) fn bodies(fb: u32, used: bool) -> Vec<WFunction> {
    if !used {
        return (0..3)
            .map(|_| {
                let mut f = WFunction::new([]);
                f.instruction(&I::Unreachable);
                f.instruction(&I::End);
                f
            })
            .collect();
    }
    vec![to_fixed(fb), parse_int(), parse_num()]
}

pub(crate) fn types() -> Vec<(Vec<ValType>, Vec<ValType>)> {
    use ValType::{F64, I32, I64};
    vec![
        (vec![F64, I32], vec![I32]),
        (vec![I32], vec![I64, I32]),
        (vec![I32], vec![F64, I32]),
    ]
}
