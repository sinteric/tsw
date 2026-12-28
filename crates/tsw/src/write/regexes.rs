use std::collections::HashMap;

use wasm_encoder::{Function as WFunction, Instruction as I};

use crate::ir::Expr;
use crate::layout::F_REGEX;
use crate::regex::Room;
use crate::types::{Ro, Ty};

use super::Out;
use super::fixed::Fixed;

impl<'c> Out<'c> {
    pub(crate) fn regex_place(&mut self, r: usize, st: usize) -> i32 {
        if let Some(at) = self.regex_at.get(&r) {
            return *at;
        }
        let slot = self.regex_slots.len() as u64;
        self.regex_slots.push(r);
        let regex = &self.regexes[r];
        let named = regex.names.iter().any(Option::is_some);
        let names = regex.names.iter().filter(|_| named);
        let names = names.map(|n| Fixed::Text(n.as_deref().unwrap_or("").into()));
        let parts = [
            Fixed::Text(regex.source.as_str().into()),
            Fixed::Text(regex.flags.as_str().into()),
            Fixed::Bits(slot),
            Fixed::Bits(regex.names.len() as u64),
            Fixed::List(names.collect()),
            Fixed::Bits(0),
        ];
        let whole = Fixed::Object(st, parts.into());
        let at = self.word_of(&whole, &Ty::Struct(st, Ro::Deep)) as i32;
        self.regex_at.insert(r, at);
        self.placed(&Fixed::Regex(r, st), at as u64);
        at
    }

    pub(crate) fn regex_fns(&mut self) -> Vec<WFunction> {
        let mut tables = HashMap::new();
        let mut out = vec![];
        for r in &self.regex_slots {
            let mut room = Room {
                fb: self.fb,
                data: &mut self.data,
                tables: &mut tables,
            };
            out.push(self.regexes[*r].function(&mut room));
        }
        out
    }

    pub(crate) fn found(&mut self, args: &'c [Expr]) {
        let [id, text, from, spots] = args else {
            unreachable!("a search takes a pattern, a text, a place and a list")
        };
        self.expr(id);
        self.e(I::I32WrapI64);
        self.expr(text);
        self.expr(from);
        self.e(I::I32WrapI64);
        self.expr(spots);
        self.e(I::Call(self.fb + F_REGEX));
    }
}
