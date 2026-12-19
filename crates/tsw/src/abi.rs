use oxc_span::Span;
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::decops::{DEC_FLAGS, DEC_SIZE, MAX_SCALE};
use crate::layout::{F_ALLOC, F_LIFT_STR, MAX_BYTES, RET_AREA, STR_HEAD, TID_RAW, ma};
use crate::sites::TrapKind;
use crate::types::{Narrow, Num, Ro, Ty, slot_off, slots_size};
use crate::wit::{Interface, Item, Wit};
use crate::{R, err, err_rule};

pub(crate) const MAX_FLAT_PARAMS: usize = 16;

pub(crate) type Sig = (Vec<ValType>, Vec<ValType>);

pub(crate) type Emit<'a, 'c> = &'a dyn Fn(&mut Cx<'c>);

fn align_to(n: u32, a: u32) -> u32 {
    n.div_ceil(a) * a
}

pub(crate) fn is_compound(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Struct(..) | Ty::Array(..) | Ty::Null(_) | Ty::Union(..) | Ty::Variant(..) | Ty::Dec
    )
}

fn tag_width(n: usize) -> u32 {
    match n {
        0..=256 => 1,
        257..=65536 => 2,
        _ => 4,
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn wit(&self, t: &Ty) -> Option<Wit> {
        Some(match t {
            Ty::Void | Ty::NullLit => return None,
            Ty::I64 => Wit::S64,
            Ty::F64 => Wit::F64,
            Ty::Bool => Wit::Bool,
            Ty::Str => Wit::String,
            Ty::Array(el, _) => Wit::List(Box::new(self.wit(el)?)),
            Ty::Null(x) => Wit::Option(Box::new(self.wit(x)?)),
            Ty::Struct(i, _) => Wit::Record(
                self.structs[*i]
                    .fields
                    .iter()
                    .map(|(n, f)| Some((n.clone(), self.wit(f)?)))
                    .collect::<Option<_>>()?,
            ),
            Ty::Res(i) => Wit::Handle(self.resources[*i].name.clone()),
            Ty::Lits(i) => Wit::Enum(self.lits_name(*i), self.lits[*i].members.clone()),
            Ty::Arms(k) => Wit::Variant(
                self.arms[*k]
                    .iter()
                    .map(|a| self.wit(a))
                    .collect::<Option<_>>()?,
            ),
            Ty::Union(u, _) | Ty::Variant(u, _, _) => Wit::Tagged(
                self.unions[*u].name.clone(),
                self.unions[*u]
                    .variants
                    .iter()
                    .map(|v| {
                        Some((
                            v.kind.clone(),
                            v.fields
                                .iter()
                                .map(|(n, f)| Some((n.clone(), self.wit(f)?)))
                                .collect::<Option<_>>()?,
                        ))
                    })
                    .collect::<Option<_>>()?,
            ),
            Ty::Dec => Wit::Decimal,
            Ty::Places => Wit::Places,
            Ty::Fn(_) => Wit::Func,
        })
    }

    fn item(&self, name: &str, params: &[Ty], ret: &Ty) -> Item {
        Item {
            name: name.to_owned(),
            params: params.iter().filter_map(|t| self.wit(t)).collect(),
            result: self.wit(ret),
        }
    }

    fn narrow_item(&self, it: &mut Item, params: &[Ty], w: &Narrow) {
        let mut j = 0;
        for (t, n) in params.iter().zip(&w.params) {
            if self.wit(t).is_none() {
                continue;
            }
            if let Some(n) = n {
                it.params[j] = n.wit();
            }
            j += 1;
        }
        if let Some(n) = w.ret {
            it.result = Some(n.wit());
        }
    }

    pub(crate) fn interface(&self) -> Interface {
        let mut imports: Vec<Item> = self
            .wit_imports
            .iter()
            .map(|(n, p, r)| {
                let mut it = self.item(n, p, r);
                if let Some(w) = self.narrow.get(n) {
                    self.narrow_item(&mut it, p, w);
                }
                it
            })
            .collect();
        imports.sort_by(|a, b| a.name.cmp(&b.name));
        imports.dedup_by(|a, b| a.name == b.name);
        let mut exports: Vec<Item> = self
            .boundary
            .iter()
            .map(|(n, (p, r))| self.item(n, p, r))
            .collect();
        for (n, k) in &self.fn_exports {
            let ft = &self.fn_types[*k];
            if ft.asy {
                exports.push(self.item(n, &ft.params, &Ty::Void));
                exports.push(self.item(&format!("{n}$result"), &[], &ft.ret));
            } else {
                exports.push(self.item(n, &ft.params, &ft.ret));
            }
        }
        exports.sort_by(|a, b| a.name.cmp(&b.name));
        let mut fn_params = self.fn_params.clone();
        fn_params.sort_by(|a, b| (&a.import, a.index).cmp(&(&b.import, b.index)));
        fn_params.dedup();
        Interface {
            imports,
            exports,
            fn_params,
        }
    }

    pub(crate) fn cflat(&self, t: &Ty) -> Vec<ValType> {
        match t {
            Ty::Void | Ty::NullLit => vec![],
            Ty::I64 => vec![ValType::I64],
            Ty::F64 => vec![ValType::F64],
            Ty::Str | Ty::Array(..) => vec![ValType::I32; 2],
            Ty::Dec => vec![ValType::I64; 2],
            Ty::Struct(i, _) => self.structs[*i]
                .fields
                .iter()
                .flat_map(|(_, f)| self.cflat(f))
                .collect(),
            Ty::Null(x) => {
                let mut v = vec![ValType::I32];
                v.extend(self.cflat(x));
                v
            }
            Ty::Arms(k) => {
                let mut v = vec![ValType::I32];
                v.extend(self.arm_join(*k));
                v
            }
            Ty::Union(u, _) | Ty::Variant(u, _, _) => {
                let mut v = vec![ValType::I32];
                v.extend(self.tagged_join(*u));
                v
            }
            _ => vec![ValType::I32],
        }
    }

    fn case_flat(&self, fields: &[(String, Ty)]) -> Vec<ValType> {
        fields.iter().flat_map(|(_, f)| self.cflat(f)).collect()
    }

    fn tagged_join(&self, u: usize) -> Vec<ValType> {
        let mut out: Vec<ValType> = vec![];
        for v in &self.unions[u].variants {
            for (j, t) in self.case_flat(&v.fields).into_iter().enumerate() {
                match out.get(j) {
                    None => out.push(t),
                    Some(w) => out[j] = join_flat(*w, t),
                }
            }
        }
        out
    }

    fn case_layout(&self, fields: &[(String, Ty)]) -> (u32, u32, Vec<u32>) {
        let (mut s, mut a, mut offs) = (0, 1, vec![]);
        for (_, f) in fields {
            let (fs, fa) = self.size_align(f);
            s = align_to(s, fa);
            offs.push(s);
            s += fs;
            a = a.max(fa);
        }
        (align_to(s, a), a, offs)
    }

    fn tagged_layout(&self, u: usize) -> (u32, u32, u32, u32) {
        let vs = &self.unions[u].variants;
        let tag = tag_width(vs.len());
        let (mut ps, mut pa) = (0, 1);
        for v in vs {
            let (s, a, _) = self.case_layout(&v.fields);
            ps = ps.max(s);
            pa = pa.max(a);
        }
        let align = pa.max(tag);
        let off = align_to(tag, pa);
        (tag, off, align_to(off + ps, align), align)
    }

    fn arm_join(&self, k: usize) -> Vec<ValType> {
        let mut out: Vec<ValType> = vec![];
        for t in &self.arms[k] {
            for (j, v) in self.cflat(t).into_iter().enumerate() {
                match out.get(j) {
                    None => out.push(v),
                    Some(w) => out[j] = join_flat(*w, v),
                }
            }
        }
        out
    }

    fn arm_layout(&self, k: usize) -> (u32, u32, u32, u32) {
        let n = self.arms[k].len();
        let tag = if n <= 256 {
            1
        } else if n <= 65536 {
            2
        } else {
            4
        };
        let (mut ps, mut pa) = (0, 1);
        for t in &self.arms[k] {
            let (s, a) = self.size_align(t);
            ps = ps.max(s);
            pa = pa.max(a);
        }
        let align = pa.max(tag);
        let off = align_to(tag, pa);
        (tag, off, align_to(off + ps, align), align)
    }

    pub(crate) fn size_align(&self, t: &Ty) -> (u32, u32) {
        match t {
            Ty::Void | Ty::NullLit => (0, 1),
            Ty::I64 | Ty::F64 => (8, 8),
            Ty::Dec => (16, 8),
            Ty::Bool => (1, 1),
            Ty::Lits(i) => {
                let w = self.enum_width(*i);
                (w, w)
            }
            Ty::Str | Ty::Array(..) => (8, 4),
            Ty::Struct(i, _) => {
                let (s, a, _) = self.case_layout(&self.structs[*i].fields);
                (s, a)
            }
            Ty::Union(u, _) | Ty::Variant(u, _, _) => {
                let (_, _, s, a) = self.tagged_layout(*u);
                (s, a)
            }
            Ty::Null(x) => {
                let (s, a) = self.size_align(x);
                (align_to(align_to(1, a) + s, a), a)
            }
            Ty::Arms(k) => {
                let (_, _, s, a) = self.arm_layout(*k);
                (s, a)
            }
            _ => (4, 4),
        }
    }

    fn field_offsets(&self, i: usize) -> Vec<u32> {
        self.case_layout(&self.structs[i].fields).2
    }

    fn payload_off(&self, x: &Ty) -> u32 {
        align_to(1, self.size_align(x).1)
    }

    pub(crate) fn host_sig(&self, params: &[Ty], ret: &Ty) -> Sig {
        let mut pv: Vec<ValType> = params.iter().flat_map(|t| self.cflat(t)).collect();
        if pv.len() > MAX_FLAT_PARAMS {
            pv = vec![ValType::I32];
        }
        let rf = self.cflat(ret);
        if rf.len() > 1 {
            pv.push(ValType::I32);
            return (pv, vec![]);
        }
        (pv, rf)
    }

    pub(crate) fn crossing_ok(&self, t: &Ty, span: Span) -> R<()> {
        if let Ty::Arms(k) = t {
            for a in &self.arms[*k] {
                self.crossing_in(a, span, &mut vec![])?;
            }
            return Ok(());
        }
        self.crossing_in(t, span, &mut vec![])
    }

    fn crossing_in(&self, t: &Ty, span: Span, seen: &mut Vec<Ty>) -> R<()> {
        match t {
            Ty::I64
            | Ty::F64
            | Ty::Bool
            | Ty::Str
            | Ty::Res(_)
            | Ty::Void
            | Ty::Dec
            | Ty::Places => Ok(()),
            Ty::Array(el, _) => self.crossing_in(el, span, seen),
            Ty::Null(x) => self.crossing_in(x, span, seen),
            Ty::Lits(i) => self.lits_crossing(*i, span),
            Ty::Struct(i, _) => self.crossing_struct(*i, span, seen),
            Ty::Arms(_) => err_rule(
                span,
                "no-unions-across",
                format!(
                    "{} goes to the host only as a whole parameter of a host function, not inside a list, record or `| null`",
                    self.ty_name(t)
                ),
            ),
            Ty::Union(u, _) | Ty::Variant(u, _, _) => self.crossing_union(*u, span, seen),
            Ty::Fn(_) => err(
                span,
                "a function crosses to the host only as a parameter of a host function",
            ),
            Ty::NullLit => err(span, "`null` alone cannot cross to the host"),
        }
    }

    fn crossing_union(&self, u: usize, span: Span, seen: &mut Vec<Ty>) -> R<()> {
        let key = Ty::Union(u, Ro::Mut);
        if seen.contains(&key) {
            return err_rule(
                span,
                "no-trees-across",
                format!(
                    "{} holds itself, and a value that crosses to the host cannot: send a flat list with parent ids",
                    self.unions[u].name
                ),
            );
        }
        seen.push(key);
        for v in &self.unions[u].variants {
            for (_, f) in &v.fields {
                self.crossing_in(f, span, seen)?;
            }
        }
        seen.pop();
        Ok(())
    }

    fn crossing_struct(&self, i: usize, span: Span, seen: &mut Vec<Ty>) -> R<()> {
        let st = &self.structs[i];
        if st.cls.is_some() {
            return err_rule(
                span,
                "no-classes-across",
                format!(
                    "class {} cannot cross to the host: the host gets a copy, and a copy has no methods; pass a plain object type",
                    st.name
                ),
            );
        }
        let key = Ty::Struct(i, Ro::Mut);
        if seen.contains(&key) {
            return err_rule(
                span,
                "no-trees-across",
                format!(
                    "{} holds itself, and a value that crosses to the host cannot: send a flat list with parent ids",
                    st.name
                ),
            );
        }
        seen.push(key);
        for (_, f) in &st.fields {
            self.crossing_in(f, span, seen)?;
        }
        seen.pop();
        Ok(())
    }

    fn enum_width(&self, i: usize) -> u32 {
        tag_width(self.lits[i].members.len())
    }

    fn enum_store(&mut self, i: usize, off: u32) {
        self.store_width(self.enum_width(i), off);
    }

    fn enum_load(&mut self, i: usize, off: u32) {
        self.load_width(self.enum_width(i), off);
    }

    fn store_width(&mut self, w: u32, off: u32) {
        match w {
            1 => self.e(I::I32Store8(ma(off, 0))),
            2 => self.e(I::I32Store16(ma(off, 1))),
            _ => self.e(I::I32Store(ma(off, 2))),
        }
    }

    fn load_width(&mut self, w: u32, off: u32) {
        match w {
            1 => self.e(I::I32Load8U(ma(off, 0))),
            2 => self.e(I::I32Load16U(ma(off, 1))),
            _ => self.e(I::I32Load(ma(off, 2))),
        }
    }

    fn check_tag(&mut self, l: u32, n: usize) {
        self.get(l);
        self.e(I::I32Const(n as i32));
        self.e(I::I32GeU);
        self.trap_if();
    }

    fn lower_tagged(&mut self, u: usize, v: u32, addr: u32, off: u32) {
        let (tn, po, _, _) = self.tagged_layout(u);
        let tag = self.tmp(ValType::I32);
        self.get(v);
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::LocalSet(tag));
        self.get(addr);
        self.get(tag);
        self.store_width(tn, off);
        for (vi, var) in self.unions[u].variants.clone().iter().enumerate() {
            if var.fields.is_empty() {
                continue;
            }
            let (_, _, offs) = self.case_layout(&var.fields);
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            for (k, ((_, ft), fo)) in var.fields.iter().zip(offs).enumerate() {
                let x = self.new_local(ft);
                self.get(v);
                self.load(ft, 8 + slot_off(&var.fields, k));
                self.set_vals(x, ft);
                self.lower_mem(ft, x, addr, off + po + fo);
            }
            self.e(I::End);
        }
    }

    fn lift_tagged(&mut self, t: &Ty, u: usize, addr: u32, off: u32) {
        let (tn, po, _, _) = self.tagged_layout(u);
        let vars = self.unions[u].variants.clone();
        let tag = self.tmp(ValType::I32);
        self.get(addr);
        self.load_width(tn, off);
        self.e(I::LocalSet(tag));
        self.check_tag(tag, vars.len());
        let tid = self.tid_of(&t.plain());
        let obj = self.tmp(ValType::I32);
        for (vi, var) in vars.iter().enumerate() {
            let (_, _, offs) = self.case_layout(&var.fields);
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            self.e(I::I32Const((8 + slots_size(&var.fields)) as i32));
            self.e(I::I32Const(tid));
            self.e(I::Call(self.fb + F_ALLOC));
            self.e(I::LocalTee(obj));
            self.get(tag);
            self.e(I::I32Store(ma(0, 2)));
            for (k, ((_, ft), fo)) in var.fields.iter().zip(offs).enumerate() {
                self.get(obj);
                self.lift_mem(ft, addr, off + po + fo);
                self.store(ft, 8 + slot_off(&var.fields, k));
            }
            self.e(I::End);
        }
        self.get(obj);
    }

    fn tagged_from_mem(&mut self, u: usize, addr: u32, off: u32) {
        let (tn, po, _, _) = self.tagged_layout(u);
        let join = self.tagged_join(u);
        let tag = self.tmp(ValType::I32);
        self.get(addr);
        self.load_width(tn, off);
        self.e(I::LocalSet(tag));
        let outs: Vec<u32> = join.iter().map(|vt| self.tmp(*vt)).collect();
        for (o, vt) in outs.iter().zip(&join) {
            self.zero(*vt);
            self.e(I::LocalSet(*o));
        }
        for (vi, var) in self.unions[u].variants.clone().iter().enumerate() {
            if var.fields.is_empty() {
                continue;
            }
            let (_, _, offs) = self.case_layout(&var.fields);
            let case = self.case_flat(&var.fields);
            self.get(tag);
            self.e(I::I32Const(vi as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            for ((_, ft), fo) in var.fields.iter().zip(offs) {
                self.flat_from_mem(ft, addr, off + po + fo);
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

    fn tagged_to_mem(
        &mut self,
        u: usize,
        flat: &mut impl Iterator<Item = u32>,
        addr: u32,
        off: u32,
    ) {
        let (tn, po, _, _) = self.tagged_layout(u);
        let join = self.tagged_join(u);
        let vars = self.unions[u].variants.clone();
        let tag = flat.next().expect("one flat value per word");
        let joined: Vec<u32> = join
            .iter()
            .map(|_| flat.next().expect("one flat value per word"))
            .collect();
        self.check_tag(tag, vars.len());
        self.get(addr);
        self.get(tag);
        self.store_width(tn, off);
        for (vi, var) in vars.iter().enumerate() {
            if var.fields.is_empty() {
                continue;
            }
            let (_, _, offs) = self.case_layout(&var.fields);
            let case = self.case_flat(&var.fields);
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
            for ((_, ft), fo) in var.fields.iter().zip(offs) {
                self.flat_to_mem(ft, &mut it, addr, off + po + fo);
            }
            self.e(I::End);
        }
    }

    fn check_enum(&mut self, i: usize) {
        let v = self.tmp(ValType::I32);
        self.e(I::LocalTee(v));
        self.e(I::I32Const(self.lits[i].members.len() as i32));
        self.e(I::I32GeU);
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

    fn get(&mut self, l: u32) {
        self.e(I::LocalGet(l));
    }

    fn scratch(&mut self, t: &Ty) -> u32 {
        let size = self.size_align(t).0;
        self.alloc_raw(size)
    }

    fn alloc_raw(&mut self, size: u32) -> u32 {
        self.e(I::I32Const(size as i32));
        self.e(I::I32Const(TID_RAW));
        self.e(I::Call(self.fb + F_ALLOC));
        let b = self.tmp(ValType::I32);
        self.e(I::LocalSet(b));
        b
    }

    fn trap_if(&mut self) {
        self.e(I::If(BlockType::Empty));
        self.e(I::Unreachable);
        self.e(I::End);
    }

    fn guard_count(&mut self, n: u32, size: u32) {
        if size > 1 {
            self.get(n);
            self.e(I::I32Const((MAX_BYTES as u32 / size) as i32));
            self.e(I::I32GtU);
            self.trap_if();
        }
    }

    fn spill_to(&mut self, t: &Ty) -> u32 {
        let vals = match t {
            Ty::Arms(_) => self.cflat(t),
            _ => t.vals(),
        };
        let l = self.n_params + self.locals.len() as u32;
        self.locals.extend(vals.iter().copied());
        for j in (0..vals.len() as u32).rev() {
            self.e(I::LocalSet(l + j));
        }
        l
    }

    fn lower_mem(&mut self, t: &Ty, v: u32, addr: u32, off: u32) {
        match t {
            Ty::Arms(k) => self.arm_to_mem(*k, v, addr, off),
            Ty::I64 => {
                self.get(addr);
                self.get(v);
                self.e(I::I64Store(ma(off, 3)));
            }
            Ty::F64 => {
                self.get(addr);
                self.get(v);
                self.e(I::F64Store(ma(off, 3)));
            }
            Ty::Bool => {
                self.get(addr);
                self.get(v);
                self.e(I::I32Store8(ma(off, 0)));
            }
            Ty::Lits(i) => {
                self.get(addr);
                self.get(v);
                self.enum_store(*i, off);
            }
            Ty::Str => {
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
            Ty::Array(el, _) => self.lower_list(el, v, addr, off),
            Ty::Struct(i, _) => self.lower_record(*i, v, addr, off),
            Ty::Union(u, _) | Ty::Variant(u, _, _) => self.lower_tagged(*u, v, addr, off),
            Ty::Null(x) => self.lower_option(x, v, addr, off),
            _ => {
                self.get(addr);
                self.get(v);
                self.e(I::I32Store(ma(off, 2)));
            }
        }
    }

    fn lower_record(&mut self, i: usize, v: u32, addr: u32, off: u32) {
        let fields = self.structs[i].fields.clone();
        let offs = self.field_offsets(i);
        for (k, ((_, ft), fo)) in fields.iter().zip(offs).enumerate() {
            let x = self.new_local(ft);
            self.get(v);
            self.load(ft, slot_off(&fields, k));
            self.set_vals(x, ft);
            self.lower_mem(ft, x, addr, off + fo);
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
        self.get(addr);
        self.get(blk);
        self.e(I::I32Store(ma(off, 2)));
        self.get(addr);
        self.get(n);
        self.e(I::I32Store(ma(off + 4, 2)));
    }

    fn list_loop_head(&mut self, arr: u32, n: u32) -> (u32, u32, u32) {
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

    fn list_loop_tail(&mut self, i: u32) {
        self.get(i);
        self.e(I::I32Const(1));
        self.e(I::I32Add);
        self.e(I::LocalSet(i));
        self.e(I::Br(0));
        self.e(I::End);
        self.e(I::End);
    }

    fn lift_mem(&mut self, t: &Ty, addr: u32, off: u32) {
        match t {
            Ty::I64 => {
                self.get(addr);
                self.e(I::I64Load(ma(off, 3)));
            }
            Ty::F64 => {
                self.get(addr);
                self.e(I::F64Load(ma(off, 3)));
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
                self.check_enum(*i);
            }
            Ty::Str => {
                self.uses_inbox = true;
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.get(addr);
                self.e(I::I32Load(ma(off + 4, 2)));
                self.e(I::Call(self.fb + F_LIFT_STR));
            }
            Ty::Dec => self.lift_decimal(addr, off),
            Ty::Places => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
                self.check_places();
            }
            Ty::Array(el, _) => {
                let a = self.lift_list(el, addr, off);
                self.get(a);
            }
            Ty::Struct(i, _) => self.lift_record(t, *i, addr, off),
            Ty::Union(u, _) | Ty::Variant(u, _, _) => self.lift_tagged(t, *u, addr, off),
            Ty::Null(x) => self.lift_option(t, x, addr, off),
            _ => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
            }
        }
    }

    fn lift_record(&mut self, t: &Ty, i: usize, addr: u32, off: u32) {
        let fields = self.structs[i].fields.clone();
        let offs = self.field_offsets(i);
        let tid = self.tid_of(&t.plain());
        self.e(I::I32Const(slots_size(&fields).max(8) as i32));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let obj = self.tmp(ValType::I32);
        self.e(I::LocalSet(obj));
        for (k, ((_, ft), fo)) in fields.iter().zip(offs).enumerate() {
            self.get(obj);
            self.lift_mem(ft, addr, off + fo);
            self.store(ft, slot_off(&fields, k));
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

    fn list_block_check(&mut self, p: u32, n: u32, size: u32, align: u32) {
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
            Ty::I64 => {
                self.get(addr);
                self.e(I::I64Load(ma(off, 3)));
            }
            Ty::F64 => {
                self.get(addr);
                self.e(I::F64Load(ma(off, 3)));
            }
            Ty::Bool => {
                self.get(addr);
                self.e(I::I32Load8U(ma(off, 0)));
            }
            Ty::Lits(i) => {
                self.get(addr);
                self.enum_load(*i, off);
            }
            Ty::Str | Ty::Array(..) => {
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
            Ty::Struct(i, _) => {
                let fields = self.structs[*i].fields.clone();
                for ((_, ft), fo) in fields.iter().zip(self.field_offsets(*i)) {
                    self.flat_from_mem(ft, addr, off + fo);
                }
            }
            Ty::Union(u, _) | Ty::Variant(u, _, _) => self.tagged_from_mem(*u, addr, off),
            Ty::Null(x) => {
                self.get(addr);
                self.e(I::I32Load8U(ma(off, 0)));
                let po = self.payload_off(x);
                self.flat_from_mem(x, addr, off + po);
            }
            Ty::Void | Ty::NullLit => {}
            _ => {
                self.get(addr);
                self.e(I::I32Load(ma(off, 2)));
            }
        }
    }

    fn flat_to_mem(&mut self, t: &Ty, flat: &mut impl Iterator<Item = u32>, addr: u32, off: u32) {
        match t {
            Ty::Struct(i, _) => {
                let fields = self.structs[*i].fields.clone();
                for ((_, ft), fo) in fields.iter().zip(self.field_offsets(*i)) {
                    self.flat_to_mem(ft, flat, addr, off + fo);
                }
            }
            Ty::Union(u, _) | Ty::Variant(u, _, _) => self.tagged_to_mem(*u, flat, addr, off),
            Ty::Null(x) => {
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
            Ty::Str | Ty::Array(..) => {
                self.flat_word(&Ty::Res(0), flat, addr, off);
                self.flat_word(&Ty::Res(0), flat, addr, off + 4);
            }
            Ty::Dec => {
                self.flat_word(&Ty::I64, flat, addr, off);
                self.flat_word(&Ty::I64, flat, addr, off + 8);
            }
            Ty::Void | Ty::NullLit => {}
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
            Ty::I64 => I::I64Store(ma(off, 3)),
            Ty::F64 => I::F64Store(ma(off, 3)),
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
        if total <= MAX_FLAT_PARAMS
            && params.iter().all(|t| {
                matches!(
                    t,
                    Ty::I64 | Ty::F64 | Ty::Bool | Ty::Res(_) | Ty::Fn(_) | Ty::Lits(_)
                )
            })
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
        if let Ty::Arms(_) = t {
            for j in 0..self.cflat(t).len() as u32 {
                self.get(v + j);
            }
        } else if *t == Ty::Str {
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
            for j in 0..t.vals().len() as u32 {
                self.get(v + j);
            }
        }
    }

    pub(crate) fn call_import(&mut self, idx: u32, params: &[Ty], ret: &Ty) {
        if idx >= self.fb {
            self.e(I::Call(idx));
            return;
        }
        let narrow = self.lower_import_args(idx, params);
        if let Some(n) = narrow.and_then(|w| w.ret) {
            self.e(I::Call(idx));
            self.e(match n {
                Num::F32 => I::F64PromoteF32,
                Num::I32 => I::I64ExtendI32S,
                Num::U32 => I::I64ExtendI32U,
            });
            return;
        }
        let rf = self.cflat(ret);
        if *ret == Ty::Str {
            self.e(I::I32Const(RET_AREA));
            self.e(I::Call(idx));
            self.uses_inbox = true;
            self.e(I::I32Const(RET_AREA));
            self.e(I::I32Load(ma(0, 2)));
            self.e(I::I32Const(RET_AREA));
            self.e(I::I32Load(ma(4, 2)));
            self.e(I::Call(self.fb + F_LIFT_STR));
        } else if rf.len() > 1 {
            let blk = self.scratch(ret);
            self.get(blk);
            self.e(I::Call(idx));
            self.lift_mem(ret, blk, 0);
        } else if is_compound(ret) {
            self.e(I::Call(idx));
            self.lift_flat(ret, &rf);
        } else {
            self.e(I::Call(idx));
            self.check_scalar(ret);
        }
    }

    fn check_scalar(&mut self, t: &Ty) {
        match t {
            Ty::Lits(i) => self.check_enum(*i),
            Ty::Places => self.check_places(),
            Ty::Bool => {
                self.e(I::I32Const(0));
                self.e(I::I32Ne);
            }
            _ => {}
        }
    }

    pub(crate) fn lower_import_args(&mut self, idx: u32, params: &[Ty]) -> Option<Narrow> {
        let narrow = self
            .imports
            .get(idx as usize)
            .and_then(|i| self.narrow.get(&i.name))
            .cloned();
        match &narrow {
            Some(w) if w.params.iter().any(Option::is_some) => self.lower_narrow(params, w),
            _ => self.lower_args(params),
        }
        narrow
    }

    fn lower_narrow(&mut self, params: &[Ty], w: &Narrow) {
        let mut spilled = vec![];
        for t in params.iter().rev() {
            spilled.push(self.spill_to(t));
        }
        spilled.reverse();
        for ((t, v), n) in params.iter().zip(spilled).zip(&w.params) {
            let Some(n) = n else {
                self.lower_flat(t, v);
                continue;
            };
            self.get(v);
            if *n == Num::F32 {
                self.e(I::F32DemoteF64);
                continue;
            }
            if *n == Num::I32 {
                self.e(I::I64Const(1 << 31));
                self.e(I::I64Add);
            }
            self.e(I::I64Const(0xffff_ffff));
            self.e(I::I64GtU);
            self.e(I::If(BlockType::Empty));
            self.trap(TrapKind::Narrow);
            self.e(I::End);
            self.get(v);
            self.e(I::I32WrapI64);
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
        if *t == Ty::Str {
            self.uses_inbox = true;
            self.get(at);
            self.get(at + 1);
            self.e(I::Call(self.fb + F_LIFT_STR));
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
        around: (Emit<'_, 's>, Emit<'_, 's>),
    ) -> (Sig, WFunction) {
        self.begin_fn(ret, None);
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

    fn lower_result(&mut self, ret: &Ty) -> Vec<ValType> {
        let rf = self.cflat(ret);
        if *ret == Ty::Str {
            self.e(I::Call(self.fb + crate::layout::F_SRET));
            return vec![ValType::I32];
        }
        if !is_compound(ret) {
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

impl<'s> Cx<'s> {
    pub(crate) fn arm_arg(&mut self, e: &'s oxc_ast::ast::Expression<'s>, k: usize) -> R<()> {
        use oxc_span::GetSpan;
        let arms = self.arms[k].clone();
        let snap = self.snapshot();
        let first = self.buffered(|cx| cx.expr(e, None));
        if let Ok((got, code)) = &first {
            let fits: Vec<usize> = (0..arms.len())
                .filter(|&i| self.assignable(got, &arms[i]))
                .collect();
            if let [i] = fits[..] {
                self.code.extend(code.iter().cloned());
                self.fit(got, &arms[i], e.span())?;
                self.build_arm(k, i, &arms[i]);
                return Ok(());
            }
            if fits.len() > 1 {
                return err(
                    e.span(),
                    format!(
                        "{} fits more than one type of {}: give it one of them",
                        self.ty_name(got),
                        self.ty_name(&Ty::Arms(k))
                    ),
                );
            }
        }
        let first = first.map(|(got, _)| self.ty_name(&got));
        let mut hits = vec![];
        for (i, arm) in arms.iter().enumerate() {
            self.restore(snap.clone());
            if let Ok((got, _)) = self.buffered(|cx| cx.expr(e, Some(arm)))
                && self.assignable(&got, arm)
            {
                hits.push(i);
            }
        }
        self.restore(snap);
        match hits[..] {
            [i] => {
                let (got, code) = self.buffered(|cx| cx.expr(e, Some(&arms[i])))?;
                self.code.extend(code);
                self.fit(&got, &arms[i], e.span())?;
                self.build_arm(k, i, &arms[i]);
                Ok(())
            }
            [] => match first {
                Ok(got) => err(
                    e.span(),
                    format!("expected {}, got {got}", self.ty_name(&Ty::Arms(k))),
                ),
                Err(x) => Err(x),
            },
            _ => err(
                e.span(),
                format!(
                    "this value fits more than one type of {}: give it one of them",
                    self.ty_name(&Ty::Arms(k))
                ),
            ),
        }
    }

    fn build_arm(&mut self, k: usize, i: usize, arm: &Ty) {
        let v = self.spill_to(arm);
        let flat = self.cflat(&Ty::Arms(k));
        let case = self.cflat(arm);
        self.lower_flat(arm, v);
        let ls: Vec<u32> = case.iter().map(|vt| self.tmp(*vt)).collect();
        for l in ls.iter().rev() {
            self.e(I::LocalSet(*l));
        }
        self.e(I::I32Const(i as i32));
        for (j, want) in flat[1..].iter().enumerate() {
            match case.get(j) {
                Some(have) => {
                    self.get(ls[j]);
                    join_from(self, *have, *want);
                }
                None => self.e(match want {
                    ValType::I64 => I::I64Const(0),
                    ValType::F64 => I::F64Const(0.0.into()),
                    ValType::F32 => I::F32Const(0.0.into()),
                    _ => I::I32Const(0),
                }),
            }
        }
    }

    fn arm_to_mem(&mut self, k: usize, v: u32, addr: u32, off: u32) {
        let (tag, po, _, _) = self.arm_layout(k);
        self.get(addr);
        self.get(v);
        self.e(match tag {
            1 => I::I32Store8(ma(off, 0)),
            2 => I::I32Store16(ma(off, 1)),
            _ => I::I32Store(ma(off, 2)),
        });
        let flat = self.cflat(&Ty::Arms(k));
        for (i, arm) in self.arms[k].clone().iter().enumerate() {
            self.get(v);
            self.e(I::I32Const(i as i32));
            self.e(I::I32Eq);
            self.e(I::If(BlockType::Empty));
            let case = self.cflat(arm);
            let ls: Vec<u32> = case.iter().map(|vt| self.tmp(*vt)).collect();
            for (j, (have, l)) in case.iter().zip(&ls).enumerate() {
                self.get(v + 1 + j as u32);
                split_from(self, flat[1 + j], *have);
                self.e(I::LocalSet(*l));
            }
            self.flat_to_mem(arm, &mut ls.into_iter(), addr, off + po);
            self.e(I::End);
        }
    }
}

fn join_from(cx: &mut Cx<'_>, have: ValType, want: ValType) {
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

fn split_from(cx: &mut Cx<'_>, joined: ValType, want: ValType) {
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

fn join_flat(a: ValType, b: ValType) -> ValType {
    match (a, b) {
        _ if a == b => a,
        (ValType::I32, ValType::F32) | (ValType::F32, ValType::I32) => ValType::I32,
        _ => ValType::I64,
    }
}
