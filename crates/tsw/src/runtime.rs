use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::layout::{
    CHANGES, ENV_MARK, ENV_TID, F_ALLOC, F_FWD, F_GC, F_RESET, F_RSCAN, F_SCAN, F_SIZE, F_UTF8,
    G_ERROR, G_FROM_HI, G_FROM_LO, G_HEAP, G_HEAP_BASE, G_HELD_LO, G_INBOX, G_INBOX_LEN, G_LIVE_HI,
    G_LIVE_LO, G_RBASE, G_RHI, G_RLO, G_RMODE, G_SITE, G_THROWN, G_TO, MAX_BYTES, MAX_UNITS,
    PACK_BIT, RET_AREA, STR_HEAD, TID_FWD, TID_RAW, ma,
};
use crate::sites::{KIND_BITS, TrapKind};

fn guard_u32(mut b: Vec<I<'static>>) -> Vec<I<'static>> {
    b.extend([
        I::I64Const(1 << 32),
        I::I64GeU,
        I::If(BlockType::Empty),
        I::I32Const(crate::sites::site_value(0, TrapKind::Memory)),
        I::GlobalSet(G_SITE),
        I::Unreachable,
        I::End,
    ]);
    b
}

pub(crate) fn reach(end: &[I<'static>]) -> Vec<I<'static>> {
    let mut b = guard_u32(end.to_vec());
    let here = [
        I::MemorySize(0),
        I::I64ExtendI32U,
        I::I64Const(16),
        I::I64Shl,
    ];
    b.extend_from_slice(end);
    b.extend_from_slice(&here);
    b.extend([I::I64GtU, I::If(BlockType::Empty)]);
    b.extend_from_slice(end);
    b.extend_from_slice(&here);
    b.extend([
        I::I64Sub,
        I::I64Const(0xffff),
        I::I64Add,
        I::I64Const(16),
        I::I64ShrU,
        I::I32WrapI64,
        I::MemoryGrow(0),
        I::I32Const(-1),
        I::I32Eq,
        I::If(BlockType::Empty),
        I::I32Const(crate::sites::site_value(0, TrapKind::Memory)),
        I::GlobalSet(G_SITE),
        I::Unreachable,
        I::End,
        I::End,
    ]);
    b
}

fn wide(x: I<'static>) -> [I<'static>; 2] {
    [x, I::I64ExtendI32U]
}

fn sum(parts: &[I<'static>], extra: i64) -> Vec<I<'static>> {
    let mut b = vec![];
    for (k, x) in parts.iter().enumerate() {
        b.extend(wide(x.clone()));
        if k > 0 {
            b.push(I::I64Add);
        }
    }
    b.extend([I::I64Const(extra), I::I64Add]);
    b
}

pub(crate) fn units_fn() -> WFunction {
    let mut f = WFunction::new([]);
    for i in [
        I::LocalGet(0),
        I::I64Const(i64::from(MAX_UNITS)),
        I::I64GtU,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
        I::LocalGet(0),
        I::I32WrapI64,
        I::End,
    ] {
        f.instruction(&i);
    }
    f
}

pub(crate) fn size_fn() -> WFunction {
    let mut f = WFunction::new([]);
    for i in [
        I::LocalGet(0),
        I::I64Const(1 << 32),
        I::I64GeU,
        I::If(BlockType::Empty),
        I::I32Const(crate::sites::site_value(0, TrapKind::Memory)),
        I::GlobalSet(G_SITE),
        I::Unreachable,
        I::End,
        I::LocalGet(0),
        I::I32WrapI64,
        I::End,
    ] {
        f.instruction(&i);
    }
    f
}

pub(crate) fn build(locals: u32, body: Vec<I<'static>>) -> WFunction {
    let mut f = WFunction::new(if locals > 0 {
        vec![(locals, ValType::I32)]
    } else {
        vec![]
    });
    for i in &body {
        f.instruction(i);
    }
    f
}

pub(crate) fn walk(lo: u32, hi: u32, p: u32, tid: u32, fb: u32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(lo),
        I::LocalSet(p),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(p),
        I::LocalGet(hi),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(p),
        I::I32Load(ma(0, 2)),
        I::LocalTee(tid),
        I::If(BlockType::Empty),
        I::LocalGet(p),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(tid),
        I::Call(fb + F_RSCAN),
        I::End,
        I::LocalGet(p),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(p),
        I::I32Load(ma(4, 2)),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::LocalSet(p),
        I::Br(0),
        I::End,
        I::End,
    ]
}

pub(crate) fn reloc_helpers(fb: u32, rscan: WFunction) -> Vec<WFunction> {
    let mut out = vec![];
    out.push(build(
        0,
        vec![
            I::GlobalGet(G_RMODE),
            I::If(BlockType::Result(ValType::I32)),
            I::LocalGet(0),
            I::I32Const(PACK_BIT),
            I::I32And,
            I::If(BlockType::Result(ValType::I32)),
            I::LocalGet(0),
            I::I32Const(!PACK_BIT),
            I::I32And,
            I::GlobalGet(G_RBASE),
            I::I32Add,
            I::Else,
            I::LocalGet(0),
            I::End,
            I::Else,
            I::LocalGet(0),
            I::GlobalGet(G_RLO),
            I::I32GeU,
            I::LocalGet(0),
            I::GlobalGet(G_RHI),
            I::I32LtU,
            I::I32And,
            I::If(BlockType::Result(ValType::I32)),
            I::LocalGet(0),
            I::GlobalGet(G_RLO),
            I::I32Sub,
            I::I32Const(PACK_BIT),
            I::I32Or,
            I::Else,
            I::LocalGet(0),
            I::End,
            I::End,
            I::End,
        ],
    ));
    out.push(rscan);
    let mut b = vec![
        I::LocalGet(0),
        I::Call(fb + F_GC),
        I::LocalSet(1),
        I::I32Const(0),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(G_LIVE_LO),
        I::LocalTee(2),
        I::GlobalSet(G_RLO),
        I::GlobalGet(G_LIVE_HI),
        I::LocalTee(3),
        I::GlobalSet(G_RHI),
    ];
    b.extend(walk(2, 3, 4, 5, fb));
    b.extend([I::LocalGet(1), I::LocalGet(2), I::I32Sub, I::End]);
    out.push(build(5, b));
    let mut b = vec![
        I::GlobalGet(G_HEAP_BASE),
        I::LocalTee(1),
        I::LocalGet(0),
        I::I32Add,
        I::LocalSet(2),
    ];
    b.extend(reach(&sum(&[I::GlobalGet(G_HEAP_BASE), I::LocalGet(0)], 0)));
    b.extend([
        I::LocalGet(2),
        I::GlobalSet(G_HEAP),
        I::LocalGet(1),
        I::GlobalSet(G_LIVE_LO),
        I::LocalGet(2),
        I::GlobalSet(G_LIVE_HI),
        I::LocalGet(1),
        I::End,
    ]);
    out.push(build(2, b));
    let mut b = vec![
        I::I32Const(1),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(G_HEAP_BASE),
        I::LocalTee(2),
        I::GlobalSet(G_RBASE),
        I::LocalGet(2),
        I::LocalGet(0),
        I::I32Add,
        I::LocalSet(3),
    ];
    b.extend(walk(2, 3, 4, 5, fb));
    b.extend([
        I::I32Const(0),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(G_RBASE),
        I::LocalGet(1),
        I::I32Add,
        I::End,
    ]);
    out.push(build(4, b));
    out
}

fn reset_fn(also: &[I<'static>]) -> WFunction {
    let mut b = vec![
        I::GlobalGet(G_HEAP_BASE),
        I::GlobalSet(G_HEAP),
        I::GlobalGet(G_HEAP_BASE),
        I::GlobalSet(G_LIVE_LO),
        I::GlobalGet(G_HEAP_BASE),
        I::GlobalSet(G_LIVE_HI),
        I::I32Const(0),
        I::GlobalSet(G_SITE),
        I::I32Const(0),
        I::GlobalSet(G_ERROR),
        I::I32Const(0),
        I::GlobalSet(G_THROWN),
    ];
    b.extend_from_slice(also);
    b.push(I::End);
    build(0, b)
}

fn alloc_fn() -> WFunction {
    let mut b = guard_u32(sum(&[I::GlobalGet(G_HEAP)], 7));
    b.extend([
        I::GlobalGet(G_HEAP),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::LocalTee(2),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(0),
        I::I32Add,
        I::LocalSet(3),
    ]);
    b.extend(reach(&sum(&[I::LocalGet(2), I::LocalGet(0)], 8)));
    b.extend([
        I::LocalGet(2),
        I::LocalGet(1),
        I::I32Store(ma(0, 2)),
        I::LocalGet(2),
        I::LocalGet(0),
        I::I32Store(ma(4, 2)),
        I::LocalGet(3),
        I::GlobalSet(G_HEAP),
        I::LocalGet(2),
        I::I32Const(8),
        I::I32Add,
        I::End,
    ]);
    build(2, b)
}

fn reserve_fn(fb: u32) -> WFunction {
    let past = 1i64 << 32;
    let mut b = vec![
        I::LocalGet(2),
        I::I64Const(past),
        I::LocalGet(2),
        I::I64Const(past),
        I::I64LtU,
        I::Select,
        I::LocalSet(2),
        I::LocalGet(2),
        I::LocalGet(0),
        I::I64Load32U(ma(4, 2)),
        I::I64GtU,
        I::If(BlockType::Empty),
        I::LocalGet(0),
        I::I64Load32U(ma(4, 2)),
        I::I64Const(1),
        I::I64Shl,
        I::LocalSet(4),
    ];
    for least in [I::LocalGet(2), I::I64Const(4)] {
        b.extend([
            I::LocalGet(4),
            least.clone(),
            I::LocalGet(4),
            least,
            I::I64GtU,
            I::Select,
            I::LocalSet(4),
        ]);
    }
    b.extend([
        I::LocalGet(4),
        I::LocalGet(1),
        I::I64ExtendI32U,
        I::I64Mul,
        I::Call(fb + F_SIZE),
        I::I32Const(TID_RAW),
        I::Call(fb + F_ALLOC),
        I::LocalSet(3),
        I::LocalGet(3),
        I::LocalGet(0),
        I::I32Load(ma(8, 2)),
        I::LocalGet(0),
        I::I32Load(ma(0, 2)),
        I::LocalGet(1),
        I::I32Mul,
        I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        },
        I::LocalGet(0),
        I::LocalGet(3),
        I::I32Store(ma(8, 2)),
        I::LocalGet(0),
        I::LocalGet(4),
        I::I64Store32(ma(4, 2)),
        I::End,
        I::End,
    ]);
    let mut f = WFunction::new([(1, ValType::I32), (1, ValType::I64)]);
    for i in &b {
        f.instruction(i);
    }
    f
}

fn fwd_fn() -> WFunction {
    build(
        3,
        vec![
            I::LocalGet(0),
            I::GlobalGet(G_FROM_LO),
            I::I32LtU,
            I::LocalGet(0),
            I::GlobalGet(G_FROM_HI),
            I::I32GeU,
            I::I32Or,
            I::If(BlockType::Empty),
            I::LocalGet(0),
            I::Return,
            I::End,
            I::LocalGet(0),
            I::I32Const(8),
            I::I32Sub,
            I::LocalTee(1),
            I::I32Load(ma(0, 2)),
            I::I32Const(TID_FWD),
            I::I32Eq,
            I::If(BlockType::Empty),
            I::LocalGet(1),
            I::I32Load(ma(4, 2)),
            I::Return,
            I::End,
            I::LocalGet(1),
            I::I32Load(ma(4, 2)),
            I::LocalSet(2),
            I::GlobalGet(G_TO),
            I::LocalTee(3),
            I::LocalGet(1),
            I::LocalGet(2),
            I::I32Const(8),
            I::I32Add,
            I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            },
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::LocalGet(2),
            I::I32Const(7),
            I::I32Add,
            I::I32Const(-8),
            I::I32And,
            I::I32Add,
            I::GlobalSet(G_TO),
            I::LocalGet(1),
            I::I32Const(TID_FWD),
            I::I32Store(ma(0, 2)),
            I::LocalGet(1),
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::I32Store(ma(4, 2)),
            I::LocalGet(3),
            I::I32Const(8),
            I::I32Add,
            I::End,
        ],
    )
}

fn gc_fn(fb: u32) -> WFunction {
    let mut b = vec![
        I::GlobalGet(G_LIVE_LO),
        I::LocalSet(1),
        I::GlobalGet(G_HEAP),
        I::LocalTee(2),
        I::LocalGet(1),
        I::I32Sub,
        I::LocalSet(3),
        I::GlobalGet(G_HEAP_BASE),
        I::LocalGet(3),
        I::I32Add,
        I::LocalGet(1),
        I::I32LeU,
        I::If(BlockType::Result(ValType::I32)),
        I::GlobalGet(G_HEAP_BASE),
        I::Else,
    ];
    b.extend(guard_u32(sum(&[I::LocalGet(2)], 7)));
    b.extend([
        I::LocalGet(2),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::End,
        I::LocalTee(4),
        I::LocalGet(3),
        I::I32Add,
        I::I32Const(16),
        I::I32Add,
        I::LocalSet(5),
    ]);
    b.extend(reach(&sum(&[I::LocalGet(4), I::LocalGet(3)], 16)));
    b.extend([
        I::LocalGet(1),
        I::GlobalSet(G_FROM_LO),
        I::LocalGet(2),
        I::GlobalSet(G_FROM_HI),
        I::LocalGet(4),
        I::GlobalSet(G_TO),
        I::LocalGet(0),
        I::Call(fb + F_FWD),
        I::LocalSet(6),
        I::LocalGet(4),
        I::LocalSet(5),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(5),
        I::GlobalGet(G_TO),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(5),
        I::I32Load(ma(0, 2)),
        I::LocalTee(7),
        I::If(BlockType::Empty),
        I::LocalGet(5),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(7),
        I::Call(fb + F_SCAN),
        I::End,
        I::LocalGet(5),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(5),
        I::I32Load(ma(4, 2)),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::LocalSet(5),
        I::Br(0),
        I::End,
        I::End,
        I::LocalGet(4),
        I::GlobalSet(G_LIVE_LO),
        I::GlobalGet(G_TO),
        I::GlobalSet(G_LIVE_HI),
        I::GlobalGet(G_TO),
        I::GlobalSet(G_HEAP),
        I::I32Const(0),
        I::GlobalSet(G_FROM_LO),
        I::I32Const(0),
        I::GlobalSet(G_FROM_HI),
        I::LocalGet(6),
        I::End,
    ]);
    build(7, b)
}

pub(crate) fn helpers(
    fb: u32,
    scan: WFunction,
    rscan: WFunction,
    also_reset: &[I<'static>],
) -> Vec<WFunction> {
    let mut out = vec![
        alloc_fn(),
        reserve_fn(fb),
        reset_fn(also_reset),
        fwd_fn(),
        scan,
        gc_fn(fb),
    ];
    out.extend(reloc_helpers(fb, rscan));
    out
}

pub(crate) fn string_fns(fb: u32) -> Vec<WFunction> {
    vec![realloc_fn(fb), utf8_fn(), lift_str_fn(fb)]
}

fn realloc_fn(fb: u32) -> WFunction {
    build(
        1,
        vec![
            I::LocalGet(2),
            I::I32Const(8),
            I::I32GtU,
            I::LocalGet(3),
            I::I32Const(MAX_BYTES),
            I::I32GtU,
            I::I32Or,
            I::If(BlockType::Empty),
            I::Unreachable,
            I::End,
            I::LocalGet(0),
            I::If(BlockType::Empty),
            I::LocalGet(0),
            I::I32Const(STR_HEAD),
            I::I32Sub,
            I::I32Load(ma(0, 2)),
            I::LocalGet(1),
            I::I32Ne,
            I::If(BlockType::Empty),
            I::Unreachable,
            I::End,
            I::LocalGet(3),
            I::LocalGet(1),
            I::I32LeU,
            I::If(BlockType::Empty),
            I::LocalGet(0),
            I::I32Const(STR_HEAD),
            I::I32Sub,
            I::LocalGet(3),
            I::I32Store(ma(0, 2)),
            I::LocalGet(0),
            I::Return,
            I::End,
            I::End,
            I::LocalGet(3),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::I32Const(TID_RAW),
            I::Call(fb + F_ALLOC),
            I::LocalTee(4),
            I::LocalGet(3),
            I::I32Store(ma(0, 2)),
            I::LocalGet(4),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::LocalSet(4),
            I::LocalGet(0),
            I::If(BlockType::Empty),
            I::LocalGet(4),
            I::LocalGet(0),
            I::LocalGet(1),
            I::MemoryCopy {
                src_mem: 0,
                dst_mem: 0,
            },
            I::End,
            I::LocalGet(4),
            I::End,
        ],
    )
}

fn utf8_lead(n: i32, mask: i32, min: i32) -> Vec<I<'static>> {
    vec![
        I::I32Const(n),
        I::LocalSet(5),
        I::LocalGet(4),
        I::I32Const(mask),
        I::I32And,
        I::LocalSet(6),
        I::I32Const(min),
        I::LocalSet(7),
    ]
}

fn utf8_ascii_run() -> Vec<I<'static>> {
    vec![
        I::LocalGet(0),
        I::LocalSet(2),
        I::LocalGet(0),
        I::LocalGet(1),
        I::I32Add,
        I::LocalSet(3),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(2),
        I::LocalGet(3),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(3),
        I::LocalGet(2),
        I::I32Sub,
        I::I32Const(8),
        I::I32GeU,
        I::If(BlockType::Empty),
        I::LocalGet(2),
        I::I64Load(ma(0, 0)),
        I::I64Const(0x8080_8080_8080_8080_u64.cast_signed()),
        I::I64And,
        I::I64Eqz,
        I::If(BlockType::Empty),
        I::LocalGet(2),
        I::I32Const(8),
        I::I32Add,
        I::LocalSet(2),
        I::LocalGet(8),
        I::I32Const(8),
        I::I32Add,
        I::LocalSet(8),
        I::Br(2),
        I::End,
        I::End,
        I::LocalGet(2),
        I::I32Load8U(ma(0, 0)),
        I::LocalTee(4),
        I::I32Const(0x80),
        I::I32LtU,
        I::If(BlockType::Empty),
        I::LocalGet(2),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(2),
        I::LocalGet(8),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(8),
        I::Br(1),
        I::End,
    ]
}

const NO_TEXT: i32 = -1;

fn utf8_fn() -> WFunction {
    let mut b = utf8_ascii_run();
    b.extend(no_text_if(vec![
        I::LocalGet(4),
        I::I32Const(0xc2),
        I::I32LtU,
        I::LocalGet(4),
        I::I32Const(0xf5),
        I::I32GeU,
        I::I32Or,
    ]));
    b.extend([
        I::LocalGet(4),
        I::I32Const(0xe0),
        I::I32LtU,
        I::If(BlockType::Empty),
    ]);
    b.extend(utf8_lead(1, 0x1f, 0x80));
    b.extend([
        I::Else,
        I::LocalGet(4),
        I::I32Const(0xf0),
        I::I32LtU,
        I::If(BlockType::Empty),
    ]);
    b.extend(utf8_lead(2, 0x0f, 0x800));
    b.push(I::Else);
    b.extend(utf8_lead(3, 0x07, 0x10000));
    b.extend([
        I::End,
        I::End,
        I::LocalGet(8),
        I::I32Const(1),
        I::I32Add,
        I::LocalGet(5),
        I::I32Const(3),
        I::I32Eq,
        I::I32Add,
        I::LocalSet(8),
    ]);
    b.extend(no_text_if(vec![
        I::LocalGet(3),
        I::LocalGet(2),
        I::I32Sub,
        I::LocalGet(5),
        I::I32LeU,
    ]));
    b.extend(utf8_tail());
    b.extend([I::Br(0), I::End, I::End]);
    b.extend(trap_if(vec![
        I::LocalGet(8),
        I::I32Const(MAX_UNITS),
        I::I32GtU,
    ]));
    b.extend([I::LocalGet(8), I::End]);
    build(7, b)
}

fn trap_if(mut cond: Vec<I<'static>>) -> Vec<I<'static>> {
    cond.extend([I::If(BlockType::Empty), I::Unreachable, I::End]);
    cond
}

fn no_text_if(mut cond: Vec<I<'static>>) -> Vec<I<'static>> {
    cond.extend([
        I::If(BlockType::Empty),
        I::I32Const(NO_TEXT),
        I::Return,
        I::End,
    ]);
    cond
}

fn units_of(fb: u32, text: u32) -> Vec<I<'static>> {
    vec![
        I::Call(fb + F_UTF8),
        I::I32Store(ma(4, 2)),
        I::LocalGet(text),
        I::I32Load(ma(4, 2)),
        I::I32Const(NO_TEXT),
        I::I32Eq,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
    ]
}

fn utf8_tail() -> Vec<I<'static>> {
    let mut b = vec![
        I::Loop(BlockType::Empty),
        I::LocalGet(2),
        I::I32Const(1),
        I::I32Add,
        I::LocalTee(2),
        I::I32Load8U(ma(0, 0)),
        I::LocalTee(4),
        I::I32Const(0xc0),
        I::I32And,
        I::I32Const(0x80),
        I::I32Ne,
        I::If(BlockType::Empty),
        I::I32Const(NO_TEXT),
        I::Return,
        I::End,
        I::LocalGet(6),
        I::I32Const(6),
        I::I32Shl,
        I::LocalGet(4),
        I::I32Const(0x3f),
        I::I32And,
        I::I32Or,
        I::LocalSet(6),
        I::LocalGet(5),
        I::I32Const(1),
        I::I32Sub,
        I::LocalTee(5),
        I::BrIf(0),
        I::End,
        I::LocalGet(2),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(2),
    ];
    b.extend(no_text_if(vec![
        I::LocalGet(6),
        I::LocalGet(7),
        I::I32LtU,
        I::LocalGet(6),
        I::I32Const(0x10ffff),
        I::I32GtU,
        I::I32Or,
        I::LocalGet(6),
        I::I32Const(-0x800),
        I::I32And,
        I::I32Const(0xd800),
        I::I32Eq,
        I::I32Or,
    ]));
    b
}

fn copy_in(fb: u32, from: u32, len: u32, q: u32) -> Vec<I<'static>> {
    let mut out = vec![
        I::LocalGet(len),
        I::I32Const(STR_HEAD),
        I::I32Add,
        I::I32Const(TID_RAW),
        I::Call(fb + F_ALLOC),
        I::LocalTee(q),
        I::LocalGet(len),
        I::I32Store(ma(0, 2)),
        I::LocalGet(q),
        I::I32Const(STR_HEAD),
        I::I32Add,
        I::LocalGet(from),
        I::LocalGet(len),
        I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        },
        I::LocalGet(q),
        I::LocalGet(q),
        I::I32Const(STR_HEAD),
        I::I32Add,
        I::LocalGet(len),
    ];
    out.extend(units_of(fb, q));
    out.push(I::LocalGet(q));
    out
}

fn in_inbox(p: u32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(p),
        I::GlobalGet(G_INBOX),
        I::I32Sub,
        I::GlobalGet(G_INBOX_LEN),
        I::I32LtU,
    ]
}

fn room_after(p: u32) -> Vec<I<'static>> {
    vec![
        I::GlobalGet(G_INBOX_LEN),
        I::LocalGet(p),
        I::GlobalGet(G_INBOX),
        I::I32Sub,
        I::I32Sub,
    ]
}

fn lift_str_fn(fb: u32) -> WFunction {
    let mut b = vec![
        I::LocalGet(1),
        I::I32Const(MAX_BYTES),
        I::I32GtU,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
    ];
    b.extend(in_inbox(0));
    b.push(I::If(BlockType::Result(ValType::I32)));
    b.push(I::LocalGet(1));
    b.extend(room_after(0));
    b.extend([I::I32GtU, I::If(BlockType::Empty), I::Unreachable, I::End]);
    b.extend(copy_in(fb, 0, 1, 2));
    b.extend([
        I::Else,
        I::LocalGet(0),
        I::I32Const(STR_HEAD),
        I::I32LtU,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
        I::LocalGet(0),
        I::I32Const(STR_HEAD),
        I::I32Sub,
        I::LocalTee(2),
        I::I32Load(ma(0, 2)),
        I::LocalGet(1),
        I::I32Ne,
        I::If(BlockType::Empty),
        I::Unreachable,
        I::End,
        I::LocalGet(2),
        I::LocalGet(0),
        I::LocalGet(1),
    ]);
    b.extend(units_of(fb, 2));
    b.extend([I::LocalGet(2), I::End, I::End]);
    build(1, b)
}

pub(crate) fn sret_fn() -> WFunction {
    build(
        0,
        vec![
            I::I32Const(RET_AREA),
            I::LocalGet(0),
            I::I32Const(STR_HEAD),
            I::I32Add,
            I::I32Store(ma(0, 2)),
            I::I32Const(RET_AREA),
            I::LocalGet(0),
            I::I32Load(ma(0, 2)),
            I::I32Store(ma(4, 2)),
            I::I32Const(RET_AREA),
            I::End,
        ],
    )
}

fn cheney((start, p, tid): (u32, u32, u32), fb: u32, each: Vec<I<'static>>) -> Vec<I<'static>> {
    let mut b = vec![
        I::LocalGet(start),
        I::LocalSet(p),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(p),
        I::GlobalGet(G_TO),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(p),
        I::I32Load(ma(0, 2)),
        I::LocalTee(tid),
        I::If(BlockType::Empty),
    ];
    b.extend(each);
    b.extend([
        I::LocalGet(p),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(tid),
        I::Call(fb + F_SCAN),
        I::End,
        I::LocalGet(p),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(p),
        I::I32Load(ma(4, 2)),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::LocalSet(p),
        I::Br(0),
        I::End,
        I::End,
    ]);
    b
}

fn align8(v: Vec<I<'static>>) -> Vec<I<'static>> {
    let mut v = v;
    v.extend([I::I32Const(7), I::I32Add, I::I32Const(-8), I::I32And]);
    v
}

pub(crate) fn hold_fns(fb: u32, any_changes: bool) -> Vec<WFunction> {
    vec![hold_fn(fb, any_changes), compact_fn(fb)]
}

pub(crate) fn first_with_place(site: u32) -> [I<'static>; 6] {
    [
        I::I32Const(!CHANGES),
        I::I32And,
        I::LocalGet(site),
        I::I32Const(1 << KIND_BITS),
        I::I32GeU,
        I::Select,
    ]
}

#[derive(Clone, Copy)]
struct Move {
    roots: u32,
    n: u32,
    start: u32,
    i: u32,
    p: u32,
    tid: u32,
    len: u32,
}

const MOVE: Move = Move {
    roots: 0,
    n: 1,
    start: 2,
    i: 3,
    p: 4,
    tid: 5,
    len: 6,
};

fn hold_fn(fb: u32, any_changes: bool) -> WFunction {
    let m = Move { roots: 7, ..MOVE };
    let mut b = vec![
        I::GlobalGet(G_HEAP_BASE),
        I::GlobalSet(G_FROM_LO),
        I::GlobalGet(G_HEAP),
        I::GlobalSet(G_FROM_HI),
    ];
    b.extend(guard_u32(sum(&[I::GlobalGet(G_HEAP)], 7)));
    b.extend(align8(vec![I::GlobalGet(G_HEAP)]));
    b.push(I::LocalSet(m.start));
    let mut end = wide(I::LocalGet(m.start)).to_vec();
    end.extend(wide(I::GlobalGet(G_HEAP)));
    end.extend(wide(I::GlobalGet(G_HEAP_BASE)));
    end.extend([I::I64Sub, I::I64Add]);
    end.extend(wide(I::LocalGet(m.n)));
    end.extend([
        I::I64Const(2),
        I::I64Shl,
        I::I64Add,
        I::I64Const(24),
        I::I64Add,
    ]);
    b.extend(reach(&end));
    b.extend([
        I::LocalGet(m.start),
        I::I32Const(TID_RAW),
        I::I32Store(ma(0, 2)),
        I::LocalGet(m.start),
        I::LocalGet(m.n),
        I::I32Const(2),
        I::I32Shl,
        I::I32Store(ma(4, 2)),
        I::LocalGet(m.start),
        I::I32Const(8),
        I::I32Add,
        I::LocalTee(m.roots),
    ]);
    b.extend(align8(vec![I::LocalGet(m.n), I::I32Const(2), I::I32Shl]));
    b.extend([I::I32Add, I::GlobalSet(G_TO)]);
    let done = if any_changes { 8 } else { m.start };
    if any_changes {
        b.extend([I::LocalGet(m.start), I::LocalSet(done)]);
        b.extend(functions_first(fb, m, (done, 9)));
    }
    b.extend(forward_roots(fb, MOVE.roots, m));
    b.extend(settle(fb, m, done, G_HEAP_BASE));
    b.extend([
        I::LocalGet(m.roots),
        I::LocalGet(m.start),
        I::I32Sub,
        I::GlobalGet(G_HEAP_BASE),
        I::I32Add,
    ]);
    b.extend(place_end(fb, m.len, G_HEAP_BASE));
    b.extend([I::End]);
    build(if any_changes { 8 } else { 6 }, b)
}

fn functions_first(fb: u32, m: Move, (done, f): (u32, u32)) -> Vec<I<'static>> {
    let mut b = vec![
        I::I32Const(0),
        I::LocalSet(m.i),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(m.i),
        I::LocalGet(m.n),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(MOVE.roots),
        I::LocalGet(m.i),
        I::I32Const(2),
        I::I32Shl,
        I::I32Add,
        I::I32Load(ma(0, 2)),
        I::LocalTee(f),
        I::I32Const(8),
        I::I32Sub,
        I::I32Load(ma(0, 2)),
        I::I32Const(ENV_TID),
        I::I32GeS,
        I::If(BlockType::Empty),
        I::LocalGet(f),
        I::Call(fb + F_FWD),
        I::Drop,
    ];
    let mut stop = vec![
        I::LocalGet(m.tid),
        I::I32Const(ENV_TID),
        I::I32GeS,
        I::If(BlockType::Empty),
        I::LocalGet(m.p),
        I::I32Load(ma(8 + ENV_MARK, 2)),
        I::I32Const(0),
        I::I32LtS,
        I::If(BlockType::Empty),
        I::LocalGet(f),
        I::I32Load(ma(ENV_MARK, 2)),
        I::LocalTee(f),
        I::LocalGet(m.p),
        I::I32Load(ma(8 + ENV_MARK, 2)),
    ];
    stop.extend(first_with_place(f));
    stop.extend([I::GlobalSet(G_SITE), I::Unreachable, I::End, I::End]);
    b.extend(cheney((done, m.p, m.tid), fb, stop));
    b.extend([
        I::LocalGet(m.p),
        I::LocalSet(done),
        I::End,
        I::LocalGet(m.i),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(m.i),
        I::Br(0),
        I::End,
        I::End,
    ]);
    b
}

fn compact_fn(fb: u32) -> WFunction {
    let m = MOVE;
    let mut b = from_held(m.start, m.p);
    b.extend(forward_roots(fb, m.roots, m));
    b.extend(settle(fb, m, m.start, G_HELD_LO));
    b.extend(place_end(fb, m.len, G_HELD_LO));
    b.extend([I::End]);
    build(5, b)
}

fn forward_roots(fb: u32, from: u32, m: Move) -> Vec<I<'static>> {
    vec![
        I::I32Const(0),
        I::LocalSet(m.i),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(m.i),
        I::LocalGet(m.n),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(m.roots),
        I::LocalGet(m.i),
        I::I32Const(2),
        I::I32Shl,
        I::I32Add,
        I::LocalGet(from),
        I::LocalGet(m.i),
        I::I32Const(2),
        I::I32Shl,
        I::I32Add,
        I::I32Load(ma(0, 2)),
        I::Call(fb + F_FWD),
        I::I32Store(ma(0, 2)),
        I::LocalGet(m.i),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(m.i),
        I::Br(0),
        I::End,
        I::End,
    ]
}

fn settle(fb: u32, m: Move, done: u32, to: u32) -> Vec<I<'static>> {
    let mut b = cheney((done, m.p, m.tid), fb, vec![]);
    b.extend([
        I::GlobalGet(G_TO),
        I::LocalGet(m.start),
        I::I32Sub,
        I::LocalSet(m.len),
        I::I32Const(0),
        I::GlobalSet(G_RMODE),
        I::LocalGet(m.start),
        I::GlobalSet(G_RLO),
        I::GlobalGet(G_TO),
        I::GlobalSet(G_RHI),
        I::GlobalGet(G_TO),
        I::LocalSet(m.i),
    ]);
    b.extend(walk(m.start, m.i, m.p, m.tid, fb));
    b.extend(rebase(m, to));
    b.extend([
        I::GlobalGet(to),
        I::LocalGet(m.start),
        I::LocalGet(m.len),
        I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        },
        I::I32Const(1),
        I::GlobalSet(G_RMODE),
        I::GlobalGet(to),
        I::GlobalSet(G_RBASE),
        I::GlobalGet(to),
        I::LocalGet(m.len),
        I::I32Add,
        I::LocalSet(m.i),
        I::GlobalGet(to),
        I::LocalSet(m.p),
    ]);
    b.extend(walk(m.p, m.i, m.p, m.tid, fb));
    b.extend([
        I::I32Const(0),
        I::GlobalSet(G_RMODE),
        I::I32Const(0),
        I::GlobalSet(G_FROM_LO),
        I::I32Const(0),
        I::GlobalSet(G_FROM_HI),
    ]);
    b
}

fn place_end(fb: u32, len: u32, to: u32) -> Vec<I<'static>> {
    let mut b = guard_u32(sum(&[I::GlobalGet(to), I::LocalGet(len)], 7));
    b.extend(align8(vec![I::GlobalGet(to), I::LocalGet(len), I::I32Add]));
    b.extend([I::GlobalSet(G_HEAP_BASE), I::Call(fb + F_RESET)]);
    b
}

fn rebase(m: Move, to: u32) -> Vec<I<'static>> {
    vec![
        I::I32Const(0),
        I::LocalSet(m.i),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(m.i),
        I::LocalGet(m.n),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(m.roots),
        I::LocalGet(m.i),
        I::I32Const(2),
        I::I32Shl,
        I::I32Add,
        I::LocalTee(m.p),
        I::I32Load(ma(0, 2)),
        I::LocalTee(m.tid),
        I::LocalGet(m.start),
        I::I32GeU,
        I::LocalGet(m.tid),
        I::LocalGet(m.start),
        I::LocalGet(m.len),
        I::I32Add,
        I::I32LtU,
        I::I32And,
        I::If(BlockType::Empty),
        I::LocalGet(m.p),
        I::LocalGet(m.tid),
        I::LocalGet(m.start),
        I::I32Sub,
        I::GlobalGet(to),
        I::I32Add,
        I::I32Store(ma(0, 2)),
        I::End,
        I::LocalGet(m.i),
        I::I32Const(1),
        I::I32Add,
        I::LocalSet(m.i),
        I::Br(0),
        I::End,
        I::End,
    ]
}

fn from_held(start: u32, end: u32) -> Vec<I<'static>> {
    let mut b = vec![
        I::GlobalGet(G_HELD_LO),
        I::GlobalSet(G_FROM_LO),
        I::GlobalGet(G_HEAP_BASE),
        I::GlobalSet(G_FROM_HI),
    ];
    b.extend(guard_u32(sum(&[I::GlobalGet(G_HEAP)], 7)));
    b.extend(align8(vec![I::GlobalGet(G_HEAP)]));
    b.extend([
        I::LocalTee(start),
        I::GlobalSet(G_TO),
        I::LocalGet(start),
        I::GlobalGet(G_HEAP_BASE),
        I::GlobalGet(G_HELD_LO),
        I::I32Sub,
        I::I32Add,
        I::I32Const(16),
        I::I32Add,
        I::LocalSet(end),
    ]);
    let mut held = wide(I::LocalGet(start)).to_vec();
    held.extend(wide(I::GlobalGet(G_HEAP_BASE)));
    held.extend(wide(I::GlobalGet(G_HELD_LO)));
    held.extend([I::I64Sub, I::I64Add, I::I64Const(16), I::I64Add]);
    b.extend(reach(&held));
    b
}

pub(crate) fn thaw_fn(fb: u32) -> WFunction {
    let (p, start, end, q, tid, n) = (0, 1, 2, 3, 4, 5);
    let mut b = vec![
        I::LocalGet(p),
        I::GlobalGet(G_HELD_LO),
        I::I32LtU,
        I::LocalGet(p),
        I::GlobalGet(G_HEAP_BASE),
        I::I32GeU,
        I::I32Or,
        I::If(BlockType::Empty),
        I::LocalGet(p),
        I::Return,
        I::End,
    ];
    b.extend(from_held(start, end));
    b.extend([I::LocalGet(p), I::Call(fb + F_FWD), I::LocalSet(n)]);
    b.extend(cheney((start, q, tid), fb, vec![]));
    b.extend([
        I::GlobalGet(G_TO),
        I::GlobalSet(G_HEAP),
        I::GlobalGet(G_HELD_LO),
        I::LocalSet(q),
        I::Block(BlockType::Empty),
        I::Loop(BlockType::Empty),
        I::LocalGet(q),
        I::GlobalGet(G_HEAP_BASE),
        I::I32GeU,
        I::BrIf(1),
        I::LocalGet(q),
        I::I32Load(ma(0, 2)),
        I::I32Const(TID_FWD),
        I::I32Eq,
        I::If(BlockType::Empty),
        I::LocalGet(q),
        I::LocalGet(q),
        I::I32Load(ma(4, 2)),
        I::I32Const(8),
        I::I32Sub,
        I::I64Load(ma(0, 3)),
        I::I64Store(ma(0, 3)),
        I::End,
        I::LocalGet(q),
        I::I32Const(8),
        I::I32Add,
        I::LocalGet(q),
        I::I32Load(ma(4, 2)),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::LocalSet(q),
        I::Br(0),
        I::End,
        I::End,
        I::I32Const(0),
        I::GlobalSet(G_FROM_LO),
        I::I32Const(0),
        I::GlobalSet(G_FROM_HI),
        I::LocalGet(n),
        I::End,
    ]);
    build(5, b)
}
