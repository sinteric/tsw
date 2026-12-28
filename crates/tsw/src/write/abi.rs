use std::rc::Rc;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::decops::{DEC_FLAGS, DEC_SIZE, MAX_SCALE};
use crate::known::Value;
use crate::layout::{F_ALLOC, F_LIFT_STR, MAX_BYTES, RET_AREA, STR_HEAD, TID_RAW, ma};
use crate::sites::TrapKind;
use crate::types::{Num, Ro, Ty};

use super::Out;
use super::across::Way;
use super::shape::{CasesAt, MAX_FLAT_PARAMS, Sig, align_to, is_compound, is_text, tag_width};

pub(crate) type Emit<'a, 'c> = &'a dyn Fn(&mut Out<'c>);

impl<'c> Out<'c> {
    pub(crate) fn enum_width(&self, i: usize) -> u32 {
        tag_width(self.t.lits[i].members.len())
    }

    fn enum_store(&mut self, i: usize, off: u32) {
        self.store_width(self.enum_width(i), off);
    }

    fn enum_load(&mut self, i: usize, off: u32) {
        self.load_width(self.enum_width(i), off);
    }

    pub(crate) fn store_width(&mut self, w: u32, off: u32) {
        match w {
            1 => self.e(I::I32Store8(ma(off, 0))),
            2 => self.e(I::I32Store16(ma(off, 1))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    pub(crate) fn load_width(&mut self, w: u32, off: u32) {
        match w {
            1 => self.e(I::I32Load8U(ma(off, 0))),
            2 => self.e(I::I32Load16U(ma(off, 1))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    pub(crate) fn check_tag(&mut self, l: u32, n: usize) {
        self.get(l);
        self.e(I::I32Const(n as i32));
        self.e(I::I32GeU);
        self.trap_if();
    }

    fn union_layout(&self, u: usize) -> CasesAt {
        let cases = self.cases_of(&Ty::Union(u, Ro::Mut));
        self.cases_layout(&cases.unwrap_or_default())
    }

    fn lower_tagged(&mut self, u: usize, v: u32, addr: u32, off: u32) {
        let CasesAt { tag: tn, first, .. } = self.union_layout(u);
        let tag = self.tmp(ValType::I32);
        self.get(v);
        self.e(I::I32Load(ma(self.tag_off(u), 2)));
        let ids = self.kind_ids(u);
        self.id_to_index(&ids);
        self.e(I::LocalSet(tag));
        self.get(addr);
        self.get(tag);
        self.store_width(tn, off);
        for (vi, st) in self.t.unions[u].variants.clone().into_iter().enumerate() {
            let parts = self.case_parts(u, st);
            if parts.is_empty() {
                continue;
            }
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            for (at, fo) in parts {
                self.lower_field((st, at), v, addr, off + first + fo);
            }
            self.e(I::End);
        }
    }

    fn lower_field(&mut self, (st, at): (usize, usize), v: u32, addr: u32, off: u32) {
        let ft = self.t.fields(st)[at].1.clone();
        let x = self.new_local(&ft);
        self.get(v);
        self.load(&ft, self.field_off(st, at));
        self.set_vals(x, &ft);
        self.lower_mem(&ft, x, addr, off);
    }

    fn lift_field(&mut self, (st, at): (usize, usize), obj: u32, addr: u32, off: u32) {
        let ft = self.t.fields(st)[at].1.clone();
        self.get(obj);
        self.lift_mem(&ft, addr, off);
        self.store(&ft, self.field_off(st, at));
    }

    fn lift_tagged(&mut self, u: usize, addr: u32, off: u32) {
        let CasesAt { tag: tn, first, .. } = self.union_layout(u);
        let vars = self.t.unions[u].variants.clone();
        let tag = self.tmp(ValType::I32);
        self.get(addr);
        self.load_width(tn, off);
        self.e(I::LocalSet(tag));
        self.check_tag(tag, vars.len());
        let out = self.tmp(ValType::I32);
        let ids = self.kind_ids(u);
        for ((vi, st), id) in vars.into_iter().enumerate().zip(ids) {
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            let obj = self.new_struct(st);
            self.get(obj);
            self.e(I::LocalTee(out));
            self.e(I::I32Const(id));
            self.e(I::I32Store(ma(self.tag_off(u), 2)));
            for (at, fo) in self.case_parts(u, st) {
                self.lift_field((st, at), obj, addr, off + first + fo);
            }
            self.e(I::End);
        }
        self.get(out);
    }

    fn cases_from_mem(&mut self, cases: &[Vec<Ty>], addr: u32, off: u32) {
        let CasesAt { tag: tn, first, .. } = self.cases_layout(cases);
        let join = self.join_of(cases);
        let tag = self.tmp(ValType::I32);
        self.get(addr);
        self.load_width(tn, off);
        self.e(I::LocalSet(tag));
        let outs: Vec<u32> = join.iter().map(|vt| self.tmp(*vt)).collect();
        for (o, vt) in outs.iter().zip(&join) {
            self.zero(*vt);
            self.e(I::LocalSet(*o));
        }
        for (vi, fields) in cases.iter().enumerate() {
            if fields.is_empty() {
                continue;
            }
            let (_, _, offs) = self.case_layout(fields);
            let case = self.case_flat(fields);
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            for (ft, fo) in fields.iter().zip(offs) {
                self.flat_from_mem(ft, addr, off + first + fo);
            }
            let ls: Vec<u32> = case.iter().map(|vt| self.tmp(*vt)).collect();
            for l in ls.iter().rev() {
                self.e(I::LocalSet(*l));
            }
            for (j, l) in ls.iter().enumerate() {
                self.get(*l);
                join_from(self, case[j], join[j]);
                self.e(I::LocalSet(outs[j]));
            }
            self.e(I::End);
        }
        self.get(tag);
        for o in outs {
            self.get(o);
        }
    }

    fn cases_to_mem(
        &mut self,
        cases: &[Vec<Ty>],
        flat: &mut impl Iterator<Item = u32>,
        addr: u32,
        off: u32,
    ) {
        let CasesAt { tag: tn, first, .. } = self.cases_layout(cases);
        let join = self.join_of(cases);
        let tag = flat.next().expect("one flat value per word");
        let joined: Vec<u32> = join
            .iter()
            .map(|_| flat.next().expect("one flat value per word"))
            .collect();
        self.check_tag(tag, cases.len());
        self.get(addr);
        self.get(tag);
        self.store_width(tn, off);
        for (vi, fields) in cases.iter().enumerate() {
            if fields.is_empty() {
                continue;
            }
            let (_, _, offs) = self.case_layout(fields);
            let case = self.case_flat(fields);
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            let ls: Vec<u32> = case.iter().map(|vt| self.tmp(*vt)).collect();
            for (j, l) in ls.iter().enumerate() {
                self.get(joined[j]);
                split_from(self, join[j], case[j]);
                self.e(I::LocalSet(*l));
            }
            let mut it = ls.into_iter();
            for (ft, fo) in fields.iter().zip(offs) {
                self.flat_to_mem(ft, &mut it, addr, off + first + fo);
            }
            self.e(I::End);
        }
    }

    fn check_enum(&mut self, i: usize) {
        let v = self.tmp(ValType::I32);
        self.e(I::LocalTee(v));
        self.e(I::I32Const(self.t.lits[i].members.len() as i32));
        self.e(I::I32GeU);
        self.trap_if();
        self.get(v);
    }

    fn lit_in(&mut self, set: usize) {
        self.check_enum(set);
        let ids = self.set_ids(set);
        self.index_to_id(&ids);
    }

    fn lit_out(&mut self, set: usize) {
        let ids = self.set_ids(set);
        self.id_to_index(&ids);
    }

    fn check_fn_value(&mut self) {
        let v = self.tmp(ValType::I32);
        for i in [
            I::LocalTee(v),
            I::I32Const(3),
            I::I32And,
            I::I32Const(super::fncalls::HOST_FN),
            I::I32Ne,
            I::LocalGet(v),
            I::I32Const(7),
            I::I32And,
            I::LocalGet(v),
            I::I32Eqz,
            I::I32Or,
            I::I32And,
        ] {
            self.e(i);
        }
        self.trap_if();
        self.get(v);
    }

    fn check_places(&mut self) {
        let v = self.tmp(ValType::I32);
        self.e(I::LocalTee(v));
        self.e(I::I32Const(MAX_SCALE));
        self.e(I::I32GtU);
        self.trap_if();
        self.get(v);
    }

    fn check_choice(&mut self, n: Num, vals: &[Value]) {
        let x = self.is_among(n, vals);
        self.e(I::I32Eqz);
        self.trap_if();
        self.get(x);
    }

    fn lift_decimal(&mut self, addr: u32, off: u32) {
        let d = self.alloc_raw(DEC_SIZE as u32);
        for o in [0, 8] {
            self.get(d);
            self.get(addr);
            self.e(I::I64Load(ma(off + o, 3)));
            self.e(I::I64Store(ma(o, 3)));
        }
        let flags = |cx: &mut Self| {
            cx.get(d);
            cx.e(I::I32Load(ma(DEC_FLAGS, 2)));
        };
        flags(self);
        self.e(I::I32Const(0x7fff_ff00));
        self.e(I::I32And);
        self.trap_if();
        flags(self);
        self.e(I::I32Const(255));
        self.e(I::I32And);
        self.e(I::I32Const(MAX_SCALE));
        self.e(I::I32GtU);
        self.trap_if();
        flags(self);
        self.e(I::I32Const(31));
        self.e(I::I32ShrU);
        self.get(d);
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Eqz);
        self.get(d);
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::I32Eqz);
        self.e(I::I32And);
        self.e(I::I32And);
        self.trap_if();
        self.get(d);
    }

    pub(crate) fn get(&mut self, l: u32) {
        self.e(I::LocalGet(l));
    }

    fn scratch(&mut self, t: &Ty) -> u32 {
        let size = self.size_align(t).0;
        self.alloc_raw(size)
    }

    pub(crate) fn alloc_raw(&mut self, size: u32) -> u32 {
        self.e(I::I32Const(size as i32));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let b = self.tmp(ValType::I32);
        self.e(I::LocalSet(b));
        b
    }

    pub(crate) fn trap_if(&mut self) {
        self.e(I::If(BlockType::Empty));
        self.e(I::Unreachable);
        self.e(I::End);
    }

    pub(crate) fn guard_count(&mut self, n: u32, size: u32) {
        if size > 1 {
            self.get(n);
            self.e(I::I32Const((MAX_BYTES as u32 / size) as i32));
            self.e(I::I32GtU);
            self.trap_if();
        }
    }

    pub(crate) fn spill_to(&mut self, t: &Ty) -> u32 {
        let vals = t.vals();
        let l = self.n_params + self.locals.len() as u32;
        self.locals.extend(vals.iter().copied());
        for j in (0..vals.len() as u32).rev() {
            self.e(I::LocalSet(l + j));
        }
        l
    }

    pub(crate) fn lower_mem(&mut self, t: &Ty, v: u32, addr: u32, off: u32) {
        match t {
            Ty::Num(n) | Ty::Nums(n, _) => {
                self.get(addr);
                self.get(v);
                self.e(n.store(off));
            }
            Ty::Bool => {
                self.get(addr);
                self.get(v);
                self.e(I::I32Store8(ma(off, 0)));
            }
            Ty::Lits(i) => {
                self.get(addr);
                self.get(v);
                self.lit_out(*i);
                self.enum_store(*i, off);
            }
            Ty::Str | Ty::Forms(_) => {
                self.get(addr);
                self.get(v);
                self.e(I::I32Const(STR_HEAD));
                self.e(I::I32Add);
                self.e(I::I32Store(ma(off, 2)));
                self.get(addr);
                self.get(v);
                self.e(I::I32Load(ma(0, 2)));
                self.e(I::I32Store(ma(off + 4, 2)));
            }
            Ty::Dec => {
                for o in [0, 8] {
                    self.get(addr);
                    self.get(v);
                    self.e(I::I64Load(ma(o, 3)));
                    self.e(I::I64Store(ma(off + o, 3)));
                }
            }
            Ty::Array(el, ..) => self.lower_list(el, v, addr, off),
            Ty::Struct(i, _) if let Some(w) = self.t.wires.get(i) => {
                self.lower_wire(&Rc::clone(w), v, addr, off);
            }
            t if self.t.is_tree(t) => {
                self.get(addr);
                self.get(v);
                self.across_tree(t, Way::Lower);
                self.e(I::I32Store(ma(off, 2)));
            }
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Mix(_) => {
                self.lower_block(t, v, addr, off);
            }
            Ty::Null(x, _) => self.lower_option(x, v, addr, off),
            _ => {
                if let Ty::Fn(_) = t {
                    self.pass_out(v);
                }
                self.get(addr);
                self.get(v);
                self.e(I::I32Store(ma(off, 2)));
            }
        }
    }

    pub(crate) fn lower_block(&mut self, t: &Ty, v: u32, addr: u32, off: u32) {
        if let Some(arms) = self.t.arms_across(t) {
            return self.lower_kinds((t, &arms), v, addr, off);
        }
        match t {
            Ty::Struct(i, _) => self.lower_record(*i, v, addr, off),
            Ty::Union(u, _) | Ty::Cases(u, ..) => self.lower_tagged(*u, v, addr, off),
            _ => unreachable!("only an object or a union has a block of its own"),
        }
    }

    pub(crate) fn lift_block(&mut self, t: &Ty, addr: u32, off: u32) {
        if let Some(arms) = self.t.arms_across(t) {
            return self.lift_kinds((t, &arms), addr, off);
        }
        match t {
            Ty::Struct(i, _) => self.lift_record(*i, addr, off),
            Ty::Union(u, _) | Ty::Cases(u, ..) => self.lift_tagged(*u, addr, off),
            _ => unreachable!("only an object or a union has a block of its own"),
        }
    }

    fn lower_record(&mut self, i: usize, v: u32, addr: u32, off: u32) {
        for (k, fo) in self.field_offsets(i).into_iter().enumerate() {
            self.lower_field((i, k), v, addr, off + fo);
        }
    }

    fn lower_option(&mut self, x: &Ty, v: u32, addr: u32, off: u32) {
        let present = if x.is_ptr() { v } else { v + 1 };
        self.get(addr);
        self.get(present);
        if x.is_ptr() {
            self.e(I::I32Const(0));
            self.e(I::I32Ne);
        }
        self.e(I::I32Store8(ma(off, 0)));
        self.get(present);
        self.e(I::If(BlockType::Empty));
        let po = self.payload_off(x);
        self.lower_mem(x, v, addr, off + po);
        self.e(I::End);
    }

    fn lower_list(&mut self, el: &Ty, arr: u32, addr: u32, off: u32) {
        let size = self.size_align(el).0;
        let n = self.tmp(ValType::I32);
        self.get(arr);
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(n));
        self.guard_count(n, size);
        self.get(n);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Mul);
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let blk = self.tmp(ValType::I32);
        self.e(I::LocalSet(blk));
        self.lower_elements(el, (arr, n), (blk, size));
        self.get(addr);
        self.get(blk);
        self.e(I::I32Store(ma(off, 2)));
        self.get(addr);
        self.get(n);
        self.e(I::I32Store(ma(off + 4, 2)));
    }

    fn lower_elements(&mut self, el: &Ty, (arr, n): (u32, u32), (blk, size): (u32, u32)) {
        if matches!(el, Ty::Num(_)) {
            self.get(blk);
            self.get(arr);
            self.e(I::I32Load(ma(8, 2)));
            self.copy_bytes(n, size);
            return;
        }
        let (i, data, dst) = self.list_loop_head(arr, n);
        let x = self.new_local(el);
        self.get(data);
        self.get(i);
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
        self.load(el, 0);
        self.set_vals(x, el);
        self.get(blk);
        self.get(i);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Mul);
        self.e(I::I32Add);
        self.e(I::LocalSet(dst));
        self.lower_mem(el, x, dst, 0);
        self.list_loop_tail(i);
    }

    fn copy_bytes(&mut self, n: u32, size: u32) {
        self.get(n);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Mul);
        self.e(I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        });
    }

    pub(crate) fn list_loop_head(&mut self, arr: u32, n: u32) -> (u32, u32, u32) {
        let data = self.tmp(ValType::I32);
        self.get(arr);
        self.e(I::I32Load(ma(8, 2)));
        self.e(I::LocalSet(data));
        let i = self.tmp(ValType::I32);
        let at = self.tmp(ValType::I32);
        self.e(I::I32Const(0));
        self.e(I::LocalSet(i));
        self.e(I::Block(BlockType::Empty));
        self.e(I::Loop(BlockType::Empty));
        self.get(i);
        self.get(n);
        self.e(I::I32GeU);
        self.e(I::BrIf(1));
        (i, data, at)
    }

    pub(crate) fn list_loop_tail(&mut self, i: u32) {
        self.get(i);
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(i));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
    }

    pub(crate) fn lift_mem(&mut self, t: &Ty, addr: u32, off: u32) {
        match t {
            Ty::Num(n) => {
                self.get(addr);
                self.e(n.load(off));
            }
            Ty::Nums(n, vals) => {
                self.get(addr);
                self.e(n.load(off));
                self.check_choice(*n, vals);
            }
            Ty::Bool => {
                self.get(addr);
                self.e(I::I32Load8U(ma(off, 0)));
                self.e(I::I32Const(0));
                self.e(I::I32Ne);
            }
            Ty::Lits(i) => {
                self.get(addr);
                self.enum_load(*i, off);
                self.lit_in(*i);
            }
            Ty::Str | Ty::Forms(_) => {
                self.uses_inbox = true;
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.get(addr);
                self.e(I::I32Load(ma(off + 4, 2)));
                self.e(I::Call(self.fb + F_LIFT_STR));
                self.check_text(t);
            }
            Ty::Dec => self.lift_decimal(addr, off),
            Ty::Places => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.check_places();
            }
            Ty::Array(el, ..) => {
                let a = self.lift_list(el, addr, off);
                self.get(a);
            }
            Ty::Struct(i, _) if let Some(w) = self.t.wires.get(i) => {
                self.lift_wire(&Rc::clone(w), addr, off);
            }
            t if self.t.is_tree(t) => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.across_tree(t, Way::Lift);
            }
            Ty::Struct(..) | Ty::Union(..) | Ty::Cases(..) | Ty::Mix(_) => {
                self.lift_block(t, addr, off);
            }
            Ty::Null(x, _) => self.lift_option(t, x, addr, off),
            Ty::Fn(_) => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.check_fn_value();
            }
            _ => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
            }
        }
    }

    fn lift_record(&mut self, i: usize, addr: u32, off: u32) {
        let obj = self.new_struct(i);
        for (k, fo) in self.field_offsets(i).into_iter().enumerate() {
            self.lift_field((i, k), obj, addr, off + fo);
        }
        self.get(obj);
    }

    fn lift_option(&mut self, t: &Ty, x: &Ty, addr: u32, off: u32) {
        let disc = self.tmp(ValType::I32);
        self.get(addr);
        self.e(I::I32Load8U(ma(off, 0)));
        self.e(I::LocalTee(disc));
        self.e(I::I32Const(1));
        self.e(I::I32GtU);
        self.trap_if();
        let r = self.new_local(t);
        let n = t.vals().len() as u32;
        self.get(disc);
        self.e(I::If(BlockType::Empty));
        let po = self.payload_off(x);
        self.lift_mem(x, addr, off + po);
        if n == 2 {
            self.e(I::LocalSet(r));
            self.e(I::I32Const(1));
            self.e(I::LocalSet(r + 1));
        } else {
            self.e(I::LocalSet(r));
        }
        self.e(I::Else);
        for (j, v) in t.vals().into_iter().enumerate() {
            self.e(match v {
                ValType::I64 => I::I64Const(0),
                ValType::F64 => I::F64Const(0.0.into()),
                ValType::F32 => I::F32Const(0.0.into()),
                _ => I::I32Const(0),
            });
            self.e(I::LocalSet(r + j as u32));
        }
        self.e(I::End);
        for j in 0..n {
            self.get(r + j);
        }
    }

    fn lift_list(&mut self, el: &Ty, addr: u32, off: u32) -> u32 {
        let (size, align) = self.size_align(el);
        let p = self.tmp(ValType::I32);
        self.get(addr);
        self.e(I::I32Load(ma(off, 2)));
        self.e(I::LocalSet(p));
        let n = self.tmp(ValType::I32);
        self.get(addr);
        self.e(I::I32Load(ma(off + 4, 2)));
        self.e(I::LocalSet(n));
        self.guard_count(n, size.max(1));
        self.list_block_check(p, n, size, align);
        let arr = self.new_array(el, n, n);
        if matches!(el, Ty::Num(_)) {
            self.get(arr);
            self.e(I::I32Load(ma(8, 2)));
            self.get(p);
            self.copy_bytes(n, size);
            return arr;
        }
        let (i, data, src) = self.list_loop_head(arr, n);
        self.get(p);
        self.get(i);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Mul);
        self.e(I::I32Add);
        self.e(I::LocalSet(src));
        self.get(data);
        self.get(i);
        self.e(I::I32Const(el.elem_shift() as i32));
        self.e(I::I32Shl);
        self.e(I::I32Add);
        self.lift_mem(el, src, 0);
        self.store(el, 0);
        self.list_loop_tail(i);
        arr
    }

    pub(crate) fn list_block_check(&mut self, p: u32, n: u32, size: u32, align: u32) {
        if size == 0 {
            return;
        }
        self.get(n);
        self.e(I::If(BlockType::Empty));
        self.get(p);
        self.e(I::I32Const(align as i32 - 1));
        self.e(I::I32And);
        self.get(p);
        self.e(I::I32Const(STR_HEAD));
        self.e(I::I32LtU);
        self.e(I::I32Or);
        self.trap_if();
        self.get(p);
        self.e(I::I32Const(STR_HEAD));
        self.e(I::I32Sub);
        self.e(I::I32Load(ma(0, 2)));
        self.get(n);
        self.e(I::I32Const(size as i32));
        self.e(I::I32Mul);
        self.e(I::I32Ne);
        self.trap_if();
        self.e(I::End);
    }

    fn flat_from_mem(&mut self, t: &Ty, addr: u32, off: u32) {
        match t {
            Ty::Num(n) | Ty::Nums(n, _) => {
                self.get(addr);
                self.e(n.load(off));
            }
            Ty::Bool => {
                self.get(addr);
                self.e(I::I32Load8U(ma(off, 0)));
            }
            Ty::Lits(i) => {
                self.get(addr);
                self.enum_load(*i, off);
            }
            Ty::Str | Ty::Forms(_) | Ty::Array(..) => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.get(addr);
                self.e(I::I32Load(ma(off + 4, 2)));
            }
            Ty::Dec => {
                for o in [0, 8] {
                    self.get(addr);
                    self.e(I::I64Load(ma(off + o, 3)));
                }
            }
            Ty::Struct(i, _) if let Some(w) = self.t.wires.get(i) => {
                self.flat_from_mem(&Rc::clone(w).flat(), addr, off);
            }
            t if self.t.is_tree(t) => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
            }
            Ty::Struct(i, _) => {
                let fields = self.t.structs[*i].fields.clone();
                for ((_, ft), fo) in fields.iter().zip(self.field_offsets(*i)) {
                    self.flat_from_mem(ft, addr, off + fo);
                }
            }
            t if let Some(cases) = self.cases_of(t) => self.cases_from_mem(&cases, addr, off),
            Ty::Null(x, _) => {
                self.get(addr);
                self.e(I::I32Load8U(ma(off, 0)));
                let po = self.payload_off(x);
                self.flat_from_mem(x, addr, off + po);
            }
            Ty::Void | Ty::NullLit | Ty::Never => {}
            _ => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
            }
        }
    }

    fn flat_to_mem(&mut self, t: &Ty, flat: &mut impl Iterator<Item = u32>, addr: u32, off: u32) {
        match t {
            Ty::Struct(i, _) if let Some(w) = self.t.wires.get(i) => {
                self.flat_to_mem(&Rc::clone(w).flat(), flat, addr, off);
            }
            t if self.t.is_tree(t) => self.flat_word(t, flat, addr, off),
            Ty::Struct(i, _) => {
                let fields = self.t.structs[*i].fields.clone();
                for ((_, ft), fo) in fields.iter().zip(self.field_offsets(*i)) {
                    self.flat_to_mem(ft, flat, addr, off + fo);
                }
            }
            t if let Some(cases) = self.cases_of(t) => {
                self.cases_to_mem(&cases, flat, addr, off);
            }
            Ty::Null(x, _) => {
                let l = flat.next().expect("one flat value per word");
                self.get(addr);
                self.get(l);
                self.e(I::I32Const(2));
                self.get(l);
                self.e(I::I32Const(2));
                self.e(I::I32LtU);
                self.e(I::Select);
                self.e(I::I32Store8(ma(off, 0)));
                let po = self.payload_off(x);
                self.flat_to_mem(x, flat, addr, off + po);
            }
            Ty::Str | Ty::Forms(_) | Ty::Array(..) => {
                self.flat_word(&Ty::Res(0), flat, addr, off);
                self.flat_word(&Ty::Res(0), flat, addr, off + 4);
            }
            Ty::Dec => {
                self.flat_word(&Ty::I64, flat, addr, off);
                self.flat_word(&Ty::I64, flat, addr, off + 8);
            }
            Ty::Void | Ty::NullLit | Ty::Never => {}
            t => self.flat_word(t, flat, addr, off),
        }
    }

    fn flat_word(&mut self, t: &Ty, flat: &mut impl Iterator<Item = u32>, addr: u32, off: u32) {
        let l = flat.next().expect("one flat value per word");
        self.get(addr);
        self.get(l);
        if let Ty::Lits(i) = t {
            self.enum_store(*i, off);
            return;
        }
        if *t == Ty::Bool {
            self.e(I::I32Const(0));
            self.e(I::I32Ne);
        }
        self.e(match t {
            Ty::Num(n) | Ty::Nums(n, _) => n.store(off),
            Ty::Bool => I::I32Store8(ma(off, 0)),
            _ => I::I32Store(ma(off, 2)),
        });
    }

    fn tuple_offsets(&self, params: &[Ty]) -> (u32, Vec<u32>) {
        let (mut s, mut a, mut offs) = (0, 1, vec![]);
        for t in params {
            let (ts, ta) = self.size_align(t);
            s = align_to(s, ta);
            offs.push(s);
            s += ts;
            a = a.max(ta);
        }
        (align_to(s, a), offs)
    }

    pub(crate) fn lower_args(&mut self, params: &[Ty]) {
        let total: usize = params.iter().map(|t| self.cflat(t).len()).sum();
        let given = self.any_changes && params.iter().any(|t| matches!(t, Ty::Fn(_)));
        if total <= MAX_FLAT_PARAMS
            && !given
            && params
                .iter()
                .all(|t| matches!(t, Ty::Num(_) | Ty::Bool | Ty::Res(_) | Ty::Fn(_)))
        {
            return;
        }
        let mut spilled = vec![];
        for t in params.iter().rev() {
            spilled.push(self.spill_to(t));
        }
        spilled.reverse();
        if total > MAX_FLAT_PARAMS {
            let (size, offs) = self.tuple_offsets(params);
            let blk = self.alloc_raw(size);
            for ((t, v), o) in params.iter().zip(spilled).zip(offs) {
                self.lower_mem(t, v, blk, o);
            }
            self.get(blk);
            return;
        }
        for (t, v) in params.iter().zip(spilled) {
            self.lower_flat(t, v);
        }
    }

    fn lower_flat(&mut self, t: &Ty, v: u32) {
        if is_text(t) {
            self.get(v);
            self.e(I::I32Const(STR_HEAD));
            self.e(I::I32Add);
            self.get(v);
            self.e(I::I32Load(ma(0, 2)));
        } else if is_compound(t) {
            let blk = self.scratch(t);
            self.lower_mem(t, v, blk, 0);
            self.flat_from_mem(t, blk, 0);
        } else {
            if let Ty::Fn(_) = t {
                self.pass_out(v);
            }
            for j in 0..t.vals().len() as u32 {
                self.get(v + j);
            }
            if let Ty::Lits(i) = t {
                self.lit_out(*i);
            }
        }
    }

    pub(crate) fn call_import(&mut self, idx: u32, params: &[Ty], ret: &Ty) {
        self.lower_args(params);
        let rf = self.cflat(ret);
        if is_text(ret) {
            self.e(I::I32Const(RET_AREA));
            self.call_host(idx);
            self.uses_inbox = true;
            self.e(I::I32Const(RET_AREA));
            self.e(I::I32Load(ma(0, 2)));
            self.e(I::I32Const(RET_AREA));
            self.e(I::I32Load(ma(4, 2)));
            self.e(I::Call(self.fb + F_LIFT_STR));
            self.check_text(ret);
        } else if rf.len() > 1 {
            let blk = self.scratch(ret);
            self.get(blk);
            self.call_host(idx);
            self.lift_mem(ret, blk, 0);
        } else if is_compound(ret) {
            self.call_host(idx);
            self.lift_flat(ret, &rf);
        } else {
            self.call_host(idx);
            self.check_scalar(ret);
        }
    }

    pub(crate) fn call_host(&mut self, idx: u32) {
        self.e(I::Call(idx));
        self.passed_on(true);
    }

    fn check_text(&mut self, t: &Ty) {
        let Ty::Forms(all) = t else {
            return;
        };
        let text = self.tmp(ValType::I32);
        self.e(I::LocalTee(text));
        self.has_form(all);
        self.e(I::I32Eqz);
        self.trap_if();
        self.get(text);
    }

    fn check_scalar(&mut self, t: &Ty) {
        match t {
            Ty::Fn(_) => self.check_fn_value(),
            Ty::Lits(i) => self.lit_in(*i),
            Ty::Places => self.check_places(),
            Ty::Nums(n, vals) => self.check_choice(*n, vals),
            Ty::Never => self.trap(TrapKind::Assert),
            Ty::Bool => {
                self.e(I::I32Const(0));
                self.e(I::I32Ne);
            }
            Ty::Num(Num::I8) => self.e(I::I32Extend8S),
            Ty::Num(Num::I16) => self.e(I::I32Extend16S),
            Ty::Num(Num::U8) => {
                self.e(I::I32Const(0xff));
                self.e(I::I32And);
            }
            Ty::Num(Num::U16) => {
                self.e(I::I32Const(0xffff));
                self.e(I::I32And);
            }
            _ => {}
        }
    }

    fn lift_flat(&mut self, t: &Ty, flat: &[ValType]) {
        let ls: Vec<u32> = flat.iter().map(|v| self.tmp(*v)).collect();
        for l in ls.iter().rev() {
            self.e(I::LocalSet(*l));
        }
        let blk = self.scratch(t);
        self.flat_to_mem(t, &mut ls.into_iter(), blk, 0);
        self.lift_mem(t, blk, 0);
    }

    fn lift_param(&mut self, t: &Ty, at: u32) {
        let flat = self.cflat(t);
        if is_text(t) {
            self.uses_inbox = true;
            self.get(at);
            self.get(at + 1);
            self.e(I::Call(self.fb + F_LIFT_STR));
            self.check_text(t);
        } else if is_compound(t) {
            let blk = self.scratch(t);
            let n = flat.len() as u32;
            self.flat_to_mem(t, &mut (at..at + n), blk, 0);
            self.lift_mem(t, blk, 0);
        } else {
            for j in 0..flat.len() as u32 {
                self.get(at + j);
            }
            self.check_scalar(t);
        }
    }

    pub(crate) fn entry(
        &mut self,
        prefix: &[ValType],
        params: &[Ty],
        ret: &Ty,
        extra: &[ValType],
        around: (Emit<'_, 'c>, Emit<'_, 'c>),
    ) -> (Sig, WFunction) {
        self.begin_fn(ret);
        let mut pv = prefix.to_vec();
        let flat: Vec<ValType> = params.iter().flat_map(|t| self.cflat(t)).collect();
        let spill = flat.len() > MAX_FLAT_PARAMS;
        let first = pv.len() as u32;
        if spill {
            pv.push(ValType::I32);
        } else {
            pv.extend(flat);
        }
        let rest = pv.len() as u32;
        pv.extend(extra);
        self.n_params = pv.len() as u32;
        (around.0)(self);
        if spill {
            let (_, offs) = self.tuple_offsets(params);
            for (t, o) in params.iter().zip(offs) {
                self.lift_mem(t, first, o);
            }
        } else {
            let mut at = first;
            for t in params {
                self.lift_param(t, at);
                at += self.cflat(t).len() as u32;
            }
        }
        for j in 0..extra.len() as u32 {
            self.get(rest + j);
        }
        (around.1)(self);
        let rv = self.lower_result(ret);
        ((pv, rv), self.end_fn())
    }

    pub(crate) fn lowered(&self, ret: &Ty) -> Vec<ValType> {
        let flat = self.cflat(ret);
        if is_text(ret) || flat.len() > 1 {
            return vec![ValType::I32];
        }
        if is_compound(ret) { flat } else { ret.vals() }
    }

    fn lower_result(&mut self, ret: &Ty) -> Vec<ValType> {
        let rf = self.cflat(ret);
        if is_text(ret) {
            self.e(I::Call(self.fb + crate::layout::F_SRET));
            return vec![ValType::I32];
        }
        if !is_compound(ret) {
            if let Ty::Lits(i) = ret {
                self.lit_out(*i);
            }
            if let Ty::Fn(_) = ret {
                let f = self.spill_to(ret);
                self.pass_out(f);
                self.get(f);
            }
            return ret.vals();
        }
        let v = self.spill_to(ret);
        let blk = self.scratch(ret);
        self.lower_mem(ret, v, blk, 0);
        if rf.len() > 1 {
            self.get(blk);
            return vec![ValType::I32];
        }
        self.flat_from_mem(ret, blk, 0);
        rf
    }
}

fn join_from(cx: &mut Out<'_>, have: ValType, want: ValType) {
    match (have, want) {
        (ValType::I32, ValType::I64) => cx.e(I::I64ExtendI32U),
        (ValType::F32, ValType::I32) => cx.e(I::I32ReinterpretF32),
        (ValType::F32, ValType::I64) => {
            cx.e(I::I32ReinterpretF32);
            cx.e(I::I64ExtendI32U);
        }
        (ValType::F64, ValType::I64) => cx.e(I::I64ReinterpretF64),
        _ => {}
    }
}

fn split_from(cx: &mut Out<'_>, joined: ValType, want: ValType) {
    match (joined, want) {
        (ValType::I64, ValType::I32) => cx.e(I::I32WrapI64),
        (ValType::I32, ValType::F32) => cx.e(I::F32ReinterpretI32),
        (ValType::I64, ValType::F32) => {
            cx.e(I::I32WrapI64);
            cx.e(I::F32ReinterpretI32);
        }
        (ValType::I64, ValType::F64) => cx.e(I::F64ReinterpretI64),
        _ => {}
    }
}
