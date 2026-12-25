use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::strops::B;

const LEFT: u32 = 0;
const RIGHT: u32 = 1;
const TOP: u32 = 2;
const BY: u32 = 3;
const TOP_EXP: u32 = 4;
const BY_EXP: u32 = 5;
const STEP: u32 = 6;

const EXACT: f64 = 9_007_199_254_740_992.0;
const MANTISSA: i64 = (1 << 52) - 1;
const HIDDEN: i64 = 1 << 52;
const SPARE_BITS: i32 = 11;

fn size(f: &mut B, x: u32) {
    f.g(x).i(I::F64Abs);
}

fn whole_numbers(f: &mut B) {
    for (x, held) in [(LEFT, TOP), (RIGHT, BY)] {
        f.g(x).i(I::I64TruncSatF64S).t(held);
        f.i(I::F64ConvertI64S).g(x).i(I::F64Eq);
        size(f, x);
        f.i(I::F64Const(EXACT.into())).i(I::F64Lt).i(I::I32And);
    }
    f.i(I::I32And).g(BY).i(I::I64Eqz).i(I::I32Eqz).i(I::I32And);
    f.when();
    f.g(TOP).g(BY).i(I::I64RemS).i(I::F64ConvertI64S);
    f.g(LEFT).i(I::F64Copysign).i(I::Return);
    f.end();
}

fn easy_ends(f: &mut B) {
    size(f, LEFT);
    f.i(I::F64Const(f64::INFINITY.into())).i(I::F64Lt);
    size(f, RIGHT);
    f.i(I::F64Const(0.0.into())).i(I::F64Gt).i(I::I32And);
    f.i(I::I32Eqz).when();
    f.i(I::F64Const(f64::NAN.into())).i(I::Return);
    f.end();
    size(f, LEFT);
    size(f, RIGHT);
    f.i(I::F64Lt);
    f.ret_if(LEFT);
}

fn split(f: &mut B, x: u32, bits: u32, exp: u32) {
    f.g(x).i(I::I64ReinterpretF64).t(bits).k64(52).i(I::I64ShrU);
    f.i(I::I32WrapI64).k(0x7ff).i(I::I32And).s(exp);
    f.g(bits).k64(MANTISSA).i(I::I64And).s(bits);
    f.g(exp).when();
    f.g(bits).k64(HIDDEN).i(I::I64Or).s(bits);
    f.i(I::Else).k(1).s(exp).end();
}

fn divide(f: &mut B) {
    f.g(TOP).g(BY).i(I::I64RemU).s(TOP);
    f.g(TOP_EXP).g(BY_EXP).i(I::I32Sub).s(TOP_EXP);
    f.open();
    f.g(TOP_EXP).i(I::I32Eqz).i(I::BrIf(1));
    f.g(TOP_EXP).k(SPARE_BITS);
    f.g(TOP_EXP).k(SPARE_BITS).i(I::I32LtU).i(I::Select).s(STEP);
    f.g(TOP).g(STEP).i(I::I64ExtendI32U).i(I::I64Shl);
    f.g(BY).i(I::I64RemU).s(TOP);
    f.g(TOP_EXP).g(STEP).i(I::I32Sub).s(TOP_EXP);
    f.close();
}

fn join(f: &mut B) {
    f.g(TOP).i(I::I64Eqz).when();
    f.i(I::F64Const(0.0.into())).g(LEFT).i(I::F64Copysign);
    f.i(I::Return).end();
    f.g(TOP).i(I::I64Clz).i(I::I32WrapI64).k(SPARE_BITS);
    f.i(I::I32Sub).s(STEP);
    f.g(BY_EXP).g(STEP).i(I::I32GtS);
    f.i(I::If(BlockType::Result(ValType::I64)));
    f.g(TOP).g(STEP).i(I::I64ExtendI32U).i(I::I64Shl);
    f.k64(HIDDEN).i(I::I64Sub);
    f.g(BY_EXP).g(STEP).i(I::I32Sub).i(I::I64ExtendI32U);
    f.k64(52).i(I::I64Shl).i(I::I64Or);
    f.i(I::Else);
    f.g(TOP).g(BY_EXP).k(1).i(I::I32Sub);
    f.i(I::I64ExtendI32U).i(I::I64Shl);
    f.end();
    f.i(I::F64ReinterpretI64).g(LEFT).i(I::F64Copysign);
}

pub(crate) fn body() -> WFunction {
    let mut f = B::default();
    whole_numbers(&mut f);
    easy_ends(&mut f);
    split(&mut f, LEFT, TOP, TOP_EXP);
    split(&mut f, RIGHT, BY, BY_EXP);
    divide(&mut f);
    join(&mut f);
    f.done(&[(2, ValType::I64), (3, ValType::I32)])
}

pub(crate) fn signature() -> (Vec<ValType>, Vec<ValType>) {
    (vec![ValType::F64, ValType::F64], vec![ValType::F64])
}
