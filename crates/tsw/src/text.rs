use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::layout::{F_ALLOC, F_MP5, F_MULSHIFT, MAX_UNITS, STR_HEAD, TID_RAW, ma};

pub(crate) const INV_ROWS: usize = 342;
pub(crate) const POW_ROWS: usize = 326;
const BITS: u32 = 125;
const TEXT_CAP: i32 = 26;

pub(crate) struct Words {
    pub(crate) nan: i32,
    pub(crate) inf: i32,
    pub(crate) neg_inf: i32,
    pub(crate) zero: i32,
    pub(crate) inv: i32,
    pub(crate) pow: i32,
}

fn body(locals: &[(u32, ValType)], code: &[I<'static>]) -> WFunction {
    let mut f = WFunction::new(locals.iter().copied());
    for i in code {
        f.instruction(i);
    }
    f
}

fn copy() -> I<'static> {
    I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    }
}

pub(crate) fn concat(fb: u32) -> WFunction {
    body(
        &[(3, ValType::I32)],
        &[
            I::LocalGet(0),
            I::I32Load(ma(0, 2)),
            I::LocalTee(2),
            I::I32Eqz,
            I::If(BlockType::Empty),
            I::LocalGet(1),
            I::Return,
            I::End,
            I::LocalGet(1),
            I::I32Load(ma(0, 2)),
            I::LocalTee(3),
            I::I32Eqz,
            I::If(BlockType::Empty),
            I::LocalGet(0),
            I::Return,
            I::End,
            I::LocalGet(0),
            I::I32Load(ma(4, 2)),
            I::LocalGet(1),
            I::I32Load(ma(4, 2)),
            I::I32Add,
            I::I32Const(MAX_UNITS),
            I::I32GtU,
            I::If(BlockType::Empty),
            I::Unreachable,
            I::End,
            I::LocalGet(2),
            I::LocalGet(3),
            I::I32Add,
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::I32Const(TID_RAW),
            I::Call(fb + F_ALLOC),
            I::LocalTee(4),
            I::LocalGet(2),
            I::LocalGet(3),
            I::I32Add,
            I::I32Store(ma(0, 2)),
            I::LocalGet(4),
            I::LocalGet(0),
            I::I32Load(ma(4, 2)),
            I::LocalGet(1),
            I::I32Load(ma(4, 2)),
            I::I32Add,
            I::I32Store(ma(4, 2)),
            I::LocalGet(4),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalGet(0),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalGet(2),
            copy(),
            I::LocalGet(4),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalGet(2),
            I::I32Add,
            I::LocalGet(1),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalGet(3),
            copy(),
            I::LocalGet(4),
            I::End,
        ],
    )
}

pub(crate) fn streq() -> WFunction {
    body(
        &[(2, ValType::I32)],
        &[
            I::LocalGet(0),
            I::LocalGet(1),
            I::I32Eq,
            I::If(BlockType::Empty),
            I::I32Const(1),
            I::Return,
            I::End,
            I::LocalGet(0),
            I::I64Load(ma(0, 2)),
            I::LocalGet(1),
            I::I64Load(ma(0, 2)),
            I::I64Ne,
            I::If(BlockType::Empty),
            I::I32Const(0),
            I::Return,
            I::End,
            I::LocalGet(0),
            I::I32Load(ma(0, 2)),
            I::LocalSet(2),
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::LocalGet(2),
            I::I32GtU,
            I::BrIf(1),
            I::LocalGet(0),
            I::LocalGet(3),
            I::I32Add,
            I::I64Load(ma(8, 0)),
            I::LocalGet(1),
            I::LocalGet(3),
            I::I32Add,
            I::I64Load(ma(8, 0)),
            I::I64Ne,
            I::If(BlockType::Empty),
            I::I32Const(0),
            I::Return,
            I::End,
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::LocalSet(3),
            I::Br(0),
            I::End,
            I::End,
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(3),
            I::LocalGet(2),
            I::I32GeU,
            I::BrIf(1),
            I::LocalGet(0),
            I::LocalGet(3),
            I::I32Add,
            I::I32Load8U(ma(8, 0)),
            I::LocalGet(1),
            I::LocalGet(3),
            I::I32Add,
            I::I32Load8U(ma(8, 0)),
            I::I32Ne,
            I::If(BlockType::Empty),
            I::I32Const(0),
            I::Return,
            I::End,
            I::LocalGet(3),
            I::I32Const(1),
            I::I32Add,
            I::LocalSet(3),
            I::Br(0),
            I::End,
            I::End,
            I::I32Const(1),
            I::End,
        ],
    )
}

pub(crate) fn slen() -> WFunction {
    body(&[], &[I::LocalGet(0), I::I64Load32U(ma(4, 2)), I::End])
}

pub(crate) fn itos(fb: u32) -> WFunction {
    body(
        &[(2, ValType::I64), (4, ValType::I32)],
        &[
            I::LocalGet(0),
            I::I64Const(0),
            I::I64LtS,
            I::LocalGet(1),
            I::I32And,
            I::LocalSet(5),
            I::I64Const(0),
            I::LocalGet(0),
            I::I64Sub,
            I::LocalGet(0),
            I::LocalGet(5),
            I::Select,
            I::LocalTee(2),
            I::LocalSet(3),
            I::I32Const(1),
            I::LocalSet(4),
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(3),
            I::I64Const(10),
            I::I64DivU,
            I::LocalTee(3),
            I::I64Eqz,
            I::BrIf(1),
            I::LocalGet(4),
            I::I32Const(1),
            I::I32Add,
            I::LocalSet(4),
            I::Br(0),
            I::End,
            I::End,
            I::LocalGet(4),
            I::LocalGet(5),
            I::I32Add,
            I::LocalTee(4),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::I32Const(TID_RAW),
            I::Call(fb + F_ALLOC),
            I::LocalTee(6),
            I::LocalGet(4),
            I::I32Store(ma(0, 2)),
            I::LocalGet(6),
            I::LocalGet(4),
            I::I32Store(ma(4, 2)),
            I::LocalGet(6),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalGet(4),
            I::I32Add,
            I::LocalSet(7),
            I::LocalGet(2),
            I::LocalSet(3),
            I::Loop(BlockType::Empty),
            I::LocalGet(7),
            I::I32Const(1),
            I::I32Sub,
            I::LocalTee(7),
            I::LocalGet(3),
            I::I64Const(10),
            I::I64RemU,
            I::I32WrapI64,
            I::I32Const(48),
            I::I32Add,
            I::I32Store8(ma(0, 0)),
            I::LocalGet(3),
            I::I64Const(10),
            I::I64DivU,
            I::LocalTee(3),
            I::I64Eqz,
            I::I32Eqz,
            I::BrIf(0),
            I::End,
            I::LocalGet(5),
            I::If(BlockType::Empty),
            I::LocalGet(6),
            I::I32Const(45),
            I::I32Store8(ma(8, 0)),
            I::End,
            I::LocalGet(6),
            I::End,
        ],
    )
}

pub(crate) fn mp5() -> WFunction {
    body(
        &[(1, ValType::I32)],
        &[
            I::Block(BlockType::Empty),
            I::Loop(BlockType::Empty),
            I::LocalGet(0),
            I::I64Eqz,
            I::BrIf(1),
            I::LocalGet(0),
            I::I64Const(5),
            I::I64RemU,
            I::I64Eqz,
            I::I32Eqz,
            I::BrIf(1),
            I::LocalGet(0),
            I::I64Const(5),
            I::I64DivU,
            I::LocalSet(0),
            I::LocalGet(2),
            I::I32Const(1),
            I::I32Add,
            I::LocalSet(2),
            I::Br(0),
            I::End,
            I::End,
            I::LocalGet(2),
            I::LocalGet(1),
            I::I32GeS,
            I::End,
        ],
    )
}

pub(crate) fn umul(a: u32, b: u32, lo: u32, hi: u32, t: u32) -> Vec<I<'static>> {
    let (alo, ahi, blo, bhi, b00, b01, b10, b11, m1, m2) = (
        t,
        t + 1,
        t + 2,
        t + 3,
        t + 4,
        t + 5,
        t + 6,
        t + 7,
        t + 8,
        t + 9,
    );
    let mask = || I::I64Const(0xffff_ffff);
    let mul = |x: u32, y: u32, z: u32| [I::LocalGet(x), I::LocalGet(y), I::I64Mul, I::LocalSet(z)];
    let mut v = vec![
        I::LocalGet(a),
        mask(),
        I::I64And,
        I::LocalSet(alo),
        I::LocalGet(a),
        I::I64Const(32),
        I::I64ShrU,
        I::LocalSet(ahi),
        I::LocalGet(b),
        mask(),
        I::I64And,
        I::LocalSet(blo),
        I::LocalGet(b),
        I::I64Const(32),
        I::I64ShrU,
        I::LocalSet(bhi),
    ];
    v.extend(mul(alo, blo, b00));
    v.extend(mul(alo, bhi, b01));
    v.extend(mul(ahi, blo, b10));
    v.extend(mul(ahi, bhi, b11));
    v.extend([
        I::LocalGet(b10),
        I::LocalGet(b00),
        I::I64Const(32),
        I::I64ShrU,
        I::I64Add,
        I::LocalSet(m1),
        I::LocalGet(b01),
        I::LocalGet(m1),
        mask(),
        I::I64And,
        I::I64Add,
        I::LocalSet(m2),
        I::LocalGet(b11),
        I::LocalGet(m1),
        I::I64Const(32),
        I::I64ShrU,
        I::I64Add,
        I::LocalGet(m2),
        I::I64Const(32),
        I::I64ShrU,
        I::I64Add,
        I::LocalSet(hi),
        I::LocalGet(m2),
        I::I64Const(32),
        I::I64Shl,
        I::LocalGet(b00),
        mask(),
        I::I64And,
        I::I64Or,
        I::LocalSet(lo),
    ]);
    v
}

pub(crate) fn mulshift() -> WFunction {
    let (lo0, hi0, lo2, hi2, b, sum, t) = (3, 4, 5, 6, 7, 8, 9);
    let mut c = vec![I::LocalGet(1), I::I64Load(ma(0, 3)), I::LocalSet(b)];
    c.extend(umul(0, b, lo0, hi0, t));
    c.extend([I::LocalGet(1), I::I64Load(ma(8, 3)), I::LocalSet(b)]);
    c.extend(umul(0, b, lo2, hi2, t));
    c.extend([
        I::LocalGet(hi0),
        I::LocalGet(lo2),
        I::I64Add,
        I::LocalTee(sum),
        I::LocalGet(hi0),
        I::I64LtU,
        I::I64ExtendI32U,
        I::LocalGet(hi2),
        I::I64Add,
        I::I32Const(128),
        I::LocalGet(2),
        I::I32Sub,
        I::I64ExtendI32U,
        I::I64Shl,
        I::LocalGet(sum),
        I::LocalGet(2),
        I::I32Const(64),
        I::I32Sub,
        I::I64ExtendI32U,
        I::I64ShrU,
        I::I64Or,
        I::End,
    ]);
    body(&[(16, ValType::I64)], &c)
}

const X: u32 = 0;
const SINGLE: u32 = 1;
const BITS_L: u32 = 2;
const MANT: u32 = 3;
const M2: u32 = 4;
const MV: u32 = 5;
const VR: u32 = 6;
const VP: u32 = 7;
const VM: u32 = 8;
const OUT: u32 = 9;
const T: u32 = 10;
const IEXP: u32 = 11;
const E2: u32 = 12;
const Q: u32 = 13;
const E10: u32 = 14;
const K: u32 = 15;
const SH: u32 = 16;
const MMS: u32 = 17;
const ACC: u32 = 18;
const VMTZ: u32 = 19;
const VRTZ: u32 = 20;
const REMOVED: u32 = 21;
const LAST: u32 = 22;
const OLEN: u32 = 23;
const N: u32 = 24;
const NEG: u32 = 25;
const P: u32 = 26;
const DS: u32 = 27;
const DOT: u32 = 28;
const LEN: u32 = 29;
const J: u32 = 30;
const EE: u32 = 31;
const ADDR: u32 = 32;
const NO_DOT: i32 = 1000;

fn ret_if_f64(cmp: I<'static>, c: f64, word: i32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(X),
        I::F64Const(c.into()),
        cmp,
        I::If(BlockType::Empty),
        I::I32Const(word),
        I::Return,
        I::End,
    ]
}

fn shifts(fb: u32, sh: u32) -> Vec<I<'static>> {
    let one = |delta: Vec<I<'static>>, dst: u32| {
        let mut v = vec![I::LocalGet(MV)];
        v.extend(delta);
        v.extend([
            I::LocalGet(ADDR),
            I::LocalGet(sh),
            I::Call(fb + F_MULSHIFT),
            I::LocalSet(dst),
        ]);
        v
    };
    let mut v = one(vec![], VR);
    v.extend(one(vec![I::I64Const(2), I::I64Add], VP));
    v.extend(one(
        vec![
            I::I64Const(1),
            I::I64Sub,
            I::LocalGet(MMS),
            I::I64ExtendI32U,
            I::I64Sub,
        ],
        VM,
    ));
    v
}

fn div10(local: u32) -> [I<'static>; 4] {
    [
        I::LocalGet(local),
        I::I64Const(10),
        I::I64DivU,
        I::LocalSet(local),
    ]
}

fn drop_digit(track_vm: bool) -> Vec<I<'static>> {
    let mut v = vec![];
    if track_vm {
        v.extend([
            I::LocalGet(VMTZ),
            I::LocalGet(VM),
            I::I64Const(10),
            I::I64RemU,
            I::I64Eqz,
            I::I32And,
            I::LocalSet(VMTZ),
        ]);
    }
    v.extend([
        I::LocalGet(VRTZ),
        I::LocalGet(LAST),
        I::I32Eqz,
        I::I32And,
        I::LocalSet(VRTZ),
        I::LocalGet(VR),
        I::I64Const(10),
        I::I64RemU,
        I::I32WrapI64,
        I::LocalSet(LAST),
    ]);
    v.extend(div10(VR));
    v.extend(div10(VP));
    v.extend(div10(VM));
    v.extend([
        I::LocalGet(REMOVED),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(REMOVED),
    ]);
    v
}

fn while_shorter(inner: Vec<I<'static>>) -> Vec<I<'static>> {
    let mut v = vec![
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(VP),
        I::I64Const(10),
        I::I64DivU,
        I::LocalGet(VM),
        I::I64Const(10),
        I::I64DivU,
        I::I64LeU,
        I::BrIf(1),
    ];
    v.extend(inner);
    v.extend([I::Br(0), I::End, I::End]);
    v
}

fn decode_single() -> Vec<I<'static>> {
    vec![
        I::LocalGet(X),
        I::F64Const(0.0.into()),
        I::F64Lt,
        I::LocalSet(NEG),
        I::LocalGet(X),
        I::F32DemoteF64,
        I::I32ReinterpretF32,
        I::I64ExtendI32U,
        I::LocalTee(BITS_L),
        I::I64Const((1 << 23) - 1),
        I::I64And,
        I::LocalSet(MANT),
        I::LocalGet(BITS_L),
        I::I64Const(23),
        I::I64ShrU,
        I::I32WrapI64,
        I::I32Const(0xff),
        I::I32And,
        I::LocalTee(IEXP),
        I::I32Eqz,
        I::If(BlockType::Empty),
        I::I32Const(-151),
        I::LocalSet(E2),
        I::LocalGet(MANT),
        I::LocalSet(M2),
        I::Else,
        I::LocalGet(IEXP),
        I::I32Const(152),
        I::I32Sub,
        I::LocalSet(E2),
        I::LocalGet(MANT),
        I::I64Const(1 << 23),
        I::I64Or,
        I::LocalSet(M2),
        I::End,
    ]
}

fn decode() -> Vec<I<'static>> {
    let mut v = vec![I::LocalGet(SINGLE), I::If(BlockType::Empty)];
    v.extend(decode_single());
    v.push(I::Else);
    v.extend(decode_double());
    v.push(I::End);
    v.extend([
        I::LocalGet(M2),
        I::I64Const(1),
        I::I64And,
        I::I64Eqz,
        I::LocalSet(ACC),
        I::LocalGet(M2),
        I::I64Const(2),
        I::I64Shl,
        I::LocalSet(MV),
        I::LocalGet(MANT),
        I::I64Const(0),
        I::I64Ne,
        I::LocalGet(IEXP),
        I::I32Const(1),
        I::I32LeU,
        I::I32Or,
        I::LocalSet(MMS),
    ]);
    v
}

fn decode_double() -> Vec<I<'static>> {
    vec![
        I::LocalGet(X),
        I::I64ReinterpretF64,
        I::LocalTee(BITS_L),
        I::I64Const(0),
        I::I64LtS,
        I::LocalSet(NEG),
        I::LocalGet(BITS_L),
        I::I64Const((1 << 52) - 1),
        I::I64And,
        I::LocalSet(MANT),
        I::LocalGet(BITS_L),
        I::I64Const(52),
        I::I64ShrU,
        I::I32WrapI64,
        I::I32Const(0x7ff),
        I::I32And,
        I::LocalTee(IEXP),
        I::I32Eqz,
        I::If(BlockType::Empty),
        I::I32Const(-1076),
        I::LocalSet(E2),
        I::LocalGet(MANT),
        I::LocalSet(M2),
        I::Else,
        I::LocalGet(IEXP),
        I::I32Const(1077),
        I::I32Sub,
        I::LocalSet(E2),
        I::LocalGet(MANT),
        I::I64Const(1 << 52),
        I::I64Or,
        I::LocalSet(M2),
        I::End,
    ]
}

fn mp5_call(fb: u32, value: Vec<I<'static>>) -> Vec<I<'static>> {
    let mut v = value;
    v.extend([I::LocalGet(Q), I::Call(fb + F_MP5)]);
    v
}

fn positive_exp(fb: u32, inv: i32) -> Vec<I<'static>> {
    let mut v = vec![
        I::LocalGet(E2),
        I::I32Const(78913),
        I::I32Mul,
        I::I32Const(18),
        I::I32ShrU,
        I::LocalGet(E2),
        I::I32Const(3),
        I::I32GtS,
        I::I32Sub,
        I::LocalTee(Q),
        I::LocalSet(E10),
        I::LocalGet(Q),
        I::I32Const(1_217_359),
        I::I32Mul,
        I::I32Const(19),
        I::I32ShrU,
        I::I32Const(BITS as i32),
        I::I32Add,
        I::LocalSet(K),
        I::LocalGet(Q),
        I::LocalGet(E2),
        I::I32Sub,
        I::LocalGet(K),
        I::I32Add,
        I::LocalSet(SH),
        I::LocalGet(Q),
        I::I32Const(16),
        I::I32Mul,
        I::I32Const(inv),
        I::I32Add,
        I::LocalSet(ADDR),
    ];
    v.extend(shifts(fb, SH));
    v.extend([
        I::LocalGet(Q),
        I::I32Const(21),
        I::I32LeU,
        I::If(BlockType::Empty),
        I::LocalGet(MV),
        I::I64Const(5),
        I::I64RemU,
        I::I64Eqz,
        I::If(BlockType::Empty),
    ]);
    v.extend(mp5_call(fb, vec![I::LocalGet(MV)]));
    v.extend([
        I::LocalSet(VRTZ),
        I::Else,
        I::LocalGet(ACC),
        I::If(BlockType::Empty),
    ]);
    v.extend(mp5_call(
        fb,
        vec![
            I::LocalGet(MV),
            I::I64Const(1),
            I::I64Sub,
            I::LocalGet(MMS),
            I::I64ExtendI32U,
            I::I64Sub,
        ],
    ));
    v.extend([I::LocalSet(VMTZ), I::Else, I::LocalGet(VP)]);
    v.extend(mp5_call(
        fb,
        vec![I::LocalGet(MV), I::I64Const(2), I::I64Add],
    ));
    v.extend([
        I::I64ExtendI32U,
        I::I64Sub,
        I::LocalSet(VP),
        I::End,
        I::End,
        I::End,
    ]);
    v
}

fn negative_exp(fb: u32, pow: i32) -> Vec<I<'static>> {
    let mut v = vec![
        I::I32Const(0),
        I::LocalGet(E2),
        I::I32Sub,
        I::LocalTee(J),
        I::I32Const(732_923),
        I::I32Mul,
        I::I32Const(20),
        I::I32ShrU,
        I::LocalGet(J),
        I::I32Const(1),
        I::I32GtS,
        I::I32Sub,
        I::LocalTee(Q),
        I::LocalGet(E2),
        I::I32Add,
        I::LocalSet(E10),
        I::LocalGet(J),
        I::LocalGet(Q),
        I::I32Sub,
        I::LocalTee(K),
        I::I32Const(16),
        I::I32Mul,
        I::I32Const(pow),
        I::I32Add,
        I::LocalSet(ADDR),
        I::LocalGet(Q),
        I::LocalGet(K),
        I::I32Const(1_217_359),
        I::I32Mul,
        I::I32Const(19),
        I::I32ShrU,
        I::I32Const(1 - BITS as i32),
        I::I32Add,
        I::I32Sub,
        I::LocalSet(SH),
    ];
    v.extend(shifts(fb, SH));
    v.extend([
        I::LocalGet(Q),
        I::I32Const(1),
        I::I32LeU,
        I::If(BlockType::Empty),
        I::I32Const(1),
        I::LocalSet(VRTZ),
        I::LocalGet(ACC),
        I::If(BlockType::Empty),
        I::LocalGet(MMS),
        I::LocalSet(VMTZ),
        I::Else,
        I::LocalGet(VP),
        I::I64Const(1),
        I::I64Sub,
        I::LocalSet(VP),
        I::End,
        I::Else,
        I::LocalGet(Q),
        I::I32Const(63),
        I::I32LtU,
        I::If(BlockType::Empty),
        I::LocalGet(MV),
        I::I64Const(1),
        I::LocalGet(Q),
        I::I64ExtendI32U,
        I::I64Shl,
        I::I64Const(1),
        I::I64Sub,
        I::I64And,
        I::I64Eqz,
        I::LocalSet(VRTZ),
        I::End,
        I::End,
    ]);
    v
}

fn shortest() -> Vec<I<'static>> {
    let mut v = vec![
        I::LocalGet(VMTZ),
        I::LocalGet(VRTZ),
        I::I32Or,
        I::If(BlockType::Empty),
    ];
    v.extend(while_shorter(drop_digit(true)));
    v.extend([
        I::LocalGet(VMTZ),
        I::If(BlockType::Empty),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(VM),
        I::I64Const(10),
        I::I64RemU,
        I::I64Eqz,
        I::I32Eqz,
        I::BrIf(1),
    ]);
    v.extend(drop_digit(false));
    v.extend([
        I::Br(0),
        I::End,
        I::End,
        I::End,
        I::LocalGet(VRTZ),
        I::LocalGet(LAST),
        I::I32Const(5),
        I::I32Eq,
        I::I32And,
        I::LocalGet(VR),
        I::I64Const(1),
        I::I64And,
        I::I64Eqz,
        I::I32And,
        I::If(BlockType::Empty),
        I::I32Const(4),
        I::LocalSet(LAST),
        I::End,
        I::LocalGet(VR),
        I::LocalGet(VR),
        I::LocalGet(VM),
        I::I64Eq,
        I::LocalGet(ACC),
        I::I32Eqz,
        I::LocalGet(VMTZ),
        I::I32Eqz,
        I::I32Or,
        I::I32And,
        I::LocalGet(LAST),
        I::I32Const(5),
        I::I32GeU,
        I::I32Or,
        I::I64ExtendI32U,
        I::I64Add,
        I::LocalSet(OUT),
        I::Else,
    ]);
    v.extend(while_shorter(drop_digit(false)));
    v.extend([
        I::LocalGet(VR),
        I::LocalGet(VR),
        I::LocalGet(VM),
        I::I64Eq,
        I::LocalGet(LAST),
        I::I32Const(5),
        I::I32GeU,
        I::I32Or,
        I::I64ExtendI32U,
        I::I64Add,
        I::LocalSet(OUT),
        I::End,
    ]);
    v
}

fn store_char(addr: Vec<I<'static>>, ch: u8) -> Vec<I<'static>> {
    let mut v = addr;
    v.extend([I::I32Const(i32::from(ch)), I::I32Store8(ma(0, 0))]);
    v
}

fn set(local: u32, value: i32) -> [I<'static>; 2] {
    [I::I32Const(value), I::LocalSet(local)]
}

fn digits() -> Vec<I<'static>> {
    vec![
        I::LocalGet(OUT),
        I::LocalSet(T),
        I::I32Const(1),
        I::LocalSet(OLEN),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(T),
        I::I64Const(10),
        I::I64LtU,
        I::BrIf(1),
        I::LocalGet(T),
        I::I64Const(10),
        I::I64DivU,
        I::LocalSet(T),
        I::LocalGet(OLEN),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(OLEN),
        I::Br(0),
        I::End,
        I::End,
        I::LocalGet(E10),
        I::LocalGet(REMOVED),
        I::I32Add,
        I::LocalGet(OLEN),
        I::I32Add,
        I::LocalSet(N),
    ]
}

fn strip_zeros() -> Vec<I<'static>> {
    vec![
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(OUT),
        I::I64Const(10),
        I::I64RemU,
        I::I64Eqz,
        I::I32Eqz,
        I::BrIf(1),
        I::LocalGet(OUT),
        I::I64Const(10),
        I::I64DivU,
        I::LocalSet(OUT),
        I::LocalGet(REMOVED),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(REMOVED),
        I::Br(0),
        I::End,
        I::End,
    ]
}

fn fill_zeros(from: Vec<I<'static>>, count: Vec<I<'static>>) -> Vec<I<'static>> {
    let mut v = from;
    v.push(I::I32Const(48));
    v.extend(count);
    v.push(I::MemoryFill(0));
    v
}

fn layout() -> Vec<I<'static>> {
    let mut v = vec![
        I::LocalGet(OLEN),
        I::LocalGet(N),
        I::I32LeS,
        I::LocalGet(N),
        I::I32Const(21),
        I::I32LeS,
        I::I32And,
        I::If(BlockType::Empty),
    ];
    v.extend(fill_zeros(
        vec![I::LocalGet(DS), I::LocalGet(OLEN), I::I32Add],
        vec![I::LocalGet(N), I::LocalGet(OLEN), I::I32Sub],
    ));
    v.extend([
        I::LocalGet(N),
        I::LocalSet(LEN),
        I::Else,
        I::I32Const(0),
        I::LocalGet(N),
        I::I32LtS,
        I::LocalGet(N),
        I::I32Const(21),
        I::I32LeS,
        I::I32And,
        I::If(BlockType::Empty),
        I::LocalGet(N),
        I::LocalSet(DOT),
        I::LocalGet(OLEN),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(LEN),
        I::Else,
        I::I32Const(-6),
        I::LocalGet(N),
        I::I32LtS,
        I::LocalGet(N),
        I::I32Const(0),
        I::I32LeS,
        I::I32And,
        I::If(BlockType::Empty),
    ]);
    v.extend(store_char(vec![I::LocalGet(DS)], b'0'));
    v.extend(store_char(
        vec![I::LocalGet(DS), I::I32Const(1), I::I32Add],
        b'.',
    ));
    v.extend(fill_zeros(
        vec![I::LocalGet(DS), I::I32Const(2), I::I32Add],
        vec![I::I32Const(0), I::LocalGet(N), I::I32Sub],
    ));
    v.extend([
        I::LocalGet(DS),
        I::I32Const(2),
        I::I32Add,
        I::LocalGet(N),
        I::I32Sub,
        I::LocalSet(DS),
        I::I32Const(2),
        I::LocalGet(N),
        I::I32Sub,
        I::LocalGet(OLEN),
        I::I32Add,
        I::LocalSet(LEN),
        I::Else,
    ]);
    v.extend(exponent());
    v.extend([I::End, I::End, I::End]);
    v
}

fn exponent() -> Vec<I<'static>> {
    let mut v = vec![
        I::LocalGet(OLEN),
        I::I32Const(1),
        I::I32GtU,
        I::If(BlockType::Empty),
    ];
    v.extend(set(DOT, 1));
    v.extend([
        I::End,
        I::LocalGet(DS),
        I::LocalGet(OLEN),
        I::I32Add,
        I::LocalGet(OLEN),
        I::I32Const(1),
        I::I32GtU,
        I::I32Add,
        I::LocalTee(ADDR),
        I::I32Const(i32::from(b'e')),
        I::I32Store8(ma(0, 0)),
        I::LocalGet(ADDR),
        I::I32Const(i32::from(b'-')),
        I::I32Const(i32::from(b'+')),
        I::LocalGet(N),
        I::I32Const(1),
        I::I32LtS,
        I::Select,
        I::I32Store8(ma(1, 0)),
        I::LocalGet(N),
        I::I32Const(1),
        I::I32Sub,
        I::LocalTee(EE),
        I::I32Const(0),
        I::LocalGet(EE),
        I::I32Sub,
        I::LocalGet(EE),
        I::I32Const(0),
        I::I32GeS,
        I::Select,
        I::LocalSet(EE),
        I::I32Const(1),
        I::LocalGet(EE),
        I::I32Const(9),
        I::I32GtU,
        I::I32Add,
        I::LocalGet(EE),
        I::I32Const(99),
        I::I32GtU,
        I::I32Add,
        I::LocalTee(J),
        I::LocalGet(ADDR),
        I::I32Add,
        I::I32Const(2),
        I::I32Add,
        I::LocalSet(ADDR),
        I::LocalGet(ADDR),
        I::LocalGet(DS),
        I::I32Sub,
        I::LocalSet(LEN),
        I::Loop(BlockType::Empty),
        I::LocalGet(ADDR),
        I::I32Const(1),
        I::I32Sub,
        I::LocalTee(ADDR),
        I::LocalGet(EE),
        I::I32Const(10),
        I::I32RemU,
        I::I32Const(48),
        I::I32Add,
        I::I32Store8(ma(0, 0)),
        I::LocalGet(EE),
        I::I32Const(10),
        I::I32DivU,
        I::LocalSet(EE),
        I::LocalGet(J),
        I::I32Const(1),
        I::I32Sub,
        I::LocalTee(J),
        I::BrIf(0),
        I::End,
    ]);
    v
}

fn write_digits() -> Vec<I<'static>> {
    let mut v = vec![
        I::LocalGet(OUT),
        I::LocalSet(T),
        I::LocalGet(OLEN),
        I::LocalSet(J),
        I::Loop(BlockType::Empty),
        I::LocalGet(DS),
        I::LocalGet(J),
        I::I32Const(1),
        I::I32Sub,
        I::LocalTee(J),
        I::I32Add,
        I::LocalGet(J),
        I::LocalGet(DOT),
        I::I32GeS,
        I::I32Add,
        I::LocalGet(T),
        I::I64Const(10),
        I::I64RemU,
        I::I32WrapI64,
        I::I32Const(48),
        I::I32Add,
        I::I32Store8(ma(0, 0)),
        I::LocalGet(T),
        I::I64Const(10),
        I::I64DivU,
        I::LocalSet(T),
        I::LocalGet(J),
        I::BrIf(0),
        I::End,
        I::LocalGet(DOT),
        I::I32Const(NO_DOT),
        I::I32Ne,
        I::If(BlockType::Empty),
    ];
    v.extend(store_char(
        vec![I::LocalGet(DS), I::LocalGet(DOT), I::I32Add],
        b'.',
    ));
    v.push(I::End);
    v
}

pub(crate) fn ftos(fb: u32, w: &Words) -> WFunction {
    let mut c = vec![];
    c.extend([
        I::LocalGet(X),
        I::LocalGet(X),
        I::F64Ne,
        I::If(BlockType::Empty),
        I::I32Const(w.nan),
        I::Return,
        I::End,
    ]);
    c.extend(ret_if_f64(I::F64Eq, f64::INFINITY, w.inf));
    c.extend(ret_if_f64(I::F64Eq, f64::NEG_INFINITY, w.neg_inf));
    c.extend(ret_if_f64(I::F64Eq, 0.0, w.zero));
    c.extend(decode());
    c.extend([
        I::LocalGet(E2),
        I::I32Const(0),
        I::I32GeS,
        I::If(BlockType::Empty),
    ]);
    c.extend(positive_exp(fb, w.inv));
    c.push(I::Else);
    c.extend(negative_exp(fb, w.pow));
    c.push(I::End);
    c.extend(shortest());
    c.extend(strip_zeros());
    c.extend(digits());
    c.extend([
        I::I32Const(TEXT_CAP + STR_HEAD),
        I::I32Const(TID_RAW),
        I::Call(fb + F_ALLOC),
        I::LocalTee(P),
        I::I32Const(STR_HEAD),
        I::I32Add,
        I::LocalGet(NEG),
        I::I32Add,
        I::LocalSet(DS),
        I::LocalGet(P),
        I::I32Const(i32::from(b'-')),
        I::I32Store8(ma(8, 0)),
    ]);
    c.extend(set(DOT, NO_DOT));
    c.extend(layout());
    c.extend(write_digits());
    c.extend([
        I::LocalGet(P),
        I::LocalGet(LEN),
        I::LocalGet(NEG),
        I::I32Add,
        I::I32Store(ma(0, 2)),
        I::LocalGet(P),
        I::LocalGet(P),
        I::I32Load(ma(0, 2)),
        I::I32Store(ma(4, 2)),
        I::LocalGet(P),
        I::End,
    ]);
    body(&[(9, ValType::I64), (22, ValType::I32)], &c)
}

fn big_mul5(v: &mut Vec<u64>) {
    let mut carry = 0u128;
    for limb in v.iter_mut() {
        let x = u128::from(*limb) * 5 + carry;
        *limb = x as u64;
        carry = x >> 64;
    }
    if carry != 0 {
        v.push(carry as u64);
    }
}

fn big_bits(v: &[u64]) -> u32 {
    let top = v.iter().rposition(|&l| l != 0).unwrap_or(0);
    top as u32 * 64 + (64 - v[top].leading_zeros())
}

fn big_bit(v: &[u64], i: u32) -> bool {
    v.get((i / 64) as usize)
        .is_some_and(|l| (l >> (i % 64)) & 1 == 1)
}

fn big_top(v: &[u64]) -> u128 {
    let bits = big_bits(v);
    (0..BITS).fold(0u128, |acc, k| {
        let i = i64::from(bits) - 1 - i64::from(k);
        let bit = i >= 0 && big_bit(v, i as u32);
        (acc << 1) | u128::from(bit)
    })
}

fn big_ge(a: &[u64], b: &[u64]) -> bool {
    let n = a.len().max(b.len());
    for i in (0..n).rev() {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    true
}

fn big_sub(a: &mut [u64], b: &[u64]) {
    let mut borrow = false;
    for (i, limb) in a.iter_mut().enumerate() {
        let (x, o1) = limb.overflowing_sub(b.get(i).copied().unwrap_or(0));
        let (y, o2) = x.overflowing_sub(u64::from(borrow));
        *limb = y;
        borrow = o1 || o2;
    }
}

fn big_shl1(v: &mut Vec<u64>, bit: bool) {
    let mut carry = u64::from(bit);
    for limb in v.iter_mut() {
        let next = *limb >> 63;
        *limb = (*limb << 1) | carry;
        carry = next;
    }
    if carry != 0 {
        v.push(carry);
    }
}

fn inverse(d: &[u64]) -> u128 {
    let e = big_bits(d) - 1 + BITS;
    let mut r = vec![0u64];
    let mut q = 0u128;
    for b in (0..=e).rev() {
        big_shl1(&mut r, b == e);
        q <<= 1;
        if big_ge(&r, d) {
            big_sub(&mut r, d);
            q |= 1;
        }
    }
    q + 1
}

fn row(out: &mut Vec<u8>, x: u128) {
    out.extend_from_slice(&(x as u64).to_le_bytes());
    out.extend_from_slice(&((x >> 64) as u64).to_le_bytes());
}

pub(crate) fn tables() -> (Vec<u8>, Vec<u8>) {
    let mut five = vec![1u64];
    let (mut inv, mut pow) = (vec![], vec![]);
    for i in 0..INV_ROWS.max(POW_ROWS) {
        if i < POW_ROWS {
            row(&mut pow, big_top(&five));
        }
        if i < INV_ROWS {
            row(&mut inv, inverse(&five));
        }
        big_mul5(&mut five);
    }
    (inv, pow)
}

pub(crate) fn bodies(fb: u32, words: Option<&Words>) -> Vec<WFunction> {
    let ftos = words.map_or_else(|| body(&[], &[I::Unreachable, I::End]), |w| ftos(fb, w));
    vec![
        concat(fb),
        streq(),
        slen(),
        itos(fb),
        ftos,
        mulshift(),
        mp5(),
    ]
}
