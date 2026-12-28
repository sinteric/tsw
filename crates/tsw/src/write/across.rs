use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::layout::{F_ALLOC, TID_RAW};
use crate::sites::TrapKind;
use crate::trees::MAX_DEEP;
use crate::types::{Num, Ty};

use super::Out;
use super::shape::{CasesAt, Sig};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Way {
    Lower,
    Lift,
}

#[derive(Default)]
pub(crate) struct Trees {
    all: Vec<Ty>,
    first: u32,
    asked: Vec<(usize, Way)>,
    depth: Option<u32>,
}

impl Trees {
    pub(crate) fn new(all: Vec<Ty>, first: u32) -> Trees {
        Trees {
            all,
            first,
            ..Trees::default()
        }
    }

    pub(crate) fn count(&self) -> usize {
        2 * self.all.len()
    }

    fn ask(&mut self, t: &Ty, way: Way) -> u32 {
        let t = t.whole();
        let at = self.all.iter().position(|x| *x == t);
        let at = at.expect("a type that holds itself crosses by functions of its own");
        if !self.asked.contains(&(at, way)) {
            self.asked.push((at, way));
        }
        self.first + place(at, way) as u32
    }
}

fn place(at: usize, way: Way) -> usize {
    2 * at + usize::from(way == Way::Lift)
}

pub(crate) fn unused_tree() -> (Sig, WFunction) {
    let mut f = WFunction::new([]);
    f.instruction(&I::Unreachable);
    f.instruction(&I::End);
    ((vec![ValType::I32; 2], vec![ValType::I32]), f)
}

impl Out<'_> {
    pub(crate) fn across_tree(&mut self, t: &Ty, way: Way) {
        let f = self.trees.ask(t, way);
        self.e(match self.trees.depth {
            Some(depth) => I::LocalGet(depth),
            None => I::I32Const(0),
        });
        self.e(I::Call(f));
    }

    pub(crate) fn tree_fns(&mut self) -> Vec<(usize, WFunction)> {
        let mut out = vec![];
        while let Some((at, way)) = self.trees.asked.get(out.len()).copied() {
            let t = self.trees.all[at].clone();
            out.push((place(at, way), self.tree_fn(&t, way)));
        }
        out
    }

    fn tree_fn(&mut self, t: &Ty, way: Way) -> WFunction {
        let (from, depth) = (0, 1);
        self.begin_fn(&Ty::Num(Num::I32));
        self.n_params = 2;
        self.in_library = true;
        self.trees.depth = Some(depth);
        for i in [
            I::LocalGet(depth),
            I::I32Const(MAX_DEEP.cast_signed()),
            I::I32GeU,
            I::If(BlockType::Empty),
        ] {
            self.e(i);
        }
        self.trap(TrapKind::Deep);
        for i in [
            I::End,
            I::LocalGet(depth),
            I::I32Const(1),
            I::I32Add,
            I::LocalSet(depth),
        ] {
            self.e(i);
        }
        let (size, align) = self.block_layout(t);
        match way {
            Way::Lower => {
                self.e(I::I32Const(size as i32));
                self.e(I::I32Const(TID_RAW));
                self.e(I::Call(self.fb + F_ALLOC));
                let block = self.tmp(ValType::I32);
                self.e(I::LocalSet(block));
                self.lower_block(t, from, block, 0);
                self.e(I::LocalGet(block));
            }
            Way::Lift => {
                let one = self.tmp(ValType::I32);
                self.e(I::I32Const(1));
                self.e(I::LocalSet(one));
                self.list_block_check(from, one, size, align);
                self.lift_block(t, from, 0);
            }
        }
        self.trees.depth = None;
        self.end_fn()
    }

    pub(crate) fn lower_kinds(&mut self, (t, arms): (&Ty, &[Ty]), v: u32, addr: u32, off: u32) {
        let CasesAt { tag, first, .. } = self.kinds_layout(arms);
        self.e(I::LocalGet(v));
        if !matches!(t, Ty::Mix(_)) {
            let object = self.tmp(ValType::I32);
            self.e(I::LocalSet(object));
            self.by_make((object, t), arms, |s, at| {
                s.arm_out(at, (object, &arms[at]), (addr, off, tag, first));
            });
            return;
        }
        self.by_part(t, BlockType::Empty, |s, part, held| {
            s.e(I::LocalGet(held));
            s.load(part, 0);
            let x = s.spill_to(part);
            if let Some(made) = s.t.arms_across(part) {
                s.by_make((x, part), &made, |s, k| {
                    let at = arms.iter().position(|arm| *arm == made[k]);
                    let at = at.expect("each way to make an object is a kind of its own");
                    s.arm_out(at, (x, &arms[at]), (addr, off, tag, first));
                });
                return;
            }
            let at = arms.iter().position(|arm| arm == part);
            let at = at.expect("each part is a kind of its own");
            s.arm_out(at, (x, part), (addr, off, tag, first));
        });
    }

    fn kinds_layout(&self, arms: &[Ty]) -> CasesAt {
        let cases: Vec<Vec<Ty>> = arms.iter().map(|t| vec![t.clone()]).collect();
        self.cases_layout(&cases)
    }

    fn arm_out(
        &mut self,
        at: usize,
        (x, t): (u32, &Ty),
        (addr, off, tag, first): (u32, u32, u32, u32),
    ) {
        self.e(I::LocalGet(addr));
        self.e(I::I32Const(at as i32));
        self.store_width(tag, off);
        self.lower_mem(t, x, addr, off + first);
    }

    fn by_make(
        &mut self,
        (object, t): (u32, &Ty),
        made: &[Ty],
        mut each: impl FnMut(&mut Self, usize),
    ) {
        self.e(I::LocalGet(object));
        let tid = self.held_tid();
        let by_fields = self.t.told_by_fields(t);
        let ids = made.iter().map(|one| self.ids_made_as(one, by_fields));
        let ids: Vec<Option<Vec<i32>>> = ids.collect();
        let mut order: Vec<usize> = (0..made.len()).collect();
        order.sort_by_key(|k| ids[*k].is_none());
        let last = order.len() - 1;
        for (n, k) in order.into_iter().enumerate() {
            if n < last {
                self.is_one_of(tid, ids[k].as_deref().unwrap_or_default());
                self.e(I::If(BlockType::Empty));
            }
            each(self, k);
            if n < last {
                self.e(I::Else);
            }
        }
        for _ in 0..last {
            self.e(I::End);
        }
    }

    pub(crate) fn lift_kinds(&mut self, (t, arms): (&Ty, &[Ty]), addr: u32, off: u32) {
        let at = self.kinds_layout(arms);
        let tag = self.tmp(ValType::I32);
        self.e(I::LocalGet(addr));
        self.load_width(at.tag, off);
        self.e(I::LocalSet(tag));
        self.check_tag(tag, arms.len());
        let mixed = matches!(t, Ty::Mix(_));
        let out = self.tmp(ValType::I32);
        for (k, arm) in arms.iter().enumerate() {
            self.e(I::LocalGet(tag));
            self.e(I::I32Const(k as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            self.lift_mem(arm, addr, off + at.first);
            if mixed {
                self.boxed(arm);
            }
            self.e(I::LocalSet(out));
            self.e(I::End);
        }
        self.e(I::LocalGet(out));
    }
}
