use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::layout::{F_SBYTE, F_SLEN, F_SSUB, ma};
use crate::strops::{B, i32s};

pub(crate) fn char_at(fb: u32) -> WFunction {
    let (s, k, at, b) = (0, 1, 2, 3);
    let mut f = B::default();
    f.g(k).g(s).call(fb, F_SLEN).i(I::I64GeU).when();
    f.k(0).i(I::Return).end();
    f.g(s).g(k).i(I::I32WrapI64).call(fb, F_SBYTE);
    f.whole_at(at);
    f.byte(s, at).t(b).k(0xf0).i(I::I32GeU).trap_if();
    f.g(s).g(at).g(at).char_len(b).i(I::I32Add);
    f.call(fb, F_SSUB);
    f.done(&i32s(2))
}

pub(crate) fn from_code(fb: u32) -> WFunction {
    let (code, c, n, p, w, i) = (0, 1, 2, 3, 4, 5);
    let store = || I::I32Store8(ma(0, 0));
    let mut f = B::default();
    f.g(code).k64(0x10_ffff).i(I::I64GtU).trap_if();
    f.g(code).i(I::I32WrapI64).t(c);
    f.k(11).i(I::I32ShrU).k(0x1b).i(I::I32Eq).trap_if();
    f.k(1);
    for more in [0x80, 0x800, 0x1_0000] {
        f.g(c).k(more).i(I::I32GeU).i(I::I32Add);
    }
    f.s(n);
    f.alloc_str(fb, n, p, w);
    f.g(p).g(n).k(4).i(I::I32Eq).k(1).i(I::I32Add);
    f.i(I::I32Store(ma(4, 2)));
    f.g(n).k(1).i(I::I32Eq).when();
    f.g(w).g(c).i(store()).g(p).i(I::Return).end();
    f.g(n).k(1).i(I::I32Sub).s(i);
    f.open();
    f.g(i).i(I::I32Eqz).i(I::BrIf(1));
    f.g(w).g(i).i(I::I32Add);
    f.g(c).k(0x3f).i(I::I32And).k(0x80).i(I::I32Or).i(store());
    f.g(c).k(6).i(I::I32ShrU).s(c);
    f.g(i).k(1).i(I::I32Sub).s(i).close();
    f.g(w);
    f.k(0xf00).g(n).i(I::I32ShrU).k(0xff).i(I::I32And);
    f.g(c).i(I::I32Or).i(store());
    f.g(p);
    f.done(&[(5, ValType::I32)])
}
