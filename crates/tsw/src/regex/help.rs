use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::layout::ma;
use crate::runtime::reach;
use crate::strops::B;

const SPARE: i32 = 16;
const STEP: i32 = 1 << 16;

pub(crate) fn types() -> Vec<(Vec<ValType>, Vec<ValType>)> {
    [4, 1, 3, 3, 5, 3]
        .map(|n| (vec![ValType::I32; n], vec![ValType::I32]))
        .to_vec()
}

pub(crate) fn bodies(first: u32, count: u32) -> Vec<WFunction> {
    if count == 0 {
        return types()
            .iter()
            .map(|_| {
                let mut b = B::default();
                b.i(I::Unreachable);
                b.done(&[])
            })
            .collect();
    }
    vec![run(first, count), room(), hold(), same(), settle(), among()]
}

fn run(first: u32, count: u32) -> WFunction {
    let mut b = B::default();
    for _ in 0..count {
        b.i(I::Block(BlockType::Empty));
    }
    let targets: Vec<u32> = (0..count).collect();
    b.g(0).i(I::BrTable(targets.into(), count - 1));
    for k in 0..count {
        b.end().g(1).g(2).g(3);
        b.i(I::Call(first + k)).i(I::Return);
    }
    b.i(I::Unreachable);
    b.done(&[])
}

fn code(b: &mut B, all: Vec<I<'static>>) {
    for i in all {
        b.i(i);
    }
}

fn room() -> WFunction {
    let mut b = B::default();
    let end = [
        I::LocalGet(0),
        I::I64ExtendI32U,
        I::I64Const((STEP + SPARE) as i64),
        I::I64Add,
    ];
    code(&mut b, reach(&end));
    b.i(I::MemorySize(0)).i(I::I64ExtendI32U);
    b.k64(16).i(I::I64Shl).k64(SPARE as i64).i(I::I64Sub);
    b.i(I::I32WrapI64);
    b.done(&[])
}

fn hold() -> WFunction {
    let (base, len, row, size) = (0, 1, 2, 3);
    let mut b = B::default();
    b.g(len).i(I::I64ExtendI32U).k64(1).i(I::I64Add);
    b.g(row).i(I::I64ExtendI32U).i(I::I64Mul);
    b.k64(7).i(I::I64Add).k64(-8).i(I::I64And).s(size);
    let end = [
        I::LocalGet(base),
        I::I64ExtendI32U,
        I::LocalGet(size),
        I::I64Add,
    ];
    code(&mut b, reach(&end));
    b.g(base).k(0).g(size).i(I::I32WrapI64);
    b.i(I::MemoryFill(0));
    b.g(base).g(size).i(I::I32WrapI64).i(I::I32Add);
    b.done(&[(1, ValType::I64)])
}

fn same() -> WFunction {
    let (a, c, n) = (0, 1, 2);
    let mut b = B::default();
    b.open();
    b.g(n).i(I::I32Eqz);
    b.when().k(1).i(I::Return).end();
    b.g(a).i(I::I32Load8U(ma(0, 0)));
    b.g(c).i(I::I32Load8U(ma(0, 0))).i(I::I32Ne).i(I::BrIf(1));
    b.add1(a).add1(c);
    b.g(n).k(1).i(I::I32Sub).s(n);
    b.close();
    b.k(0);
    b.done(&[])
}

fn settle() -> WFunction {
    let (from, end, first, count, marks) = (0, 1, 2, 3, 4);
    let (out, state, place) = (5, 6, 7);
    let mut b = B::default();
    b.g(from).s(out);
    b.open();
    b.g(from).g(end).i(I::I32GeU).i(I::BrIf(1));
    b.g(from).i(I::I32Load(ma(0, 2))).s(state);
    b.g(state).g(first).i(I::I32Sub).g(count).i(I::I32LtU);
    b.when();
    b.g(out).g(from).i(I::I64Load(ma(0, 2)));
    b.i(I::I64Store(ma(0, 2)));
    b.g(out).k(8).i(I::I32Add).s(out);
    b.i(I::Else);
    b.g(state).g(marks).i(I::I32Sub).t(state).k(8).i(I::I32LtU);
    b.when();
    b.g(from).i(I::I32Load(ma(4, 2))).t(place).g(place);
    b.i(I::I32Load8U(ma(0, 0)));
    b.k(1).g(state).i(I::I32Shl).k(-1).i(I::I32Xor);
    b.i(I::I32And).i(I::I32Store8(ma(0, 0)));
    b.end().end();
    b.g(from).k(8).i(I::I32Add).s(from);
    b.close();
    b.g(out);
    b.done(&[(3, ValType::I32)])
}

fn among() -> WFunction {
    let (c, table, high) = (0, 1, 2);
    let (low, middle, at) = (3, 4, 5);
    let mut b = B::default();
    b.open();
    b.g(low).g(high).i(I::I32GeU).i(I::BrIf(1));
    b.g(low).g(high).i(I::I32Add).k(1).i(I::I32ShrU).t(middle);
    b.k(3).i(I::I32Shl).g(table).i(I::I32Add).t(at);
    b.i(I::I32Load(ma(4, 2))).g(c).i(I::I32LtU);
    b.when();
    b.g(middle).k(1).i(I::I32Add).s(low).i(I::Br(1));
    b.end();
    b.g(c).g(at).i(I::I32Load(ma(0, 2))).i(I::I32GeU);
    b.when().k(1).i(I::Return).end();
    b.g(middle).s(high);
    b.close();
    b.k(0);
    b.done(&[(3, ValType::I32)])
}
