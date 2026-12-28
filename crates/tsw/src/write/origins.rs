use std::collections::HashMap;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::ir::{Shape, Stands, Target};
use crate::layout::{F_ORIGIN, ma};
use crate::runtime::build;
use crate::types::Ty;

use super::Out;

const WRAPPED: i32 = -1;
const MARKED: i32 = -2;
const NAME_BITS: u32 = 3;
const NAMED: i32 = 1;

pub(crate) struct Origins {
    all: Vec<i32>,
    at: Option<u32>,
}

impl Origins {
    pub(crate) fn none() -> Origins {
        Origins {
            all: vec![],
            at: None,
        }
    }
}

impl Out<'_> {
    pub(crate) fn origins(&self) -> Origins {
        let mut all = vec![0; self.n_lifts as usize];
        let mut names: HashMap<Target, i32> = HashMap::new();
        for (f, at) in self.fn_at.iter().enumerate() {
            let Some(slot) = at.slot else { continue };
            let target = match (&self.func(f).shape, self.stands.get(&f)) {
                (Shape::Named { target, .. }, _) => *target,
                (_, Some(Stands::Named(target))) => *target,
                (_, Some(Stands::Wraps)) => {
                    all[slot as usize] = WRAPPED;
                    continue;
                }
                (_, Some(Stands::Marked)) => {
                    all[slot as usize] = MARKED;
                    continue;
                }
                _ => continue,
            };
            let next = names.len() as i32 + 1;
            let name = *names.entry(target).or_insert(next);
            all[slot as usize] = name << NAME_BITS | NAMED;
        }
        Origins { all, at: None }
    }

    pub(crate) fn origin(&mut self) {
        if self.origins.all.iter().all(|word| *word == 0) {
            return;
        }
        if self.origins.at.is_none() {
            let at = self.data.len().next_multiple_of(4);
            self.data.resize(at, 0);
            let words = self.origins.all.iter().flat_map(|word| word.to_le_bytes());
            self.data.extend(words);
            self.origins.at = Some(at as u32);
        }
        self.e(I::Call(self.fb + F_ORIGIN));
    }

    pub(crate) fn same_place(&mut self, t: &Ty) {
        if let Ty::Fn(_) = t {
            let right = self.tmp(ValType::I32);
            self.e(I::LocalSet(right));
            self.origin();
            self.e(I::LocalGet(right));
            self.origin();
        }
        self.e(I::I32Eq);
    }

    pub(crate) fn origin_fn(&self) -> WFunction {
        let Some(table) = self.origins.at else {
            return build(0, vec![I::Unreachable, I::End]);
        };
        let (f, word) = (0, 1);
        let own = (1 << NAME_BITS) - 1;
        build(
            1,
            vec![
                I::Loop(BlockType::Empty),
                I::LocalGet(f),
                I::I32Eqz,
                I::LocalGet(f),
                I::I32Const(own),
                I::I32And,
                I::I32Or,
                I::If(BlockType::Empty),
                I::LocalGet(f),
                I::Return,
                I::End,
                I::LocalGet(f),
                I::I32Load(ma(0, 2)),
                I::I32Const(2),
                I::I32Shl,
                I::I32Load(ma(table, 2)),
                I::LocalTee(word),
                I::I32Eqz,
                I::If(BlockType::Empty),
                I::LocalGet(f),
                I::Return,
                I::End,
                I::LocalGet(word),
                I::I32Const(0),
                I::I32GtS,
                I::If(BlockType::Empty),
                I::LocalGet(word),
                I::Return,
                I::End,
                I::LocalGet(f),
                I::I32Load(ma(8, 2)),
                I::LocalSet(f),
                I::LocalGet(word),
                I::I32Const(WRAPPED),
                I::I32Eq,
                I::BrIf(0),
                I::LocalGet(f),
                I::Return,
                I::End,
                I::Unreachable,
                I::End,
            ],
        )
    }
}
