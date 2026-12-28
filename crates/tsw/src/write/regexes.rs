use std::collections::HashMap;

use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::ir::Expr;
use crate::layout::F_REGEX;
use crate::regex::{Regex, Room};
use crate::textform::TextForms;
use crate::types::{Ro, Ty};

use super::Out;
use super::fixed::Fixed;

pub(crate) enum Slot {
    Written(usize),
    Forms(Box<Regex>),
}

impl<'c> Out<'c> {
    pub(crate) fn regex_place(&mut self, r: usize, st: usize) -> i32 {
        if let Some(at) = self.regex_at.get(&r) {
            return *at;
        }
        let slot = self.regex_slots.len() as u64;
        self.regex_slots.push(Slot::Written(r));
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
        for slot in &self.regex_slots {
            let regex = match slot {
                Slot::Written(r) => &self.regexes[*r],
                Slot::Forms(regex) => regex,
            };
            let mut room = Room {
                fb: self.fb,
                data: &mut self.data,
                tables: &mut tables,
            };
            out.push(regex.function(&mut room));
        }
        out
    }

    fn form_slots(&mut self, all: &TextForms) -> Vec<usize> {
        if let Some(slots) = self.form_at.get(all) {
            return slots.clone();
        }
        let first = self.regex_slots.len();
        let regexes = all
            .in_parts()
            .map(|part| Slot::Forms(Box::new(Regex::of_forms(part))));
        self.regex_slots.extend(regexes);
        let slots: Vec<usize> = (first..self.regex_slots.len()).collect();
        self.form_at.insert(all.clone(), slots.clone());
        slots
    }

    pub(crate) fn has_form(&mut self, all: &TextForms) {
        let text = self.tmp(ValType::I32);
        self.e(I::LocalSet(text));
        for (i, slot) in self.form_slots(all).into_iter().enumerate() {
            self.e(I::I32Const(slot as i32));
            self.e(I::LocalGet(text));
            self.e(I::I32Const(0));
            self.e(I::I32Const(0));
            self.e(I::Call(self.fb + F_REGEX));
            if i > 0 {
                self.e(I::I32Or);
            }
        }
    }

    pub(crate) fn check_form(&mut self, all: &TextForms) {
        let text = self.tmp(ValType::I32);
        self.e(I::LocalTee(text));
        self.has_form(all);
        self.stop_if_zero();
        self.e(I::LocalGet(text));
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
