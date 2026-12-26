use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::layout::{STR_HEAD, ma};
use crate::strops::B;

pub(crate) const SPREAD: i64 = 0x9e37_79b9_7f4a_7c15_u64 as i64;
const LAST: i64 = 0xbf58_476d_1ce4_e5b9_u64 as i64;
pub(crate) const MARKS: i32 = i32::MAX;
pub(crate) const NOTHING: i32 = 0x2f0b_4c47;

pub(crate) fn of_text() -> WFunction {
    let (s, end, h) = (0, 1, 2);
    let word = I::I64Load(ma(0, 0));
    let half = I::I64Load32U(ma(0, 0));
    let mix = |f: &mut B| {
        f.g(h).i(I::I64Xor).i(I::LocalTee(h));
        f.g(h).k64(32).i(I::I64ShrU).i(I::I64Xor);
        f.k64(SPREAD).i(I::I64Mul).i(I::LocalTee(h));
        f.g(h).k64(32).i(I::I64ShrU).i(I::I64Xor).s(h);
    };
    let mut f = B::default();
    f.len(s).t(end).i(I::I64ExtendI32U).s(h);
    f.g(s)
        .k(STR_HEAD)
        .i(I::I32Add)
        .t(s)
        .g(end)
        .i(I::I32Add)
        .s(end);
    f.g(end).g(s).i(I::I32Sub).k(8).i(I::I32LtU).when();
    f.g(end).g(s).i(I::I32Sub).k(4).i(I::I32GeU).when();
    f.g(s).i(half.clone());
    f.g(end).k(4).i(I::I32Sub).i(half);
    f.k64(32).i(I::I64Shl).i(I::I64Or);
    mix(&mut f);
    f.i(I::Else);
    f.open().g(s).g(end).i(I::I32GeU).i(I::BrIf(1));
    f.g(s).i(I::I64Load8U(ma(0, 0)));
    mix(&mut f);
    f.add1(s).close();
    f.end();
    f.i(I::Else);
    f.g(end).k(8).i(I::I32Sub).s(end);
    f.open().g(s).g(end).i(I::I32GeU).i(I::BrIf(1));
    f.g(s).i(word.clone());
    mix(&mut f);
    f.g(s).k(8).i(I::I32Add).s(s).close();
    f.g(end).i(word);
    mix(&mut f);
    f.end();
    f.g(h).k64(LAST).i(I::I64Mul).i(I::LocalTee(h));
    f.g(h).k64(32).i(I::I64ShrU).i(I::I64Xor);
    f.i(I::I32WrapI64).k(MARKS).i(I::I32And);
    f.done(&[(1, ValType::I32), (1, ValType::I64)])
}

fn folded(v: u64) -> u64 {
    v ^ (v >> 32)
}

fn mixed(v: u64) -> u64 {
    folded(folded(v).wrapping_mul(SPREAD as u64))
}

pub(crate) fn bits(v: u64) -> i32 {
    mixed(v) as i32 & MARKS
}

pub(crate) fn text(s: &str) -> i32 {
    let s = s.as_bytes();
    let part = |at: usize, n: usize| {
        let mut word = [0; 8];
        word[..n].copy_from_slice(&s[at..at + n]);
        u64::from_le_bytes(word)
    };
    let words: Vec<u64> = match s.len() {
        0..4 => (0..s.len()).map(|i| part(i, 1)).collect(),
        n @ 4..8 => vec![part(0, 4) | (part(n - 4, 4) << 32)],
        n => {
            let whole = (0..n - 8).step_by(8);
            whole.chain([n - 8]).map(|at| part(at, 8)).collect()
        }
    };
    let step = |h: u64, w: u64| mixed(h ^ w);
    let all = words.into_iter().fold(s.len() as u64, step);
    folded(all.wrapping_mul(LAST as u64)) as i32 & MARKS
}

#[cfg(test)]
mod tests {
    use super::{bits, text};

    fn longest_run(marks: impl Iterator<Item = i32>) -> usize {
        let marks: Vec<i32> = marks.collect();
        let size = (marks.len() * 2).next_power_of_two();
        let mut slots = vec![false; size];
        let mut longest = 0;
        for m in marks {
            let from = m as usize & (size - 1);
            let run = (0..size)
                .find(|i| !slots[(from + i) & (size - 1)])
                .expect("half of the slots stay free");
            slots[(from + run) & (size - 1)] = true;
            longest = longest.max(run);
        }
        longest
    }

    #[test]
    fn keys_that_differ_a_little_spread_over_the_table() {
        for shape in [
            "{}",
            "task {}",
            "row-{}-end",
            "a long title, number {}",
            "{}@x.kr",
        ] {
            let names = (0..20_000).map(|i| text(&shape.replace("{}", &i.to_string())));
            let run = longest_run(names);
            assert!(run < 40, "{shape}: {run}");
        }
        for step in [1_u64, 7, 8, 1000, 1 << 20, 1 << 32, 1 << 40] {
            let run = longest_run((0..20_000).map(|i| bits(i * step)));
            assert!(run < 40, "{step}: {run}");
            let run = longest_run((0..20_000).map(|i| bits(((i * step) as f64).to_bits())));
            assert!(run < 40, "f64 {step}: {run}");
        }
    }
}
