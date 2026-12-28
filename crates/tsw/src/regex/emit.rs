use std::collections::HashMap;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use super::graph::{FAIL, Graph, Id, LookAt, Op, Run};
use super::set::{Beyond, Set};
use super::tree::Assert;
use crate::layout::{F_CPAT, F_RHOLD, F_RROOM, F_RSAME, F_RSETTLE, G_BUDGET, G_HEAP, G_SITE, ma};
use crate::sites::TrapKind;
use crate::strops::B;

const TEXT: u32 = 0;
const FROM: u32 = 1;
const OUT: u32 = 2;
const BEGIN: u32 = 3;
const END: u32 = 4;
const POS: u32 = 5;
const START: u32 = 6;
const SP: u32 = 7;
const BASE: u32 = 8;
const LIMIT: u32 = 9;
const STATE: u32 = 10;
const BYTE: u32 = 11;
const CODE: u32 = 12;
const T: u32 = 13;
const FIRST: u32 = 14;
const LOW: u32 = 15;
const COUNT: u32 = 16;
const MEMO: u32 = 17;
const PLAIN: u32 = 18;
const STEPS: u32 = PLAIN;
const SLOTS: u32 = PLAIN + 1;

const CONTINUED: i32 = 0xc0;
const FEW_RANGES: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Block {
    Start,
    At(Id),
    Restore(u32),
    Fail,
}

#[derive(Clone, Copy)]
enum Miss {
    Fail,
    To(u32),
}

pub(crate) struct Room<'a> {
    pub(crate) fb: u32,
    pub(crate) data: &'a mut Vec<u8>,
    pub(crate) tables: &'a mut HashMap<Vec<(u32, u32)>, i32>,
}

struct Plan {
    order: Vec<Block>,
    at: HashMap<Block, usize>,
    marks: HashMap<Id, u32>,
    inside: Vec<bool>,
    anchored: bool,
    counted: bool,
    refers: bool,
}

struct Emit<'a, 'r> {
    g: &'a Graph,
    plan: &'a Plan,
    room: &'a mut Room<'r>,
    b: B,
    here: usize,
    depth: u32,
}

fn reached(g: &Graph, from: Id, until: Option<usize>) -> Vec<Id> {
    let mut seen = vec![false; g.ops.len()];
    let mut out = vec![];
    let mut todo = vec![(from, false)];
    while let Some((id, done)) = todo.pop() {
        if done {
            out.push(id);
            continue;
        }
        if std::mem::replace(&mut seen[id], true) {
            continue;
        }
        todo.push((id, true));
        if matches!(&g.ops[id], Op::Found { look } if Some(*look) == until) {
            continue;
        }
        todo.extend(g.after(id).iter().rev().map(|n| (*n, false)));
    }
    out.reverse();
    out
}

impl Plan {
    fn of(g: &Graph, sticky: bool) -> Plan {
        let refers = g.ops.iter().any(|op| matches!(op, Op::Back { .. }));
        let order = Plan::from(g, g.entry, None);
        let mut into = vec![0; g.ops.len()];
        let mut inside = vec![false; g.ops.len()];
        for id in &order {
            for n in g.after(*id) {
                into[n] += 1;
            }
            match &g.ops[*id] {
                Op::Split(_, second) => into[*second] += 2,
                Op::Look {
                    look,
                    not,
                    inner,
                    next,
                } => {
                    if *not {
                        into[*next] += 2;
                    }
                    for n in Plan::from(g, *inner, Some(*look)) {
                        inside[n] = true;
                    }
                }
                Op::Again { .. } => into[*id] += 2,
                _ => {}
            }
        }
        into[g.entry] += 1;
        let mut joins = vec![0; g.ops.len()];
        for id in &order {
            for n in g.after(*id) {
                joins[n] += 1;
            }
        }
        let mut marks = HashMap::new();
        for id in &order {
            let endless = matches!(&g.ops[*id], Op::Run(run, _) if run.max.is_none());
            let join = joins[*id] > 1 && !matches!(g.ops[*id], Op::Fail | Op::Match);
            if (join || endless) && !refers {
                marks.insert(*id, marks.len() as u32);
            }
        }
        let at_block = |id: &&Id| into[**id] > 1 || **id == g.entry;
        let mut blocks = vec![Block::Start];
        blocks.extend(
            order
                .iter()
                .filter(at_block)
                .filter(|id| **id != FAIL)
                .map(|id| Block::At(*id)),
        );
        blocks.extend((2..g.groups * 2 + 2).map(Block::Restore));
        blocks.push(Block::Fail);
        let at = blocks.iter().enumerate().map(|(i, b)| (*b, i)).collect();
        Plan {
            order: blocks,
            at,
            counted: refers || !marks.is_empty(),
            marks,
            inside,
            anchored: sticky || g.anchored(g.entry),
            refers,
        }
    }

    fn from(g: &Graph, from: Id, until: Option<usize>) -> Vec<Id> {
        let mut out = vec![];
        for id in reached(g, from, until) {
            out.push(id);
            out.extend(g.again.get(&id));
        }
        out
    }
}

pub(super) fn function(g: &Graph, sticky: bool, room: &mut Room<'_>) -> WFunction {
    let plan = Plan::of(g, sticky);
    let mut e = Emit {
        g,
        plan: &plan,
        room,
        b: B::default(),
        here: 0,
        depth: 0,
    };
    e.enter();
    let count = plan.order.len();
    for _ in 0..count {
        e.b.i(I::Block(BlockType::Empty));
    }
    let targets: Vec<u32> = (0..count as u32).collect();
    e.b.g(STATE).i(I::BrTable(targets.into(), count as u32 - 1));
    for (i, block) in plan.order.iter().enumerate() {
        e.b.end();
        e.here = i;
        e.block(*block);
    }
    e.b.end().i(I::Unreachable);
    let more = plan_locals(g);
    e.b.done(&[
        (PLAIN - OUT - 1, ValType::I32),
        (1, ValType::I64),
        (more, ValType::I32),
    ])
}

fn plan_locals(g: &Graph) -> u32 {
    g.groups * 2 + g.looks.len() as u32 * 2
}

fn runs(mask: u128) -> Vec<(i32, i32)> {
    let mut out = vec![];
    let mut at = 0;
    while at < 128 {
        if mask >> at & 1 == 0 {
            at += 1;
            continue;
        }
        let from = at;
        while at < 128 && mask >> at & 1 == 1 {
            at += 1;
        }
        out.push((from, at - from));
    }
    out
}

impl Emit<'_, '_> {
    fn slot(slot: u32) -> u32 {
        SLOTS + slot - 2
    }

    fn look(&self, look: usize) -> u32 {
        SLOTS + self.g.groups * 2 + look as u32 * 2
    }

    fn states(&self) -> i32 {
        self.plan.order.len() as i32
    }

    fn state(&self, block: Block) -> i32 {
        self.plan.at[&block] as i32
    }

    fn open(&mut self, i: I<'static>) -> u32 {
        self.b.i(i);
        self.depth += 1;
        self.depth
    }

    fn close(&mut self) {
        self.b.end();
        self.depth -= 1;
    }

    fn when(&mut self) {
        self.open(I::If(BlockType::Empty));
    }

    fn otherwise(&mut self) {
        self.b.i(I::Else);
    }

    fn to_label(&self, label: u32) -> u32 {
        self.depth - label
    }

    fn again(&mut self) {
        let loops = self.depth + self.states() as u32 - 1 - self.here as u32;
        self.b.i(I::Br(loops));
    }

    fn go(&mut self, block: Block) {
        let to = self.plan.at[&block];
        if to > self.here {
            let by = (to - self.here - 1) as u32 + self.depth;
            if by > 0 {
                self.b.i(I::Br(by));
            }
            return;
        }
        self.b.k(to as i32).s(STATE);
        self.again();
    }

    fn go_to(&mut self, id: Id) {
        self.go(if id == FAIL {
            Block::Fail
        } else {
            Block::At(id)
        });
    }

    fn miss_if(&mut self, miss: Miss) {
        let by = match miss {
            Miss::Fail => {
                let to = self.plan.at[&Block::Fail];
                (to - self.here - 1) as u32 + self.depth
            }
            Miss::To(label) => self.to_label(label),
        };
        self.b.i(I::BrIf(by));
    }

    fn enter(&mut self) {
        let fb = self.room.fb;
        self.b.g(TEXT).k(8).i(I::I32Add).t(BEGIN);
        self.b.len(TEXT).i(I::I32Add).s(END);
        self.b.g(BEGIN).g(FROM).i(I::I32Add).s(START);
        self.b.i(I::GlobalGet(G_HEAP)).t(BASE).t(SP);
        self.b.call(fb, F_RROOM).s(LIMIT);
        if self.plan.counted {
            self.b.len(TEXT).i(I::I64ExtendI32U).k64(32).i(I::I64Mul);
            self.b.k64(1024).i(I::I64Add).s(STEPS);
        }
        self.b.i(I::Loop(BlockType::Empty));
    }

    fn block(&mut self, block: Block) {
        match block {
            Block::Start => self.start(),
            Block::At(id) => self.chain(id),
            Block::Restore(slot) => {
                self.b.g(POS).s(Self::slot(slot));
                self.go(Block::Fail);
            }
            Block::Fail => self.fail(),
        }
    }

    fn start(&mut self) {
        let first = self.g.first(self.g.entry);
        if !first.at_end && first.set != Set::all() {
            let ascii = first.set.ascii();
            let high = !matches!(first.set.beyond_ascii(), Beyond::None);
            let out = self.open(I::Block(BlockType::Empty));
            let round = self.open(I::Loop(BlockType::Empty));
            self.b.g(START).g(END).i(I::I32GeU);
            self.none_if();
            self.b.g(START).i(I::I32Load8U(ma(0, 0))).s(BYTE);
            self.within(ascii, high);
            if high {
                self.b.g(BYTE).k(0xc0).i(I::I32And).k(0x80).i(I::I32Ne);
                self.b.i(I::I32And);
            }
            self.miss_if(Miss::To(out));
            if self.plan.anchored {
                self.b.k(0).i(I::Return);
            } else {
                self.b.add1(START);
                let by = self.to_label(round);
                self.b.i(I::Br(by));
            }
            self.close();
            self.close();
        }
        self.b.g(START).s(POS).g(BASE).s(SP);
        for slot in 2..self.g.groups * 2 + 2 {
            self.b.k(0).s(Self::slot(slot));
        }
        self.go_to(self.g.entry);
    }

    fn none_if(&mut self) {
        self.when();
        self.b.k(0).i(I::Return);
        self.close();
    }

    fn fail(&mut self) {
        if self.plan.counted {
            self.b.g(STEPS).k64(1).i(I::I64Sub).i(I::LocalTee(STEPS));
            self.b.k64(0).i(I::I64LtS);
            self.when();
            self.slow();
            self.close();
        }
        self.b.g(SP).g(BASE).i(I::I32Eq);
        self.when();
        if self.plan.anchored {
            self.b.k(0).i(I::Return);
        } else {
            self.b.g(START).g(END).i(I::I32GeU);
            self.none_if();
            let round = self.open(I::Loop(BlockType::Empty));
            self.b.add1(START);
            self.b.g(START).g(END).i(I::I32LtU);
            self.when();
            self.b.g(START).i(I::I32Load8U(ma(0, 0)));
            self.b.k(CONTINUED).i(I::I32And).k(0x80).i(I::I32Eq);
            self.miss_if(Miss::To(round));
            self.close();
            self.close();
            self.go(Block::Start);
        }
        self.close();
        self.b.g(SP).k(8).i(I::I32Sub).t(SP);
        self.b.i(I::I32Load(ma(0, 2))).s(STATE);
        self.b.g(SP).i(I::I32Load(ma(4, 2))).s(POS);
        self.again();
    }

    fn slow(&mut self) {
        if self.plan.refers {
            self.b.i(I::GlobalGet(G_BUDGET)).i(I::I64Eqz);
            self.when();
            let kind = crate::sites::site_value(0, TrapKind::Budget);
            self.b.i(I::GlobalGet(G_SITE)).k(!15).i(I::I32And);
            self.b.k(kind).i(I::I32Or).i(I::GlobalSet(G_SITE));
            self.b.i(I::Unreachable);
            self.close();
            self.b.i(I::GlobalGet(G_BUDGET)).k64(1).i(I::I64Sub);
            self.b.i(I::GlobalSet(G_BUDGET));
            return;
        }
        let fb = self.room.fb;
        self.b.k64(i64::MAX).s(STEPS);
        self.b.g(BASE).s(MEMO);
        let row = self.row();
        self.b.g(BASE).g(END).g(BEGIN).i(I::I32Sub).k(row);
        self.b.call(fb, F_RHOLD).s(BASE);
        self.b.g(BASE).call(fb, F_RROOM).s(LIMIT);
        self.go(Block::Start);
    }

    fn row(&self) -> i32 {
        self.plan.marks.len().div_ceil(8) as i32
    }

    fn chain(&mut self, from: Id) {
        let mut id = from;
        loop {
            if let Some(mark) = self.plan.marks.get(&id)
                && !matches!(&self.g.ops[id], Op::Run(run, _) if run.max.is_none())
            {
                self.mark(*mark, self.plan.inside[id]);
            }
            let Some(next) = self.op(id) else {
                return;
            };
            if next == FAIL || self.plan.at.contains_key(&Block::At(next)) {
                self.go_to(next);
                return;
            }
            id = next;
        }
    }

    fn op(&mut self, id: Id) -> Option<Id> {
        match &self.g.ops[id] {
            Op::Fail | Op::Open => {
                self.go(Block::Fail);
                None
            }
            Op::Match => {
                self.matched();
                None
            }
            Op::Char { ahead: true, .. } => Some(self.characters(id)),
            Op::Char { set, next, .. } => {
                self.take_back(set);
                Some(*next)
            }
            Op::Assert(a, next) => {
                self.assert(a);
                Some(*next)
            }
            Op::Save(slot, next) => {
                self.save(*slot);
                self.b.g(POS).s(Self::slot(*slot));
                Some(*next)
            }
            Op::Clear(slots, next) => {
                for slot in slots.clone() {
                    self.b.g(Self::slot(slot));
                    self.when();
                    self.save(slot);
                    self.b.k(0).s(Self::slot(slot));
                    self.close();
                }
                Some(*next)
            }
            Op::Split(first, second) => {
                if *second == FAIL {
                    return Some(*first);
                }
                self.push(self.state(Block::At(*second)), POS);
                Some(*first)
            }
            Op::Run(run, next) => {
                self.run(id, run);
                Some(*next)
            }
            Op::Again { run, next } => {
                self.once_more(id, run, *next);
                Some(*next)
            }
            Op::Look {
                look,
                not,
                inner,
                next,
            } => {
                let held = self.look(*look);
                if *not {
                    let to = if *next == FAIL {
                        self.states()
                    } else {
                        self.state(Block::At(*next))
                    };
                    self.push(to, POS);
                }
                self.b.g(SP).s(held).g(POS).s(held + 1);
                Some(*inner)
            }
            Op::Found { look } => self.found(*look),
            Op::Back { group, ahead, next } => {
                self.back(*group, *ahead);
                Some(*next)
            }
        }
    }

    fn found(&mut self, look: usize) -> Option<Id> {
        let held = self.look(look);
        let restores = if self.g.groups > 0 {
            self.state(Block::Restore(2))
        } else {
            self.states()
        };
        let (fb, states) = (self.room.fb, self.states());
        self.b.g(held).g(SP).k(restores);
        self.b.k(self.g.groups as i32 * 2).k(states);
        self.b.call(fb, F_RSETTLE).s(SP);
        let LookAt { not, next } = self.g.looks[look];
        if not {
            self.b.g(held).k(8).i(I::I32Sub).k(states + 8);
            self.b.i(I::I32Store(ma(0, 2)));
            self.go(Block::Fail);
            return None;
        }
        self.b.g(held + 1).s(POS);
        Some(next)
    }

    fn save(&mut self, slot: u32) {
        self.b.g(SP).g(BASE).i(I::I32Ne);
        self.when();
        self.push(self.state(Block::Restore(slot)), Self::slot(slot));
        self.close();
    }

    fn push(&mut self, state: i32, value: u32) {
        let fb = self.room.fb;
        self.b.g(SP).g(LIMIT).i(I::I32GeU);
        self.when();
        self.b.g(SP).call(fb, F_RROOM).s(LIMIT);
        self.close();
        self.b.g(SP).k(state).i(I::I32Store(ma(0, 2)));
        self.b.g(SP).g(value).i(I::I32Store(ma(4, 2)));
        self.b.g(SP).k(8).i(I::I32Add).s(SP);
    }

    fn seen(&mut self, mark: u32, inside: bool) {
        self.b.g(MEMO).g(POS).g(BEGIN).i(I::I32Sub);
        if self.row() > 1 {
            self.b.k(self.row()).i(I::I32Mul);
        }
        self.b.i(I::I32Add).k((mark / 8) as i32).i(I::I32Add).s(T);
        let bit = 1 << (mark % 8);
        self.b.g(T).i(I::I32Load8U(ma(0, 0))).t(CODE);
        self.b.k(bit).i(I::I32And).i(I::I32Eqz);
        self.when();
        self.b.g(T).g(CODE).k(bit).i(I::I32Or);
        self.b.i(I::I32Store8(ma(0, 0)));
        if inside {
            self.push(self.states() + (mark % 8) as i32, T);
        }
        self.b.k(0).s(CODE);
        self.close();
    }

    fn mark(&mut self, mark: u32, inside: bool) {
        self.b.g(MEMO);
        self.when();
        self.seen(mark, inside);
        self.b.g(CODE);
        self.miss_if(Miss::Fail);
        self.close();
    }

    fn matched(&mut self) {
        self.b.g(OUT);
        self.when();
        self.b.g(OUT).i(I::I32Load(ma(8, 2))).s(T);
        for slot in 0..self.g.groups * 2 + 2 {
            let from = match slot {
                0 => START,
                1 => POS,
                _ => Self::slot(slot),
            };
            self.b.g(T);
            self.b.g(from).g(BEGIN).i(I::I32Sub).i(I::I64ExtendI32U);
            self.b.k64(-1).g(from).i(I::Select);
            self.b.i(I::I64Store(ma(slot * 8, 3)));
        }
        self.close();
        self.b.k(1).i(I::Return);
    }

    fn characters(&mut self, from: Id) -> Id {
        let mut sets = vec![];
        let mut id = from;
        let next = loop {
            let Op::Char {
                set,
                ahead: true,
                next,
            } = &self.g.ops[id]
            else {
                break id;
            };
            let first = id == from;
            let apart = self.plan.at.contains_key(&Block::At(id));
            if !matches!(set.beyond_ascii(), Beyond::None) || (apart && !first) {
                break id;
            }
            sets.push(set);
            id = *next;
        };
        if sets.is_empty() {
            let Op::Char { set, next, .. } = &self.g.ops[from] else {
                unreachable!("the caller saw a character");
            };
            self.take(set, Miss::Fail, false);
            return *next;
        }
        let count = sets.len() as i32;
        self.b.g(END).g(POS).i(I::I32Sub).k(count).i(I::I32LtU);
        self.miss_if(Miss::Fail);
        for (i, set) in sets.iter().enumerate() {
            self.b.g(POS).i(I::I32Load8U(ma(i as u32, 0))).s(BYTE);
            self.within(set.ascii(), false);
            self.b.i(I::I32Eqz);
            self.miss_if(Miss::Fail);
        }
        self.b.g(POS).k(count).i(I::I32Add).s(POS);
        next
    }

    fn take(&mut self, set: &Set, miss: Miss, by_byte: bool) {
        self.b.g(POS).g(END).i(I::I32GeU);
        self.miss_if(miss);
        self.b.g(POS).i(I::I32Load8U(ma(0, 0))).s(BYTE);
        match set.beyond_ascii() {
            Beyond::None => {
                self.within(set.ascii(), false);
                self.b.i(I::I32Eqz);
                self.miss_if(miss);
                self.b.add1(POS);
            }
            Beyond::All => {
                self.within(set.ascii(), true);
                self.b.i(I::I32Eqz);
                self.miss_if(miss);
                self.step(by_byte);
            }
            Beyond::Some(ranges) => {
                self.holds(set.ascii(), &ranges, POS);
                self.b.i(I::I32Eqz);
                self.miss_if(miss);
                self.step(false);
            }
        }
    }

    fn step(&mut self, by_byte: bool) {
        self.b.g(POS);
        if by_byte {
            self.b.k(1);
        } else {
            self.b.char_len(BYTE);
        }
        self.b.i(I::I32Add).s(POS);
    }

    fn holds(&mut self, ascii: u128, ranges: &[(u32, u32)], at: u32) {
        self.b.g(BYTE).k(0x80).i(I::I32LtU);
        self.open(I::If(BlockType::Result(ValType::I32)));
        self.within(ascii, false);
        self.otherwise();
        let fb = self.room.fb;
        self.b.g(at).k(8).i(I::I32Sub).k(0).call(fb, F_CPAT).s(CODE);
        if ranges.len() <= FEW_RANGES {
            for (i, (lo, hi)) in ranges.iter().enumerate() {
                self.b.g(CODE).k(*lo as i32).i(I::I32Sub);
                self.b.k((hi - lo) as i32).i(I::I32LeU);
                if i > 0 {
                    self.b.i(I::I32Or);
                }
            }
        } else {
            let table = self.table(ranges);
            self.b.g(CODE).k(table).k(ranges.len() as i32);
            self.b.call(fb, crate::layout::F_RIN);
        }
        self.close();
    }

    fn table(&mut self, ranges: &[(u32, u32)]) -> i32 {
        if let Some(at) = self.room.tables.get(ranges) {
            return *at;
        }
        let data = &mut *self.room.data;
        data.resize(data.len().next_multiple_of(4), 0);
        let at = data.len() as i32;
        for (lo, hi) in ranges {
            data.extend(lo.to_le_bytes());
            data.extend(hi.to_le_bytes());
        }
        self.room.tables.insert(ranges.to_vec(), at);
        at
    }

    fn between(&mut self, (lo, count): (i32, i32), inside: bool) {
        self.b.g(BYTE);
        if count == 1 {
            self.b.k(lo);
            self.b.i(if inside { I::I32Eq } else { I::I32Ne });
            return;
        }
        if lo > 0 {
            self.b.k(lo).i(I::I32Sub);
        }
        self.b.k(count);
        self.b.i(if inside { I::I32LtU } else { I::I32GeU });
    }

    fn within(&mut self, ascii: u128, high: bool) {
        let wanted = runs(if high { !ascii } else { ascii });
        match wanted.as_slice() {
            [] => {
                self.b.k(i32::from(high));
            }
            [one] => self.between(*one, !high),
            [a, b] if a.1 == b.1 && b.0 == a.0 + 0x20 && a.0 & 0x20 == 0 && a.0 >= 0x40 => {
                self.b.g(BYTE).k(0x20).i(I::I32Or).k(b.0).i(I::I32Sub);
                self.b.k(b.1);
                self.b.i(if high { I::I32GeU } else { I::I32LtU });
            }
            [a, b] => {
                self.between(*a, !high);
                self.between(*b, !high);
                self.b.i(if high { I::I32And } else { I::I32Or });
            }
            _ => {
                self.b
                    .k64(ascii as u64 as i64)
                    .k64((ascii >> 64) as u64 as i64);
                self.b.g(BYTE).k(64).i(I::I32LtU).i(I::Select);
                self.b.g(BYTE).i(I::I64ExtendI32U).i(I::I64ShrU);
                self.b.i(I::I32WrapI64).k(1).i(I::I32And);
                self.b.g(BYTE).k(0x80);
                if high {
                    self.b.i(I::I32GeU).i(I::I32Or);
                } else {
                    self.b.i(I::I32LtU).i(I::I32And);
                }
            }
        }
    }

    fn step_back(&mut self, at: u32, ascii: bool) {
        if ascii {
            self.b.g(at).k(1).i(I::I32Sub).s(at);
            return;
        }
        let round = self.open(I::Loop(BlockType::Empty));
        self.b.g(at).k(1).i(I::I32Sub).t(at);
        self.b.i(I::I32Load8U(ma(0, 0)));
        self.b.k(CONTINUED).i(I::I32And).k(0x80).i(I::I32Eq);
        self.miss_if(Miss::To(round));
        self.close();
    }

    fn take_back(&mut self, set: &Set) {
        self.b.g(POS).g(BEGIN).i(I::I32LeU);
        self.miss_if(Miss::Fail);
        let beyond = set.beyond_ascii();
        self.step_back(POS, matches!(beyond, Beyond::None));
        self.b.g(POS).i(I::I32Load8U(ma(0, 0))).s(BYTE);
        match beyond {
            Beyond::None => self.within(set.ascii(), false),
            Beyond::All => self.within(set.ascii(), true),
            Beyond::Some(ranges) => self.holds(set.ascii(), &ranges, POS),
        }
        self.b.i(I::I32Eqz);
        self.miss_if(Miss::Fail);
    }

    fn beside(&mut self, set: &Set, back: bool) {
        let beyond = set.beyond_ascii();
        self.b.g(POS).g(if back { BEGIN } else { END });
        self.b.i(I::I32Eq);
        self.open(I::If(BlockType::Result(ValType::I32)));
        self.b.k(0);
        self.otherwise();
        self.b.g(POS).s(T);
        if back {
            self.step_back(T, matches!(beyond, Beyond::None));
        }
        self.b.g(T).i(I::I32Load8U(ma(0, 0))).s(BYTE);
        match beyond {
            Beyond::None => self.within(set.ascii(), false),
            Beyond::All => self.within(set.ascii(), true),
            Beyond::Some(ranges) => self.holds(set.ascii(), &ranges, T),
        }
        self.close();
    }

    fn assert(&mut self, a: &Assert) {
        match a {
            Assert::Start => {
                self.b.g(POS).g(BEGIN).i(I::I32Ne);
            }
            Assert::End => {
                self.b.g(POS).g(END).i(I::I32Ne);
            }
            Assert::LineStart | Assert::LineEnd => {
                let back = *a == Assert::LineStart;
                self.b.g(POS).g(if back { BEGIN } else { END });
                self.b.i(I::I32Ne);
                self.beside(&Set::line_ends(), back);
                self.b.i(I::I32Eqz).i(I::I32And);
            }
            Assert::Word { yes, set } => {
                self.beside(set, true);
                self.beside(set, false);
                self.b.i(if *yes { I::I32Eq } else { I::I32Ne });
            }
        }
        self.miss_if(Miss::Fail);
    }

    fn back(&mut self, group: u32, ahead: bool) {
        let (from, to) = (Self::slot(group * 2), Self::slot(group * 2 + 1));
        let fb = self.room.fb;
        self.b.g(from).i(I::I32Eqz).g(to).i(I::I32Eqz).i(I::I32Or);
        self.b.i(I::I32Eqz);
        self.when();
        self.b.g(to).g(from).i(I::I32Sub).s(COUNT);
        if ahead {
            self.b.g(END).g(POS);
        } else {
            self.b.g(POS).g(BEGIN);
        }
        self.b.i(I::I32Sub).g(COUNT).i(I::I32LtU);
        self.miss_if(Miss::Fail);
        if !ahead {
            self.b.g(POS).g(COUNT).i(I::I32Sub).s(POS);
        }
        self.b
            .g(POS)
            .g(from)
            .g(COUNT)
            .call(fb, F_RSAME)
            .i(I::I32Eqz);
        self.miss_if(Miss::Fail);
        if ahead {
            self.b.inc(POS, COUNT);
        }
        self.close();
    }

    fn spent(&mut self) {
        if self.plan.counted {
            self.b.g(STEPS).g(POS).g(FIRST).i(I::I32Sub);
            self.b.i(I::I64ExtendI32U).i(I::I64Sub).s(STEPS);
        }
    }

    fn low(&mut self, run: &Run) {
        match run.min {
            0 => {
                self.b.g(FIRST).s(LOW);
            }
            1 => {
                self.b.g(FIRST).i(I::I32Load8U(ma(0, 0))).s(BYTE);
                self.b.g(FIRST).char_len(BYTE).i(I::I32Add).s(LOW);
            }
            _ => {}
        }
    }

    fn run(&mut self, id: Id, run: &Run) {
        let again = self.g.again.get(&id).copied();
        self.b.g(POS).s(FIRST);
        if !run.greedy {
            self.least(run);
            self.push(
                self.state(Block::At(again.expect("a lazy run is taken again"))),
                POS,
            );
            return;
        }
        let counts = run.min > 1 || run.max.is_some();
        if counts {
            self.b.k(0).s(COUNT).g(POS).s(LOW);
        }
        let out = self.open(I::Block(BlockType::Empty));
        let round = self.open(I::Loop(BlockType::Empty));
        if let Some(max) = run.max {
            self.b.g(COUNT).k(max as i32).i(I::I32GeU);
            self.miss_if(Miss::To(out));
        }
        if run.max.is_none()
            && let Some(mark) = self.plan.marks.get(&id)
        {
            self.been_here(*mark, id, run, again);
        }
        self.take(&run.set, Miss::To(out), run.max.is_none() && run.min < 2);
        if counts {
            self.b.add1(COUNT);
            self.b.g(POS).g(LOW).g(COUNT).k(run.min as i32);
            self.b.i(I::I32Eq).i(I::Select).s(LOW);
        }
        let by = self.to_label(round);
        self.b.i(I::Br(by));
        self.close();
        self.close();
        self.spent();
        if counts {
            self.b.g(COUNT).k(run.min as i32).i(I::I32LtU);
            self.miss_if(Miss::Fail);
        } else if run.min == 1 {
            self.b.g(POS).g(FIRST).i(I::I32Eq);
            self.miss_if(Miss::Fail);
        }
        let Some(again) = again else {
            return;
        };
        self.low(run);
        self.b.g(POS).g(LOW).i(I::I32GtU);
        self.when();
        self.push(self.states() + 8, LOW);
        self.push(self.state(Block::At(again)), POS);
        self.close();
    }

    fn been_here(&mut self, mark: u32, id: Id, run: &Run, again: Option<Id>) {
        self.b.g(MEMO);
        if run.min == 1 {
            self.b.k(0).g(POS).g(FIRST).i(I::I32GtU).i(I::Select);
        } else if run.min > 1 {
            self.b.k(0).g(COUNT).k(run.min as i32).i(I::I32GeU);
            self.b.i(I::Select);
        }
        self.when();
        self.seen(mark, self.plan.inside[id]);
        self.b.g(CODE);
        self.when();
        if let Some(again) = again {
            self.low(run);
            self.b.g(POS).g(LOW).i(I::I32LeU);
            self.miss_if(Miss::Fail);
            self.push(self.states() + 8, LOW);
            self.go_to(again);
        } else {
            self.go(Block::Fail);
        }
        self.close();
        self.close();
    }

    fn least(&mut self, run: &Run) {
        if run.min == 0 {
            return;
        }
        self.b.k(0).s(COUNT);
        let round = self.open(I::Loop(BlockType::Empty));
        self.take(&run.set, Miss::Fail, false);
        self.b.g(COUNT).k(1).i(I::I32Add).t(COUNT);
        self.b.k(run.min as i32).i(I::I32LtU);
        self.miss_if(Miss::To(round));
        self.close();
        self.spent();
    }

    fn sought(&self, next: Id) -> Option<u128> {
        let first = self.g.first(next);
        let plain = matches!(first.set.beyond_ascii(), Beyond::None);
        (plain && !first.at_end).then(|| first.set.ascii())
    }

    fn once_more(&mut self, id: Id, run: &Run, next: Id) {
        let sought = self.sought(next);
        if run.greedy {
            self.shorter(id, run, sought);
        } else {
            self.longer(id, run, sought);
        }
    }

    fn longer(&mut self, id: Id, run: &Run, sought: Option<u128>) {
        let mark = self
            .g
            .again
            .iter()
            .find(|(_, again)| **again == id)
            .and_then(|(run, _)| self.plan.marks.get(run))
            .copied();
        let round = self.open(I::Loop(BlockType::Empty));
        if let Some(mark) = mark {
            self.mark(mark, self.plan.inside[id]);
        }
        self.take(&run.set, Miss::Fail, false);
        if let Some(sought) = sought {
            if self.plan.counted {
                self.b.g(STEPS).k64(1).i(I::I64Sub).s(STEPS);
            }
            self.b.g(POS).g(END).i(I::I32GeU);
            self.miss_if(Miss::Fail);
            self.b.g(POS).i(I::I32Load8U(ma(0, 0))).s(BYTE);
            self.within(sought, false);
            self.b.i(I::I32Eqz);
            self.miss_if(Miss::To(round));
        }
        self.close();
        self.push(self.state(Block::At(id)), POS);
    }

    fn shorter(&mut self, id: Id, run: &Run, sought: Option<u128>) {
        let ascii = matches!(run.set.beyond_ascii(), Beyond::None);
        self.b.g(SP).k(4).i(I::I32Sub);
        self.b.i(I::I32Load(ma(0, 2))).s(LOW);
        if let Some(sought) = sought {
            let round = self.open(I::Loop(BlockType::Empty));
            self.b.g(POS).g(LOW).i(I::I32LeU);
            self.when();
            self.b.g(SP).k(8).i(I::I32Sub).s(SP);
            self.go(Block::Fail);
            self.close();
            self.step_back(POS, ascii);
            self.b.g(POS).i(I::I32Load8U(ma(0, 0))).s(BYTE);
            self.within(sought, false);
            self.b.i(I::I32Eqz);
            self.miss_if(Miss::To(round));
            self.close();
        } else {
            self.step_back(POS, ascii);
        }
        self.b.g(POS).g(LOW).i(I::I32GtU);
        self.when();
        self.push(self.state(Block::At(id)), POS);
        self.otherwise();
        self.b.g(SP).k(8).i(I::I32Sub).s(SP);
        self.close();
    }
}
