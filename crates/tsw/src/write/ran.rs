use std::collections::HashMap;
use std::rc::Rc;

use crate::check::Checked;
use crate::ir::{FuncId, Src};
use crate::layout::ENV_TID;
use crate::library::GENERATOR;
use crate::types::{Num, Ro, Ty};
use crate::typetab::ERROR_SITE;

use super::Out;
use super::errors::HEAD;
use super::fixed::Fixed;
use super::still::{keeps_what_changes, may_change};
use super::stmt::element;

const MOST_BYTES: usize = 4 << 20;
const WALKS: [&str; 3] = ["Items", "Places", "Numbered"];

pub(crate) enum Block {
    Object(usize, Vec<Fixed>),
    List(Ty, Vec<Fixed>),
    Function(FuncId, Vec<Fixed>),
    Cell(Ty, Fixed),
}

pub(crate) struct Ran {
    pub(crate) blocks: Rc<[Block]>,
    places: HashMap<usize, usize>,
    to_fill: Vec<usize>,
    filling: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Unheld {
    TooBig,
    Generator,
    Walk,
    Untyped(usize),
    Changing(FuncId),
}

pub(crate) struct Reading<'o, 'c> {
    checked: &'c Checked,
    out: &'o Out<'c>,
    memory: &'o [u8],
    heap: u32,
    functions: HashMap<i32, FuncId>,
    seen: HashMap<u32, usize>,
    texts: HashMap<u32, Rc<str>>,
    to_read: Vec<(usize, u32, Ty)>,
    bytes: usize,
    pub(crate) blocks: Vec<Block>,
}

impl Ran {
    pub(crate) fn of(blocks: Vec<Block>) -> Ran {
        Ran {
            blocks: blocks.into(),
            places: HashMap::new(),
            to_fill: vec![],
            filling: false,
        }
    }

    pub(crate) fn functions(&self) -> Vec<FuncId> {
        let mut out = vec![];
        for b in self.blocks.iter() {
            let parts = match b {
                Block::Object(_, all) | Block::List(_, all) => &all[..],
                Block::Function(f, all) => {
                    out.push(*f);
                    &all[..]
                }
                Block::Cell(_, v) => std::slice::from_ref(v),
            };
            for v in parts {
                functions_in(v, &mut out);
            }
        }
        out
    }
}

pub(crate) fn functions_in(v: &Fixed, out: &mut Vec<FuncId>) {
    match v {
        Fixed::Function(f) => out.push(*f),
        Fixed::There(v) | Fixed::Box(_, v, _) => functions_in(v, out),
        Fixed::Object(_, all) | Fixed::List(all) => {
            for v in all.iter() {
                functions_in(v, out);
            }
        }
        Fixed::Held(_)
        | Fixed::Ran(_)
        | Fixed::Bits(_)
        | Fixed::Text(_)
        | Fixed::Dec(_)
        | Fixed::Nothing
        | Fixed::Regex(..) => {}
    }
}

impl<'o, 'c> Reading<'o, 'c> {
    pub(crate) fn new(
        (checked, out): (&'c Checked, &'o Out<'c>),
        memory: &'o [u8],
        heap: u32,
    ) -> Reading<'o, 'c> {
        let slots = out.fn_at.iter().enumerate();
        let functions = slots.filter_map(|(f, at)| Some((at.slot? as i32, f)));
        Reading {
            checked,
            out,
            memory,
            heap,
            functions: functions.collect(),
            seen: HashMap::new(),
            texts: HashMap::new(),
            to_read: vec![],
            bytes: 0,
            blocks: vec![],
        }
    }

    fn bytes<const N: usize>(&self, at: u32) -> [u8; N] {
        let at = at as usize;
        let bytes = &self.memory[at..at + N];
        bytes.try_into().expect("the length is written above")
    }

    fn word(&self, at: u32) -> u32 {
        u32::from_le_bytes(self.bytes(at))
    }

    fn holds(&mut self, bytes: usize) -> Result<(), Unheld> {
        self.bytes += bytes;
        if self.bytes > MOST_BYTES {
            return Err(Unheld::TooBig);
        }
        Ok(())
    }

    pub(crate) fn whole(&mut self, t: &Ty, at: u32) -> Result<Fixed, Unheld> {
        let v = self.value(t, at)?;
        while let Some((i, p, t)) = self.to_read.pop() {
            self.blocks[i] = self.block(p, &t)?;
        }
        Ok(v)
    }

    fn value(&mut self, t: &Ty, at: u32) -> Result<Fixed, Unheld> {
        Ok(match t {
            Ty::Null(x, _) if !x.is_ptr() => match self.word(at + 8) {
                0 => Fixed::Nothing,
                _ => Fixed::There(Box::new(self.value(x, at)?)),
            },
            t if t.there().is_ptr() => match self.word(at) {
                0 => Fixed::Nothing,
                p => self.pointed(t.there(), p)?,
            },
            t => Fixed::Bits(self.scalar(t, at)),
        })
    }

    fn scalar(&self, t: &Ty, at: u32) -> u64 {
        let Some(n) = t.num() else {
            return i64::from(self.word(at).cast_signed()).cast_unsigned();
        };
        match n {
            Num::F64 => {
                let v = f64::from_le_bytes(self.bytes(at));
                if v.is_nan() { f64::NAN } else { v }.to_bits()
            }
            Num::F32 => {
                let v = f32::from_le_bytes(self.bytes(at));
                u64::from(if v.is_nan() { f32::NAN } else { v }.to_bits())
            }
            n => {
                let bytes = n.bytes() as usize;
                let mut word = [0; 8];
                word[..bytes].copy_from_slice(&self.memory[at as usize..][..bytes]);
                let v = u64::from_le_bytes(word);
                let free = 64 - 8 * bytes as u32;
                if n.signed() {
                    (v << free).cast_signed().wrapping_shr(free).cast_unsigned()
                } else {
                    v
                }
            }
        }
    }

    fn stands(&self, t: &Ty) -> Result<(), Unheld> {
        let Ty::Struct(st, _) = t else {
            return Ok(());
        };
        match self.out.t.structs[*st].own.as_deref() {
            Some(own) if own.kind == GENERATOR => Err(Unheld::Generator),
            Some(own) if own.steps() || WALKS.contains(&own.kind) => Err(Unheld::Walk),
            _ => Ok(()),
        }
    }

    fn pointed(&mut self, t: &Ty, p: u32) -> Result<Fixed, Unheld> {
        self.stands(t)?;
        match t {
            Ty::Str | Ty::Forms(_) => {
                if let Some(text) = self.texts.get(&p) {
                    return Ok(Fixed::Text(Rc::clone(text)));
                }
                let n = self.word(p) as usize;
                self.holds(n)?;
                let text = &self.memory[p as usize + 8..][..n];
                let text = std::str::from_utf8(text).expect("a text is UTF-8");
                let text: Rc<str> = text.into();
                self.texts.insert(p, Rc::clone(&text));
                return Ok(Fixed::Text(text));
            }
            Ty::Dec => return Ok(Fixed::Dec(self.bytes(p))),
            _ => {}
        }
        if let Some(v) = self.out.placed_at(p) {
            return Ok(v.clone());
        }
        if *t == Ty::Made {
            self.named(p)?;
        }
        if let Some(i) = self.seen.get(&p) {
            return Ok(Fixed::Ran(*i));
        }
        let i = self.blocks.len();
        self.blocks.push(Block::Cell(Ty::Void, Fixed::Nothing));
        self.seen.insert(p, i);
        self.to_read.push((i, p, t.clone()));
        Ok(Fixed::Ran(i))
    }

    fn made(&self, p: u32) -> Option<&'o Ty> {
        let id = self.word(p.checked_sub(HEAD as u32).filter(|_| p >= self.heap)?);
        self.out.tids.get((id as usize).checked_sub(1)?)
    }

    fn named(&self, p: u32) -> Result<(), Unheld> {
        match self.made(p) {
            Some(t @ Ty::Struct(st, _))
                if self.out.t.class_of(t).is_some() && may_change(self.checked, t) =>
            {
                Err(Unheld::Untyped(*st))
            }
            _ => Ok(()),
        }
    }

    fn boxed(&self, st: usize, on: &Ty, own: &Ty) -> Result<Ty, Unheld> {
        let Ty::Mix(all) = on else {
            return Ok(own.clone());
        };
        let here = |t: &&Ty| self.out.t.sort(t).is_some_and(|s| s.boxed() == st);
        let mut part = None;
        for t in all.iter().filter(here) {
            self.stands(t)?;
            part.get_or_insert(t);
        }
        Ok(part.unwrap_or(own).clone())
    }

    fn block(&mut self, p: u32, t: &Ty) -> Result<Block, Unheld> {
        if p < self.heap {
            return self.list(p, element(t));
        }
        let id = self.word(p - HEAD as u32).cast_signed();
        if let Some(slot) = id.checked_sub(ENV_TID).filter(|slot| *slot >= 0) {
            return self.function(p, self.functions[&slot]);
        }
        let made = self.out.tids[id as usize - 1].clone();
        let Ty::Struct(st, _) = made else {
            return self.list(p, element(&made));
        };
        let def = Rc::clone(&self.out.t.structs[st]);
        self.holds(self.out.struct_size(st) as usize)?;
        let mut parts = vec![];
        for (i, (_, own)) in def.fields.iter().enumerate() {
            let own = self.boxed(st, t, own)?;
            parts.push(self.value(&own, p + self.out.field_off(st, i))?);
        }
        if def.name.starts_with("$cell<") {
            let v = parts.pop().expect("a shared variable has a value");
            return Ok(Block::Cell(def.fields[0].1.clone(), v));
        }
        self.settled(st, &mut parts);
        Ok(Block::Object(st, parts))
    }

    fn settled(&self, st: usize, parts: &mut [Fixed]) {
        let t = &self.out.t;
        if t.structs[st].table {
            let walked = t.field_named(st, "walked").expect("a table says so");
            parts[walked] = Fixed::Bits(1);
            if let Some(stale) = self.out.stale_field(st) {
                parts[stale] = Fixed::Bits(1);
            }
        }
        if t.made_from(t.error).contains(&st) {
            parts[ERROR_SITE] = Fixed::Bits(0);
        }
    }

    fn list(&mut self, p: u32, el: &Ty) -> Result<Block, Unheld> {
        let (n, data) = (self.word(p), self.word(p + 8));
        self.holds((n as usize) << el.elem_shift())?;
        let mut all = Vec::with_capacity(n as usize);
        for i in 0..n {
            all.push(self.value(el, data + (i << el.elem_shift()))?);
        }
        Ok(Block::List(el.clone(), all))
    }

    fn function(&mut self, p: u32, f: FuncId) -> Result<Block, Unheld> {
        let out = self.out;
        if keeps_what_changes(self.checked, out.func(f)) {
            return Err(Unheld::Changing(f));
        }
        let mut parts = vec![];
        let mut at = p + 8;
        for c in out.caps(f) {
            let ty = &out.func(f).locals[c.inner].ty;
            match c.src {
                Src::Me => {}
                Src::Cell(_) => {
                    parts.push(self.pointed(ty, self.word(at))?);
                    at += 8;
                }
                Src::Value(_) => {
                    parts.push(self.value(ty, at)?);
                    at += 8 * ty.slots();
                }
            }
        }
        self.holds((at - p) as usize)?;
        Ok(Block::Function(f, parts))
    }
}

impl Out<'_> {
    pub(crate) fn ran_place(&mut self, i: usize) -> usize {
        if let Some(at) = self.ran.places.get(&i) {
            return *at;
        }
        let blocks = Rc::clone(&self.ran.blocks);
        let at = match &blocks[i] {
            Block::Object(st, _) => self.made_room(*st),
            Block::List(el, all) => self.list_room(el, all.len()).0,
            Block::Function(f, _) => {
                let slots = self.kept_types(*f).iter().map(Ty::slots).sum();
                self.function_room(*f, slots)
            }
            Block::Cell(t, _) => {
                let st = self.cell_struct(t);
                self.made_room(st)
            }
        };
        self.ran.places.insert(i, at);
        self.ran.to_fill.push(i);
        if !self.ran.filling {
            self.ran.filling = true;
            while let Some(i) = self.ran.to_fill.pop() {
                self.fill(&blocks[i], self.ran.places[&i]);
            }
            self.ran.filling = false;
        }
        at
    }

    fn cell_struct(&mut self, t: &Ty) -> usize {
        let Ty::Struct(st, _) = self.cell_ty(t) else {
            unreachable!("a shared variable is a block of its own")
        };
        st
    }

    fn kept_types(&mut self, f: FuncId) -> Vec<Ty> {
        let mut out = vec![];
        for c in self.caps(f) {
            let ty = &self.func(f).locals[c.inner].ty;
            match c.src {
                Src::Me => {}
                Src::Cell(_) => out.push(self.cell_ty(ty)),
                Src::Value(_) => out.push(ty.clone()),
            }
        }
        out
    }

    fn fill(&mut self, b: &Block, at: usize) {
        match b {
            Block::Object(st, parts) => {
                let st = Ty::Struct(*st, Ro::Mut);
                self.fill_fields(&st, parts, at);
            }
            Block::Cell(t, v) => {
                let st = self.cell_ty(t);
                self.fill_fields(&st, std::slice::from_ref(v), at);
            }
            Block::List(el, all) => {
                let data = at + 16;
                for (i, v) in all.iter().enumerate() {
                    self.put_fixed(v, el, data + (i << el.elem_shift()));
                }
            }
            Block::Function(f, parts) => {
                let mut to = at + 8;
                for (ty, v) in self.kept_types(*f).iter().zip(parts) {
                    self.put_fixed(v, ty, to);
                    to += 8 * ty.slots() as usize;
                }
            }
        }
    }

    fn fill_fields(&mut self, on: &Ty, parts: &[Fixed], at: usize) {
        let Ty::Struct(st, _) = on else {
            unreachable!("only an object has fields")
        };
        for (i, v) in parts.iter().enumerate() {
            let ty = self.t.fields(*st)[i].1.clone();
            self.put_fixed(v, &ty, at + self.field_off(*st, i) as usize);
        }
    }
}
