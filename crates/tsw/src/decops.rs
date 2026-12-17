use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::layout::{
    F_ALLOC, F_DPACK, F_DROUND, F_DSIGN, F_WADD, F_WADDK, F_WCMP, F_WDIV, F_WMUL, F_WPOW, F_WSET,
    F_WSUB, F_WTOP, STR_HEAD, TID_RAW, ma,
};
use crate::strops::B;

pub(crate) const DEC_SIZE: i32 = 16;
pub(crate) const DEC_FLAGS: u32 = 12;
pub(crate) const MAX_SCALE: i32 = 28;
pub(crate) const SCRATCH: usize = 32 * 8 + 64 + 16;
const ZERO: i32 = 32 * 8 + 64;
const W: i32 = 32;

fn buf(s: i32, n: i32) -> i32 {
    s + W * n
}

fn ld(f: &mut B, p: u32, off: u32) {
    f.g(p).i(I::I64Load32U(ma(off, 2)));
}

fn copy_buf(f: &mut B, dst: i32, src: i32) {
    f.k(dst).k(src).k(W).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
}

fn clear_buf(f: &mut B, p: i32) {
    f.k(p).k(0).k(W).i(I::MemoryFill(0));
}

fn scale_of(f: &mut B, d: u32) {
    f.g(d).i(I::I32Load(ma(DEC_FLAGS, 2))).k(255).i(I::I32And);
}

fn sign_of(f: &mut B, d: u32) {
    f.g(d).i(I::I32Load(ma(DEC_FLAGS, 2))).k(31).i(I::I32ShrU);
}

fn mag_zero(f: &mut B, d: u32) {
    f.g(d)
        .i(I::I32Load(ma(0, 2)))
        .g(d)
        .i(I::I32Load(ma(4, 2)))
        .i(I::I32Or)
        .g(d)
        .i(I::I32Load(ma(8, 2)))
        .i(I::I32Or)
        .i(I::I32Eqz);
}

fn wmul() -> WFunction {
    let (p, k, a, end, c, t) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.g(p).s(a).g(p).k(W).i(I::I32Add).s(end);
    f.open();
    f.g(a).g(end).i(I::I32GeU).i(I::BrIf(1));
    ld(&mut f, a, 0);
    f.g(k).i(I::I64Mul).g(c).i(I::I64Add).s(t);
    f.g(a).g(t).i(I::I64Store32(ma(0, 2)));
    f.g(t).k64(32).i(I::I64ShrU).s(c);
    f.g(a).k(4).i(I::I32Add).s(a);
    f.close();
    f.g(c);
    f.done(&[(2, ValType::I32), (2, ValType::I64)])
}

fn wdiv() -> WFunction {
    let (p, k, a, r, t) = (0, 1, 2, 3, 4);
    let mut f = B::default();
    f.g(p).k(W - 4).i(I::I32Add).s(a);
    f.open();
    f.g(r).k64(32).i(I::I64Shl);
    ld(&mut f, a, 0);
    f.i(I::I64Or).s(t);
    f.g(a).g(t).g(k).i(I::I64DivU).i(I::I64Store32(ma(0, 2)));
    f.g(t).g(k).i(I::I64RemU).s(r);
    f.g(a).g(p).i(I::I32Eq).i(I::BrIf(1));
    f.g(a).k(4).i(I::I32Sub).s(a);
    f.close();
    f.g(r);
    f.done(&[(1, ValType::I32), (2, ValType::I64)])
}

fn wadd_sub(add: bool) -> WFunction {
    let (p, q, i, c, t) = (0, 1, 2, 3, 4);
    let mut f = B::default();
    f.open();
    f.g(i).k(W).i(I::I32GeU).i(I::BrIf(1));
    f.g(p).g(i).i(I::I32Add).i(I::I64Load32U(ma(0, 2)));
    f.g(q).g(i).i(I::I32Add).i(I::I64Load32U(ma(0, 2)));
    if add {
        f.i(I::I64Add).g(c).i(I::I64Add).s(t);
    } else {
        f.i(I::I64Sub).g(c).i(I::I64Sub).s(t);
    }
    f.g(p).g(i).i(I::I32Add).g(t).i(I::I64Store32(ma(0, 2)));
    f.g(t);
    if add {
        f.k64(32);
    } else {
        f.k64(63);
    }
    f.i(I::I64ShrU).s(c);
    f.g(i).k(4).i(I::I32Add).s(i);
    f.close();
    f.done(&[(1, ValType::I32), (2, ValType::I64)])
}

fn wcmp() -> WFunction {
    let (p, q, i, x, y) = (0, 1, 2, 3, 4);
    let mut f = B::default();
    f.k(W - 4).s(i);
    f.open();
    f.g(p).g(i).i(I::I32Add).i(I::I64Load32U(ma(0, 2))).s(x);
    f.g(q).g(i).i(I::I32Add).i(I::I64Load32U(ma(0, 2))).s(y);
    f.g(x).g(y).i(I::I64Ne).when();
    f.k(1)
        .k(-1)
        .g(x)
        .g(y)
        .i(I::I64GtU)
        .i(I::Select)
        .i(I::Return);
    f.end();
    f.g(i).i(I::I32Eqz).i(I::BrIf(1));
    f.g(i).k(4).i(I::I32Sub).s(i);
    f.close();
    f.k(0);
    f.done(&[(1, ValType::I32), (2, ValType::I64)])
}

fn wtop() -> WFunction {
    let (p, i) = (0, 1);
    let mut f = B::default();
    f.k(W / 4).s(i);
    f.open();
    f.g(i).i(I::I32Eqz).i(I::BrIf(1));
    f.g(p).g(i).k(2).i(I::I32Shl).i(I::I32Add).k(4).i(I::I32Sub);
    f.i(I::I32Load(ma(0, 2))).i(I::BrIf(1));
    f.g(i).k(1).i(I::I32Sub).s(i);
    f.close();
    f.g(i);
    f.done(&[(1, ValType::I32)])
}

fn wset() -> WFunction {
    let (p, d) = (0, 1);
    let mut f = B::default();
    f.g(p).k(0).k(W).i(I::MemoryFill(0));
    f.g(p).g(d).k(12).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.done(&[])
}

fn wpow(fb: u32) -> WFunction {
    let (p, n) = (0, 1);
    let mut f = B::default();
    f.open();
    f.g(n).k(0).i(I::I32LeS).i(I::BrIf(1));
    f.g(n).k(9).i(I::I32GeS);
    f.i(I::If(BlockType::Empty));
    f.g(p).k64(1_000_000_000).call(fb, F_WMUL).i(I::Drop);
    f.g(n).k(9).i(I::I32Sub).s(n);
    f.i(I::Else);
    f.g(p).k64(10).call(fb, F_WMUL).i(I::Drop);
    f.g(n).k(1).i(I::I32Sub).s(n);
    f.end();
    f.close();
    f.done(&[])
}

fn waddk() -> WFunction {
    let (p, k, i, t) = (0, 1, 2, 3);
    let mut f = B::default();
    f.open();
    f.g(k).i(I::I64Eqz).i(I::BrIf(1));
    f.g(i).k(W).i(I::I32GeU).i(I::BrIf(1));
    f.g(p).g(i).i(I::I32Add).i(I::I64Load32U(ma(0, 2)));
    f.g(k).i(I::I64Add).s(t);
    f.g(p).g(i).i(I::I32Add).g(t).i(I::I64Store32(ma(0, 2)));
    f.g(t).k64(32).i(I::I64ShrU).s(k);
    f.g(i).k(4).i(I::I32Add).s(i);
    f.close();
    f.done(&[(1, ValType::I32), (1, ValType::I64)])
}

fn dpack(fb: u32, s: i32) -> WFunction {
    let (p, neg, sc, d) = (0, 1, 2, 3);
    let t = buf(s, 5);
    let mut f = B::default();
    f.open();
    f.g(sc).i(I::I32Eqz).i(I::BrIf(1));
    f.g(p).call(fb, F_WTOP).k(3).i(I::I32GtU);
    f.g(sc)
        .k(MAX_SCALE)
        .i(I::I32GtS)
        .i(I::I32Or)
        .i(I::I32Eqz)
        .i(I::BrIf(1));
    f.k(t).g(p).k(W).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.k(t)
        .k64(10)
        .call(fb, F_WDIV)
        .i(I::I64Eqz)
        .i(I::I32Eqz)
        .i(I::BrIf(1));
    f.g(p).k(t).k(W).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.g(sc).k(1).i(I::I32Sub).s(sc);
    f.close();
    f.g(p).call(fb, F_WTOP).k(3).i(I::I32GtU).trap_if();
    f.g(sc).k(MAX_SCALE).i(I::I32GtS).trap_if();
    f.k(DEC_SIZE).k(TID_RAW).call(fb, F_ALLOC).s(d);
    f.g(d).g(p).k(12).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.g(d).g(sc);
    f.g(neg).g(p).call(fb, F_WTOP).k(0).i(I::I32Ne).i(I::I32And);
    f.k(31).i(I::I32Shl).i(I::I32Or);
    f.i(I::I32Store(ma(DEC_FLAGS, 2)));
    f.g(d);
    f.done(&[(1, ValType::I32)])
}

fn aligned(f: &mut B, fb: u32, s: i32, a: u32, b: u32, sc: u32) {
    scale_of(f, a);
    scale_of(f, b);
    scale_of(f, a);
    scale_of(f, b);
    f.i(I::I32GtU).i(I::Select).s(sc);
    f.k(buf(s, 0)).g(a).call(fb, F_WSET);
    f.k(buf(s, 0)).g(sc);
    scale_of(f, a);
    f.i(I::I32Sub).call(fb, F_WPOW);
    f.k(buf(s, 1)).g(b).call(fb, F_WSET);
    f.k(buf(s, 1)).g(sc);
    scale_of(f, b);
    f.i(I::I32Sub).call(fb, F_WPOW);
}

fn dadd(fb: u32, s: i32) -> WFunction {
    let (a, b, negb, sc, na, nb) = (0, 1, 2, 3, 4, 5);
    let (w0, w1) = (buf(s, 0), buf(s, 1));
    let mut f = B::default();
    mag_zero(&mut f, a);
    f.when()
        .g(negb)
        .when()
        .g(b)
        .k(0)
        .call(fb, F_DSIGN)
        .i(I::Return)
        .end();
    f.g(b).i(I::Return).end();
    mag_zero(&mut f, b);
    f.ret_if(a);
    aligned(&mut f, fb, s, a, b, sc);
    sign_of(&mut f, a);
    f.s(na);
    sign_of(&mut f, b);
    f.g(negb).i(I::I32Xor).s(nb);
    f.g(na).g(nb).i(I::I32Eq).when();
    f.k(w0).k(w1).call(fb, F_WADD);
    f.k(w0).g(na).g(sc).call(fb, F_DPACK).i(I::Return);
    f.end();
    f.k(w0).k(w1).call(fb, F_WCMP).k(0).i(I::I32GeS).when();
    f.k(w0).k(w1).call(fb, F_WSUB);
    f.k(w0).g(na).g(sc).call(fb, F_DPACK).i(I::Return);
    f.end();
    f.k(w1).k(w0).call(fb, F_WSUB);
    f.k(w1).g(nb).g(sc).call(fb, F_DPACK);
    f.done(&[(3, ValType::I32)])
}

fn dmul(fb: u32, s: i32) -> WFunction {
    let (a, b, i, j, x, c, t, q) = (0, 1, 2, 3, 4, 5, 6, 7);
    let w = buf(s, 2);
    let mut f = B::default();
    mag_zero(&mut f, a);
    mag_zero(&mut f, b);
    f.i(I::I32Or).when().k(s + ZERO).i(I::Return).end();
    clear_buf(&mut f, w);
    f.open();
    f.g(i).k(12).i(I::I32GeU).i(I::BrIf(1));
    f.g(a).g(i).i(I::I32Add).i(I::I64Load32U(ma(0, 2))).s(x);
    f.k64(0).s(c).k(0).s(j);
    f.open();
    f.g(j).k(12).i(I::I32GeU).i(I::BrIf(1));
    f.k(w).g(i).i(I::I32Add).g(j).i(I::I32Add).s(q);
    f.g(x);
    f.g(b).g(j).i(I::I32Add).i(I::I64Load32U(ma(0, 2)));
    f.i(I::I64Mul);
    ld(&mut f, q, 0);
    f.i(I::I64Add).g(c).i(I::I64Add).s(t);
    f.g(q).g(t).i(I::I64Store32(ma(0, 2)));
    f.g(t).k64(32).i(I::I64ShrU).s(c);
    f.g(j).k(4).i(I::I32Add).s(j);
    f.close();
    f.k(w).g(i).i(I::I32Add).g(c).i(I::I64Store32(ma(12, 2)));
    f.g(i).k(4).i(I::I32Add).s(i);
    f.close();
    f.k(w);
    sign_of(&mut f, a);
    sign_of(&mut f, b);
    f.i(I::I32Xor);
    scale_of(&mut f, a);
    scale_of(&mut f, b);
    f.i(I::I32Add).call(fb, F_DPACK);
    f.done(&[(2, ValType::I32), (3, ValType::I64), (1, ValType::I32)])
}

fn dcmp(fb: u32, s: i32) -> WFunction {
    let (a, b, sc, na, c) = (0, 1, 2, 3, 4);
    let mut f = B::default();
    sign_of(&mut f, a);
    f.s(na);
    sign_of(&mut f, b);
    f.g(na).i(I::I32Ne).when();
    f.k(-1).k(1).g(na).i(I::Select).i(I::Return);
    f.end();
    aligned(&mut f, fb, s, a, b, sc);
    f.k(buf(s, 0)).k(buf(s, 1)).call(fb, F_WCMP).s(c);
    f.k(0).g(c).i(I::I32Sub).g(c).g(na).i(I::Select);
    f.done(&[(3, ValType::I32)])
}

fn long_div(f: &mut B, fb: u32, i: u32, (n, d, q, r): (i32, i32, i32, i32)) {
    clear_buf(f, q);
    clear_buf(f, r);
    f.k(n).call(fb, F_WTOP).k(5).i(I::I32Shl).s(i);
    f.open();
    f.g(i).i(I::I32Eqz).i(I::BrIf(1));
    f.g(i).k(1).i(I::I32Sub).s(i);
    f.k(r).k64(2).call(fb, F_WMUL).i(I::Drop);
    f.k(q).k64(2).call(fb, F_WMUL).i(I::Drop);
    f.k(r).k(r).i(I::I32Load(ma(0, 2)));
    f.k(n)
        .g(i)
        .k(5)
        .i(I::I32ShrU)
        .k(2)
        .i(I::I32Shl)
        .i(I::I32Add);
    f.i(I::I32Load(ma(0, 2)))
        .g(i)
        .k(31)
        .i(I::I32And)
        .i(I::I32ShrU);
    f.k(1).i(I::I32And).i(I::I32Or).i(I::I32Store(ma(0, 2)));
    f.k(r).k(d).call(fb, F_WCMP).k(0).i(I::I32GeS).when();
    f.k(r).k(d).call(fb, F_WSUB);
    f.k(q)
        .k(q)
        .i(I::I32Load(ma(0, 2)))
        .k(1)
        .i(I::I32Or)
        .i(I::I32Store(ma(0, 2)));
    f.end();
    f.close();
}

fn fit(f: &mut B, fb: u32, (q, t): (i32, i32), (sc, p): (u32, u32)) {
    let cap = |f: &mut B| {
        f.k(MAX_SCALE).g(sc).i(I::I32Sub).k(9);
        f.k(9)
            .k(MAX_SCALE)
            .g(sc)
            .i(I::I32Sub)
            .i(I::I32GtS)
            .i(I::Select);
    };
    f.k(q).i(I::I32Load(ma(8, 2))).i(I::I32Eqz);
    f.i(I::If(BlockType::Empty));
    cap(f);
    f.s(p);
    f.i(I::Else);
    copy_buf(f, t, q);
    f.k(0).s(p);
    f.open();
    f.g(p);
    cap(f);
    f.i(I::I32GeS).i(I::BrIf(1));
    f.k(t).k64(10).call(fb, F_WMUL).i(I::Drop);
    f.k(t).call(fb, F_WTOP).k(3).i(I::I32GtU).i(I::BrIf(1));
    f.g(p).k(1).i(I::I32Add).s(p);
    f.close();
    f.end();
}

fn digits(f: &mut B, fb: u32, (q, d, r): (i32, i32, i32), (p, dg, k): (u32, u32, u32)) {
    f.k(0).s(k);
    f.open();
    f.g(k).g(p).i(I::I32GeS).i(I::BrIf(1));
    f.k(r).k64(10).call(fb, F_WMUL).i(I::Drop);
    f.k(0).s(dg);
    f.open();
    f.k(r).k(d).call(fb, F_WCMP).k(0).i(I::I32LtS).i(I::BrIf(1));
    f.k(r).k(d).call(fb, F_WSUB);
    f.g(dg).k(1).i(I::I32Add).s(dg);
    f.close();
    f.k(q).k64(10).call(fb, F_WMUL).i(I::Drop);
    f.k(q).g(dg).i(I::I64ExtendI32U).call(fb, F_WADDK);
    f.g(k).k(1).i(I::I32Add).s(k);
    f.close();
}

fn digits_small(f: &mut B, fb: u32, (q, r): (i32, i32), (p, k): (u32, u32), (dv, pw): (u32, u32)) {
    f.k64(1).s(pw).g(p).s(k);
    f.open();
    f.g(k).i(I::I32Eqz).i(I::BrIf(1));
    f.g(pw).k64(10).i(I::I64Mul).s(pw);
    f.g(k).k(1).i(I::I32Sub).s(k);
    f.close();
    f.k(q).g(pw).call(fb, F_WMUL).i(I::Drop);
    f.k(r).i(I::I64Load32U(ma(0, 2))).g(pw).i(I::I64Mul).s(pw);
    f.k(q).g(pw).g(dv).i(I::I64DivU).call(fb, F_WADDK);
    f.k(r).g(pw).g(dv).i(I::I64RemU).i(I::I64Store32(ma(0, 2)));
}

fn unscale(f: &mut B, fb: u32, (q, t): (i32, i32), sc: u32) {
    let low = |f: &mut B| {
        f.k(q).i(I::I32Load(ma(0, 2)));
    };
    let try_div = |f: &mut B, k: i32| {
        copy_buf(f, t, q);
        f.k(t)
            .k64(10i64.pow(k as u32))
            .call(fb, F_WDIV)
            .i(I::I64Eqz)
            .when();
        copy_buf(f, q, t);
        f.g(sc).k(k).i(I::I32Sub).s(sc);
        f.end();
    };
    f.open();
    low(f);
    f.g(sc).k(8).i(I::I32LtS).i(I::I32Or).i(I::BrIf(1));
    copy_buf(f, t, q);
    f.k(t)
        .k64(100_000_000)
        .call(fb, F_WDIV)
        .i(I::I64Eqz)
        .i(I::I32Eqz)
        .i(I::BrIf(1));
    copy_buf(f, q, t);
    f.g(sc).k(8).i(I::I32Sub).s(sc);
    f.close();
    for (k, mask) in [(4, 0xf), (2, 0x3), (1, 0x1)] {
        low(f);
        f.k(mask)
            .i(I::I32And)
            .i(I::I32Eqz)
            .g(sc)
            .k(k)
            .i(I::I32GeS)
            .i(I::I32And)
            .when();
        try_div(f, k);
        f.end();
    }
}

fn shrink(f: &mut B, fb: u32, q: i32, (sc, x, st): (u32, u32, u32)) {
    f.k(q).call(fb, F_WTOP).k(3).i(I::I32GtU).when();
    f.g(sc).k(1).i(I::I32Sub).s(sc);
    f.g(sc).k(0).i(I::I32LtS).trap_if();
    f.k(q).k64(10).call(fb, F_WDIV).i(I::I32WrapI64).s(x);
    f.g(x).k(5).i(I::I32GtU);
    f.g(x)
        .k(5)
        .i(I::I32Eq)
        .g(st)
        .k(q)
        .i(I::I32Load(ma(0, 2)))
        .k(1)
        .i(I::I32And)
        .i(I::I32Or);
    f.i(I::I32And).i(I::I32Or).when();
    f.k(q).k64(1).call(fb, F_WADDK);
    f.end();
    f.end();
}

fn first_div(
    f: &mut B,
    fb: u32,
    (n, d, q, r): (i32, i32, i32, i32),
    (i, small, dv): (u32, u32, u32),
) {
    f.k(d).call(fb, F_WTOP).k(1).i(I::I32LeU).s(small);
    f.k(d).i(I::I64Load32U(ma(0, 2))).s(dv);
    f.g(small).i(I::If(BlockType::Empty));
    copy_buf(f, q, n);
    clear_buf(f, r);
    f.k(r)
        .k(q)
        .g(dv)
        .call(fb, F_WDIV)
        .i(I::I64Store32(ma(0, 2)));
    f.i(I::Else);
    long_div(f, fb, i, (n, d, q, r));
    f.end();
}

fn ddiv(fb: u32, s: i32) -> WFunction {
    let (a, b, i, sc, p, dg, k, x, flag, st) = (0, 1, 2, 3, 4, 5, 6, 7, 8, 9);
    let (small, dv, pw) = (10, 11, 12);
    let (n, d, q, r) = (buf(s, 0), buf(s, 1), buf(s, 2), buf(s, 3));
    let t = buf(s, 4);
    let mut f = B::default();
    mag_zero(&mut f, b);
    f.trap_if();
    mag_zero(&mut f, a);
    f.when().k(s + ZERO).i(I::Return).end();
    f.k(n).g(a).call(fb, F_WSET);
    f.k(d).g(b).call(fb, F_WSET);
    first_div(&mut f, fb, (n, d, q, r), (i, small, dv));
    scale_of(&mut f, a);
    scale_of(&mut f, b);
    f.i(I::I32Sub).s(sc);
    f.i(I::Block(BlockType::Empty));
    f.open();
    f.k(r).call(fb, F_WTOP).i(I::I32Eqz).when();
    f.g(sc).k(0).i(I::I32GeS).i(I::BrIf(3));
    f.k(q)
        .k(0)
        .g(sc)
        .i(I::I32Sub)
        .k(9)
        .k(0)
        .g(sc)
        .i(I::I32Sub)
        .k(9)
        .i(I::I32LtS);
    f.i(I::Select).call(fb, F_WPOW);
    f.k(q).call(fb, F_WTOP).k(3).i(I::I32GtU).trap_if();
    f.g(sc)
        .k(9)
        .i(I::I32Add)
        .k(0)
        .g(sc)
        .k(-9)
        .i(I::I32LtS)
        .i(I::Select)
        .s(sc);
    f.i(I::Br(1));
    f.end();
    f.k(1).s(flag);
    f.g(sc).k(MAX_SCALE).i(I::I32Eq).i(I::BrIf(1));
    fit(&mut f, fb, (q, t), (sc, p));
    f.g(p).k(9).i(I::I32Ne);
    f.g(p).g(sc).i(I::I32Add).k(0).i(I::I32LtS);
    f.i(I::I32And).trap_if();
    f.g(p).i(I::I32Eqz).i(I::BrIf(1));
    f.g(small).i(I::If(BlockType::Empty));
    digits_small(&mut f, fb, (q, r), (p, k), (dv, pw));
    f.i(I::Else);
    digits(&mut f, fb, (q, d, r), (p, dg, k));
    f.end();
    f.g(sc).g(p).i(I::I32Add).s(sc);
    f.k(q).call(fb, F_WTOP).k(3).i(I::I32GtU).when();
    f.k(r).call(fb, F_WTOP).k(0).i(I::I32Ne).s(st);
    f.i(I::Br(3));
    f.end();
    f.i(I::Br(0));
    f.i(I::End);
    f.i(I::End);
    f.k(r).call(fb, F_WTOP).when();
    copy_buf(&mut f, t, r);
    f.k(t).k(t).call(fb, F_WADD);
    f.k(t).k(d).call(fb, F_WCMP).s(x);
    f.g(x).k(0).i(I::I32GtS);
    f.g(x)
        .i(I::I32Eqz)
        .k(q)
        .i(I::I32Load(ma(0, 2)))
        .k(1)
        .i(I::I32And)
        .i(I::I32And);
    f.i(I::I32Or).when();
    f.k(q).k64(1).call(fb, F_WADDK);
    f.k(1).s(st);
    f.end();
    f.end();
    f.i(I::End);
    shrink(&mut f, fb, q, (sc, x, st));
    f.g(flag).when();
    unscale(&mut f, fb, (q, t), sc);
    f.end();
    f.k(q);
    sign_of(&mut f, a);
    sign_of(&mut f, b);
    f.i(I::I32Xor).g(sc).call(fb, F_DPACK);
    f.done(&[(9, ValType::I32), (2, ValType::I64)])
}

fn dround(fb: u32, s: i32) -> WFunction {
    let (a, n, k, last, sticky, sa, c, pw) = (0, 1, 2, 3, 4, 5, 6, 7);
    let w = buf(s, 0);
    let mut f = B::default();
    f.g(n).k64(0).i(I::I64LtS).trap_if();
    scale_of(&mut f, a);
    f.s(sa);
    f.g(n).g(sa).i(I::I64ExtendI32U).i(I::I64GeS).ret_if(a);
    f.g(sa).g(n).i(I::I32WrapI64).i(I::I32Sub).s(k);
    f.k(w).g(a).call(fb, F_WSET);
    f.open();
    f.g(k).k(1).i(I::I32LeS).i(I::BrIf(1));
    f.g(k)
        .k(1)
        .i(I::I32Sub)
        .t(c)
        .k(9)
        .g(c)
        .k(9)
        .i(I::I32LtS)
        .i(I::Select)
        .s(c);
    f.g(k).g(c).i(I::I32Sub).s(k);
    f.k64(1).s(pw);
    f.open();
    f.g(c).i(I::I32Eqz).i(I::BrIf(1));
    f.g(pw).k64(10).i(I::I64Mul).s(pw);
    f.g(c).k(1).i(I::I32Sub).s(c);
    f.close();
    f.k(w).g(pw).call(fb, F_WDIV).i(I::I64Eqz).i(I::I32Eqz);
    f.g(sticky).i(I::I32Or).s(sticky);
    f.close();
    f.k(w).k64(10).call(fb, F_WDIV).i(I::I32WrapI64).s(last);
    f.g(last).k(5).i(I::I32GtU);
    f.g(last).k(5).i(I::I32Eq);
    f.g(sticky).k(0).i(I::I32Ne);
    f.k(w).i(I::I32Load(ma(0, 2))).k(1).i(I::I32And).i(I::I32Or);
    f.i(I::I32And).i(I::I32Or).when();
    f.k(w).k64(1).call(fb, F_WADDK);
    f.end();
    f.k(w);
    sign_of(&mut f, a);
    f.g(n).i(I::I32WrapI64).call(fb, F_DPACK);
    f.done(&[(5, ValType::I32), (1, ValType::I64)])
}

type Text = (u32, u32, u32, u32, u32, u32, u32);

fn dtos(fb: u32, s: i32) -> WFunction {
    let (a, k, sc, total, neg, len, p, o) = (0, 1, 2, 3, 4, 5, 6, 7);
    let mut f = B::default();
    f.k(buf(s, 0)).g(a).call(fb, F_WSET);
    scale_of(&mut f, a);
    f.s(sc);
    sign_of(&mut f, a);
    f.s(neg);
    text(&mut f, fb, s, (k, sc, total, neg, len, p, o));
    f.done(&[(7, ValType::I32)])
}

fn dfix(fb: u32, s: i32) -> WFunction {
    let (a, n, r) = (0, 1, 2);
    let (k, sc, total, neg, len, p, o) = (3, 4, 5, 6, 7, 8, 9);
    let mut f = B::default();
    f.g(a).g(n).call(fb, F_DROUND).s(r);
    f.k(buf(s, 0)).g(r).call(fb, F_WSET);
    f.g(n).i(I::I32WrapI64).s(sc);
    f.k(buf(s, 0)).g(sc);
    scale_of(&mut f, r);
    f.i(I::I32Sub).call(fb, F_WPOW);
    sign_of(&mut f, r);
    f.s(neg);
    text(&mut f, fb, s, (k, sc, total, neg, len, p, o));
    f.done(&[(8, ValType::I32)])
}

fn text(f: &mut B, fb: u32, s: i32, (k, sc, total, neg, len, p, o): Text) {
    let w = buf(s, 0);
    let dig = buf(s, 8);
    f.k(dig).k(i32::from(b'0')).k(64).i(I::MemoryFill(0));
    f.open();
    f.k(dig + 63).g(k).i(I::I32Sub);
    f.k(w)
        .k64(10)
        .call(fb, F_WDIV)
        .i(I::I32WrapI64)
        .k(i32::from(b'0'))
        .i(I::I32Add);
    f.i(I::I32Store8(ma(0, 0)));
    f.g(k).k(1).i(I::I32Add).s(k);
    f.k(w).call(fb, F_WTOP).i(I::I32Eqz).i(I::BrIf(1));
    f.close();
    f.g(k).g(sc).k(1).i(I::I32Add).t(total);
    f.g(k).g(total).i(I::I32GtU).i(I::Select).s(total);
    f.g(neg).g(total).i(I::I32Add);
    f.g(sc).k(0).i(I::I32Ne).i(I::I32Add).s(len);
    f.g(len)
        .k(STR_HEAD)
        .i(I::I32Add)
        .k(TID_RAW)
        .call(fb, F_ALLOC)
        .t(p);
    f.g(len).i(I::I32Store(ma(0, 2)));
    f.g(p).g(len).i(I::I32Store(ma(4, 2)));
    f.g(p).k(STR_HEAD).i(I::I32Add).s(o);
    f.g(neg).when();
    f.g(o).k(i32::from(b'-')).i(I::I32Store8(ma(0, 0)));
    f.g(o).k(1).i(I::I32Add).s(o);
    f.end();
    f.g(o)
        .k(dig + 64)
        .g(total)
        .i(I::I32Sub)
        .g(total)
        .g(sc)
        .i(I::I32Sub);
    f.i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.g(sc).when();
    f.g(o).g(total).i(I::I32Add).g(sc).i(I::I32Sub).s(o);
    f.g(o).k(i32::from(b'.')).i(I::I32Store8(ma(0, 0)));
    f.g(o)
        .k(1)
        .i(I::I32Add)
        .k(dig + 64)
        .g(sc)
        .i(I::I32Sub)
        .g(sc);
    f.i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.end();
    f.g(p);
}

fn is_digit(f: &mut B, c: u32) {
    f.g(c).k(i32::from(b'0')).i(I::I32Sub).k(10).i(I::I32LtU);
}

fn dparse(fb: u32, s: i32) -> WFunction {
    let (st, i, len, c, neg, ints, sc, fr) = (0, 1, 2, 3, 4, 5, 6, 7);
    let w = buf(s, 0);
    let mut f = B::default();
    let byte = |f: &mut B| {
        f.g(st)
            .g(i)
            .i(I::I32Add)
            .i(I::I32Load8U(ma(STR_HEAD as u32, 0)));
    };
    f.g(st).i(I::I32Load(ma(0, 2))).s(len);
    clear_buf(&mut f, w);
    f.g(len).when();
    byte(&mut f);
    f.k(i32::from(b'-')).i(I::I32Eq).s(neg);
    f.end();
    f.g(neg).s(i);
    for frac in [false, true] {
        f.open();
        f.g(i).g(len).i(I::I32GeU).i(I::BrIf(1));
        byte(&mut f);
        f.s(c);
        is_digit(&mut f, c);
        f.i(I::I32Eqz).i(I::BrIf(1));
        f.k(w).k64(10).call(fb, F_WMUL).i(I::Drop);
        f.k(w)
            .g(c)
            .k(i32::from(b'0'))
            .i(I::I32Sub)
            .i(I::I64ExtendI32U);
        f.call(fb, F_WADDK);
        f.k(w)
            .call(fb, F_WTOP)
            .k(3)
            .i(I::I32GtU)
            .when()
            .k(0)
            .i(I::Return)
            .end();
        let n = if frac { fr } else { ints };
        f.g(n).k(1).i(I::I32Add).s(n);
        f.g(i).k(1).i(I::I32Add).s(i);
        f.close();
        if !frac {
            f.g(ints).i(I::I32Eqz).when().k(0).i(I::Return).end();
            f.g(i).g(len).i(I::I32LtU).when();
            byte(&mut f);
            f.k(i32::from(b'.'))
                .i(I::I32Ne)
                .when()
                .k(0)
                .i(I::Return)
                .end();
            f.g(i).k(1).i(I::I32Add).s(i);
            f.k(1).s(sc);
            f.end();
        }
    }
    f.g(i).g(len).i(I::I32Ne).when().k(0).i(I::Return).end();
    f.g(sc)
        .g(fr)
        .i(I::I32Eqz)
        .i(I::I32And)
        .when()
        .k(0)
        .i(I::Return)
        .end();
    f.g(fr)
        .k(MAX_SCALE)
        .i(I::I32GtU)
        .when()
        .k(0)
        .i(I::Return)
        .end();
    f.k(w).g(neg).g(fr).call(fb, F_DPACK);
    f.done(&[(7, ValType::I32)])
}

fn dfrom(fb: u32) -> WFunction {
    let (n, m, d) = (0, 1, 2);
    let mut f = B::default();
    f.k64(0)
        .g(n)
        .i(I::I64Sub)
        .g(n)
        .g(n)
        .k64(0)
        .i(I::I64LtS)
        .i(I::Select)
        .s(m);
    f.k(DEC_SIZE).k(TID_RAW).call(fb, F_ALLOC).s(d);
    f.g(d).g(m).i(I::I64Store(ma(0, 3)));
    f.g(d).k(0).i(I::I32Store(ma(8, 2)));
    f.g(d)
        .g(n)
        .k64(0)
        .i(I::I64LtS)
        .k(31)
        .i(I::I32Shl)
        .i(I::I32Store(ma(DEC_FLAGS, 2)));
    f.g(d);
    f.done(&[(1, ValType::I64), (1, ValType::I32)])
}

fn dsign(fb: u32) -> WFunction {
    let (a, abs, d, fl) = (0, 1, 2, 3);
    let mut f = B::default();
    f.g(a).i(I::I32Load(ma(DEC_FLAGS, 2))).s(fl);
    mag_zero(&mut f, a);
    f.ret_if(a);
    f.g(abs)
        .g(fl)
        .k(31)
        .i(I::I32ShrU)
        .i(I::I32Eqz)
        .i(I::I32And)
        .ret_if(a);
    f.k(DEC_SIZE).k(TID_RAW).call(fb, F_ALLOC).s(d);
    f.g(d).g(a).k(12).i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.g(d)
        .g(fl)
        .k(i32::MIN)
        .i(I::I32Xor)
        .i(I::I32Store(ma(DEC_FLAGS, 2)));
    f.g(d);
    f.done(&[(2, ValType::I32)])
}

fn stub() -> WFunction {
    let mut f = WFunction::new([]);
    f.instruction(&I::Unreachable);
    f.instruction(&I::End);
    f
}

pub(crate) fn bodies(fb: u32, scratch: Option<i32>) -> Vec<WFunction> {
    let Some(s) = scratch else {
        return (0..20).map(|_| stub()).collect();
    };
    vec![
        wmul(),
        wdiv(),
        wadd_sub(true),
        wadd_sub(false),
        wcmp(),
        wtop(),
        wset(),
        wpow(fb),
        waddk(),
        dpack(fb, s),
        dadd(fb, s),
        dmul(fb, s),
        ddiv(fb, s),
        dcmp(fb, s),
        dround(fb, s),
        dtos(fb, s),
        dparse(fb, s),
        dfrom(fb),
        dsign(fb),
        dfix(fb, s),
    ]
}

pub(crate) fn types() -> Vec<(Vec<ValType>, Vec<ValType>)> {
    use ValType::{I32, I64};
    vec![
        (vec![I32, I64], vec![I64]),
        (vec![I32, I64], vec![I64]),
        (vec![I32, I32], vec![]),
        (vec![I32, I32], vec![]),
        (vec![I32, I32], vec![I32]),
        (vec![I32], vec![I32]),
        (vec![I32, I32], vec![]),
        (vec![I32, I32], vec![]),
        (vec![I32, I64], vec![]),
        (vec![I32, I32, I32], vec![I32]),
        (vec![I32, I32, I32], vec![I32]),
        (vec![I32, I32], vec![I32]),
        (vec![I32, I32], vec![I32]),
        (vec![I32, I32], vec![I32]),
        (vec![I32, I64], vec![I32]),
        (vec![I32], vec![I32]),
        (vec![I32], vec![I32]),
        (vec![I64], vec![I32]),
        (vec![I32, I32], vec![I32]),
        (vec![I32, I64], vec![I32]),
    ]
}

pub(crate) fn parse(s: &str) -> Option<[u8; 16]> {
    let (neg, body) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let (int, frac) = match body.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (body, None),
    };
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
    if !digits(int) || frac.is_some_and(|f| !digits(f)) {
        return None;
    }
    let frac = frac.unwrap_or("");
    if frac.len() > MAX_SCALE as usize {
        return None;
    }
    let mut m: u128 = 0;
    for c in int.bytes().chain(frac.bytes()) {
        m = m * 10 + u128::from(c - b'0');
        if m >> 96 != 0 {
            return None;
        }
    }
    let flags = frac.len() as u32 | (u32::from(neg && m != 0) << 31);
    let mut out = [0u8; 16];
    out[..12].copy_from_slice(&m.to_le_bytes()[..12]);
    out[12..].copy_from_slice(&flags.to_le_bytes());
    Some(out)
}
