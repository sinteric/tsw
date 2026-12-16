use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::casedata::{BLOCKS, CLASS, EXTRA, LOWER, UPPER};
use crate::layout::{F_CCLASS, F_CLOOK, F_CMAP, F_CPAT, F_SIGMA, ma};
use crate::strops::{B, MAX_UNITS, i32s};

const MULTI: i32 = 0x4000_0000;
const CAPITAL_SIGMA: i32 = 0x3a3;
const SMALL_SIGMA: i32 = 0x3c3;
const FINAL_SIGMA: i32 = 0x3c2;

pub(crate) struct Tables {
    lower: i32,
    upper: i32,
    class: i32,
    blocks: i32,
    extra: i32,
}

pub(crate) fn place(data: &mut Vec<u8>) -> Tables {
    while !data.len().is_multiple_of(8) {
        data.push(0);
    }
    let mut put = |words: &[u32]| {
        let at = data.len() as i32;
        for w in words {
            data.extend_from_slice(&w.to_le_bytes());
        }
        at
    };
    let lower = put(&LOWER);
    let upper = put(&UPPER);
    let class = put(&CLASS);
    let blocks = put(&BLOCKS);
    let extra = data.len() as i32;
    data.extend_from_slice(&EXTRA);
    Tables {
        lower,
        upper,
        class,
        blocks,
        extra,
    }
}

fn entries(words: &[u32]) -> i32 {
    (words.len() / 2) as i32
}

fn last_at_most(f: &mut B, tab: u32, key: u32, lo: u32, hi: u32, mid: u32) {
    f.open();
    f.g(lo).g(hi).i(I::I32GeU).i(I::BrIf(1));
    f.g(lo).g(hi).i(I::I32Add).k(1).i(I::I32ShrU).s(mid);
    f.g(tab).g(mid).k(3).i(I::I32Shl).i(I::I32Add);
    f.i(I::I32Load(ma(0, 2))).k(0x1f_ffff).i(I::I32And);
    f.g(key).i(I::I32LeU);
    f.i(I::If(BlockType::Empty));
    f.g(mid).k(1).i(I::I32Add).s(lo);
    f.i(I::Else);
    f.g(mid).s(hi);
    f.end().close();
    f.g(lo).i(I::I32Eqz).when();
}

fn look(t: &Tables) -> WFunction {
    let (cp, up, tab, lo, hi, mid, w0, k) = (0, 1, 2, 3, 4, 5, 6, 7);
    let mut f = B::default();
    f.g(cp).k(0x2_0000).i(I::I32GeU).ret_if(cp);
    f.k(t.blocks)
        .g(cp)
        .k(13)
        .i(I::I32ShrU)
        .k(2)
        .i(I::I32Shl)
        .i(I::I32Add);
    f.i(I::I32Load(ma(0, 2)))
        .g(cp)
        .k(8)
        .i(I::I32ShrU)
        .i(I::I32ShrU);
    f.k(1).i(I::I32And).i(I::I32Eqz).ret_if(cp);
    f.g(up).i(I::If(BlockType::Result(ValType::I32)));
    f.k(t.upper).i(I::Else).k(t.lower).end().s(tab);
    f.g(up).i(I::If(BlockType::Result(ValType::I32)));
    f.k(entries(&UPPER))
        .i(I::Else)
        .k(entries(&LOWER))
        .end()
        .s(hi);
    last_at_most(&mut f, tab, cp, lo, hi, mid);
    f.g(cp).i(I::Return).end();
    f.g(tab)
        .g(lo)
        .k(1)
        .i(I::I32Sub)
        .k(3)
        .i(I::I32Shl)
        .i(I::I32Add)
        .s(tab);
    f.g(tab).i(I::I32Load(ma(0, 2))).s(w0);
    f.g(cp).g(w0).k(0x1f_ffff).i(I::I32And).i(I::I32Sub).s(k);
    f.g(w0).k(0).i(I::I32LtS).when();
    f.g(k).k(1).i(I::I32And).when().g(cp).i(I::Return).end();
    f.g(k).k(1).i(I::I32ShrU).s(k);
    f.end();
    f.g(k).g(w0).k(21).i(I::I32ShrU).k(0x3ff).i(I::I32And);
    f.i(I::I32GeU).when().g(cp).i(I::Return).end();
    f.g(tab).i(I::I32Load(ma(4, 2))).s(k);
    f.g(k).k(30).i(I::I32ShrS).k(1).i(I::I32Eq).ret_if(k);
    f.g(cp).g(k).i(I::I32Add);
    f.done(&i32s(6))
}

fn class(t: &Tables) -> WFunction {
    let (cp, lo, hi, mid, tab) = (0, 1, 2, 3, 4);
    let mut f = B::default();
    f.k(t.class).s(tab).k(entries(&CLASS)).s(hi);
    last_at_most(&mut f, tab, cp, lo, hi, mid);
    f.k(0).i(I::Return).end();
    f.g(tab)
        .g(lo)
        .k(1)
        .i(I::I32Sub)
        .k(3)
        .i(I::I32Shl)
        .i(I::I32Add)
        .i(I::I32Load(ma(4, 2)))
        .s(mid);
    f.g(cp)
        .g(mid)
        .k(0x7fff_ffff)
        .i(I::I32And)
        .i(I::I32GtU)
        .when();
    f.k(0).i(I::Return).end();
    f.g(mid).k(31).i(I::I32ShrU).k(1).i(I::I32Add);
    f.done(&i32s(4))
}

fn sigma(fb: u32) -> WFunction {
    let (s, at, k, n, c, b) = (0, 1, 2, 3, 4, 5);
    let mut f = B::default();
    f.g(at).s(k);
    f.open();
    f.g(k).i(I::I32Eqz).when().k(0).i(I::Return).end();
    f.g(k).k(1).i(I::I32Sub).s(k);
    f.open();
    f.byte(s, k).lead().i(I::BrIf(1));
    f.g(k).k(1).i(I::I32Sub).s(k).close();
    f.g(s).g(k).call(fb, F_CPAT).call(fb, F_CCLASS).t(c);
    f.k(2).i(I::I32Eq).i(I::BrIf(0));
    f.g(c).i(I::I32Eqz).when().k(0).i(I::Return).end();
    f.i(I::Br(1)).end().end();
    f.len(s).s(n);
    f.g(at).k(2).i(I::I32Add).s(k);
    f.open();
    f.g(k).g(n).i(I::I32GeU).when().k(1).i(I::Return).end();
    f.g(s).g(k).call(fb, F_CPAT).call(fb, F_CCLASS).t(c);
    f.k(2).i(I::I32Eq).when();
    f.byte(s, k).s(b).g(k).char_len(b).i(I::I32Add).s(k);
    f.i(I::Br(1)).end();
    f.g(c).i(I::I32Eqz).i(I::Return);
    f.end().end();
    f.i(I::Unreachable);
    f.done(&i32s(4))
}

fn map(fb: u32) -> WFunction {
    let (s, at, cp, up) = (0, 1, 2, 3);
    let mut f = B::default();
    f.g(cp)
        .k(CAPITAL_SIGMA)
        .i(I::I32Eq)
        .g(up)
        .i(I::I32Eqz)
        .i(I::I32And);
    f.when().k(FINAL_SIGMA).k(SMALL_SIGMA);
    f.g(s)
        .g(at)
        .call(fb, F_SIGMA)
        .i(I::Select)
        .i(I::Return)
        .end();
    f.g(cp).g(up).call(fb, F_CLOOK);
    f.done(&[])
}

fn units_of(f: &mut B, r: u32) {
    f.g(r).k(24).i(I::I32ShrU).k(0x3f).i(I::I32And);
    f.k(1).g(r).k(0x1_0000).i(I::I32GeU).i(I::I32Add);
    f.g(r).k(MULTI).i(I::I32GeU).i(I::Select);
}

fn bytes_of(f: &mut B, r: u32) {
    f.g(r).k(16).i(I::I32ShrU).k(0xff).i(I::I32And);
    f.k(1);
    for edge in [0x80, 0x800, 0x1_0000] {
        f.g(r).k(edge).i(I::I32GeU).i(I::I32Add);
    }
    f.g(r).k(MULTI).i(I::I32GeU).i(I::Select);
}

fn put(f: &mut B, w: u32, r: u32, off: u32, shift: i32, mask: i32, tag: i32) {
    f.g(w).g(r);
    if shift > 0 {
        f.k(shift).i(I::I32ShrU);
    }
    f.k(mask).i(I::I32And).k(tag).i(I::I32Or);
    f.i(I::I32Store8(ma(off, 0)));
}

fn encode(f: &mut B, w: u32, r: u32) {
    f.g(r).k(0x80).i(I::I32LtU).i(I::If(BlockType::Empty));
    put(f, w, r, 0, 0, 0x7f, 0);
    f.i(I::Else).g(r).k(0x800).i(I::I32LtU);
    f.i(I::If(BlockType::Empty));
    put(f, w, r, 0, 6, 0x1f, 0xc0);
    put(f, w, r, 1, 0, 0x3f, 0x80);
    f.i(I::Else).g(r).k(0x1_0000).i(I::I32LtU);
    f.i(I::If(BlockType::Empty));
    put(f, w, r, 0, 12, 0x0f, 0xe0);
    put(f, w, r, 1, 6, 0x3f, 0x80);
    put(f, w, r, 2, 0, 0x3f, 0x80);
    f.i(I::Else);
    put(f, w, r, 0, 18, 0x07, 0xf0);
    put(f, w, r, 1, 12, 0x3f, 0x80);
    put(f, w, r, 2, 6, 0x3f, 0x80);
    put(f, w, r, 3, 0, 0x3f, 0x80);
    f.end().end().end();
}

fn ascii_changes(f: &mut B, b: u32, up: u32) {
    f.g(b).g(up).i(I::If(BlockType::Result(ValType::I32)));
    f.k(i32::from(b'a')).i(I::Else).k(i32::from(b'A')).end();
    f.i(I::I32Sub).k(26).i(I::I32LtU);
}

const HI: i64 = 0x8080_8080_8080_8080_u64 as i64;

fn word(f: &mut B, s: u32, i: u32, n: u32, x: u32, j: u32) {
    f.g(n).g(i).i(I::I32Sub).k(8).i(I::I32GeU);
    f.i(I::If(BlockType::Result(ValType::I32)));
    f.g(i).i(I::Else).g(n).k(8).i(I::I32Sub).end().s(j);
    f.g(n).k(8).i(I::I32GeU);
    f.i(I::If(BlockType::Result(ValType::I32)));
    f.g(s).g(j).i(I::I32Add).i(I::I64Load(ma(8, 0))).t(x);
    f.k64(HI).i(I::I64And).i(I::I64Eqz);
    f.i(I::Else).k(0).end();
}

fn plain3(f: &mut B, t: &Tables, s: u32, i: u32, b: u32, k: u32) {
    f.g(b).k(0xf0).i(I::I32And).k(0xe0).i(I::I32Eq);
    f.i(I::If(BlockType::Result(ValType::I32)));
    f.g(b).k(0x0f).i(I::I32And).k(4).i(I::I32Shl);
    f.g(s).g(i).i(I::I32Add).i(I::I32Load8U(ma(9, 0)));
    f.k(0x3f).i(I::I32And).k(2).i(I::I32ShrU).i(I::I32Or).s(k);
    f.k(t.blocks)
        .g(k)
        .k(5)
        .i(I::I32ShrU)
        .k(2)
        .i(I::I32Shl)
        .i(I::I32Add);
    f.i(I::I32Load(ma(0, 2)))
        .g(k)
        .i(I::I32ShrU)
        .k(1)
        .i(I::I32And)
        .i(I::I32Eqz);
    f.i(I::Else).k(0).end();
}

fn word_changes(f: &mut B, x: u32, up: u32) {
    f.g(x).k64(0x1f1f_1f1f_1f1f_1f1f).k64(0x3f3f_3f3f_3f3f_3f3f);
    f.g(up).i(I::Select).i(I::I64Add);
    f.g(x).k64(0x0505_0505_0505_0505).k64(0x2525_2525_2525_2525);
    f.g(up).i(I::Select).i(I::I64Add).k64(-1).i(I::I64Xor);
    f.i(I::I64And).k64(HI).i(I::I64And);
}

fn measure(f: &mut B, fb: u32, t: &Tables) {
    let (s, up, n, i, u, tot, ch, b, r, m, x, acc, j) = (0, 1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13, 14);
    f.open();
    f.g(i).g(n).i(I::I32GeU).i(I::BrIf(1));
    f.byte(s, i).t(b).k(0x80).i(I::I32LtU);
    f.i(I::If(BlockType::Empty));
    word(f, s, i, n, x, j);
    f.i(I::If(BlockType::Empty));
    f.g(acc);
    word_changes(f, x, up);
    f.i(I::I64Or).s(acc);
    f.g(j).k(8).i(I::I32Add).g(i).i(I::I32Sub).s(r);
    for l in [u, tot, i] {
        f.inc(l, r);
    }
    f.i(I::Else);
    ascii_changes(f, b, up);
    f.g(ch).i(I::I32Or).s(ch);
    f.add1(u).add1(tot).add1(i);
    f.end();
    f.i(I::Else);
    plain3(f, t, s, i, b, m);
    f.i(I::If(BlockType::Empty));
    f.add1(u)
        .k(3)
        .g(tot)
        .i(I::I32Add)
        .s(tot)
        .k(3)
        .g(i)
        .i(I::I32Add)
        .s(i);
    f.i(I::Else);
    f.g(s)
        .g(i)
        .g(s)
        .g(i)
        .call(fb, F_CPAT)
        .t(m)
        .g(up)
        .call(fb, F_CMAP)
        .t(r);
    f.g(m).i(I::I32Ne).g(ch).i(I::I32Or).s(ch);
    units_of(f, r);
    f.g(u).i(I::I32Add).s(u);
    bytes_of(f, r);
    f.g(tot).i(I::I32Add).s(tot);
    f.g(i).char_len(b).i(I::I32Add).s(i);
    f.end();
    f.end().close();
}

fn write(f: &mut B, fb: u32, t: &Tables) {
    let (s, up, n, i, b, r, w, m, x, j) = (0, 1, 2, 3, 7, 8, 10, 11, 12, 14);
    f.open();
    f.g(i).g(n).i(I::I32GeU).i(I::BrIf(1));
    f.byte(s, i).t(b).k(0x80).i(I::I32LtU);
    f.i(I::If(BlockType::Empty));
    word(f, s, i, n, x, j);
    f.i(I::If(BlockType::Empty));
    f.g(w).g(i).i(I::I32Sub).g(j).i(I::I32Add).g(x);
    word_changes(f, x, up);
    f.k64(2).i(I::I64ShrU).i(I::I64Xor).i(I::I64Store(ma(0, 0)));
    f.g(j).k(8).i(I::I32Add).g(i).i(I::I32Sub).s(r);
    f.inc(w, r).inc(i, r);
    f.i(I::Else);
    ascii_changes(f, b, up);
    f.k(5).i(I::I32Shl).s(m);
    f.g(w).g(b).k(0).g(m).i(I::I32Sub).g(m).g(up).i(I::Select);
    f.i(I::I32Add).i(I::I32Store8(ma(0, 0)));
    f.add1(w).add1(i);
    f.end();
    f.i(I::Else);
    plain3(f, t, s, i, b, m);
    f.i(I::If(BlockType::Empty));
    f.g(w).g(s).g(i).i(I::I32Add).i(I::I32Load16U(ma(8, 0)));
    f.i(I::I32Store16(ma(0, 0)));
    f.g(w).g(s).g(i).i(I::I32Add).i(I::I32Load8U(ma(10, 0)));
    f.i(I::I32Store8(ma(2, 0)));
    f.k(3).g(w).i(I::I32Add).s(w).k(3).g(i).i(I::I32Add).s(i);
    f.i(I::Else);
    f.g(s)
        .g(i)
        .g(s)
        .g(i)
        .call(fb, F_CPAT)
        .g(up)
        .call(fb, F_CMAP)
        .s(r);
    f.g(r).k(MULTI).i(I::I32GeU).i(I::If(BlockType::Empty));
    f.g(w).k(t.extra).g(r).k(0xffff).i(I::I32And).i(I::I32Add);
    f.g(r).k(16).i(I::I32ShrU).k(0xff).i(I::I32And).t(m);
    f.i(I::MemoryCopy {
        src_mem: 0,
        dst_mem: 0,
    });
    f.i(I::Else);
    encode(f, w, r);
    bytes_of(f, r);
    f.s(m);
    f.end();
    f.inc(w, m);
    f.g(i).char_len(b).i(I::I32Add).s(i);
    f.end();
    f.end().close();
}

fn case(fb: u32, t: &Tables) -> WFunction {
    let (s, n, i, u, tot, ch, p, w, acc) = (0, 2, 3, 4, 5, 6, 9, 10, 13);
    let mut f = B::default();
    f.len(s).s(n);
    measure(&mut f, fb, t);
    f.g(acc).i(I::I64Eqz).i(I::I32Eqz).g(ch).i(I::I32Or);
    f.i(I::I32Eqz).ret_if(s);
    f.g(u).k(MAX_UNITS as i32).i(I::I32GtU).trap_if();
    f.alloc_str(fb, tot, p, w);
    f.g(p).g(u).i(I::I32Store(ma(4, 2)));
    f.k(0).s(i);
    write(&mut f, fb, t);
    f.g(p);
    f.done(&[(10, ValType::I32), (2, ValType::I64), (1, ValType::I32)])
}

fn stub() -> WFunction {
    let mut f = WFunction::new([]);
    f.instruction(&I::Unreachable);
    f.instruction(&I::End);
    f
}

pub(crate) fn bodies(fb: u32, t: Option<&Tables>) -> Vec<WFunction> {
    match t {
        Some(t) => vec![case(fb, t), map(fb), look(t), class(t), sigma(fb)],
        None => (0..5).map(|_| stub()).collect(),
    }
}
