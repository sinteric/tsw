use std::rc::Rc;

use wasm_encoder::{Instruction, ValType};

use oxc_span::Span;

use crate::known::{Known, Value};
use crate::layout::ma;
use crate::mixes::every_kind;
use crate::textform::TextForms;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Ro {
    Mut,
    Parts,
    Deep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Seal {
    Open,
    Held,
    Read,
}

impl Seal {
    pub(crate) fn readonly(self) -> bool {
        self != Seal::Open
    }

    pub(crate) fn held(self) -> Seal {
        if self == Seal::Open { Seal::Held } else { self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Nil {
    Null,
    Missing,
    Either,
}

impl Nil {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Nil::Null => "null",
            Nil::Missing => "undefined",
            Nil::Either => "null | undefined",
        }
    }

    pub(crate) fn or(self, other: Nil) -> Nil {
        if self == other { self } else { Nil::Either }
    }

    pub(crate) fn fits(self, to: Nil) -> bool {
        self == to || to == Nil::Either
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Shape {
    #[default]
    Object,
    Tuple,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Own {
    pub(crate) kind: &'static str,
    pub(crate) args: Vec<Ty>,
    pub(crate) seal: Seal,
}

impl Own {
    pub(crate) fn family(&self) -> &'static str {
        self.kind.strip_prefix("Readonly").unwrap_or(self.kind)
    }

    pub(crate) fn keyed(&self) -> bool {
        matches!(self.kind, "Record" | "Partial" | "Keyed")
    }

    pub(crate) fn steps(&self) -> bool {
        matches!(self.kind, "Keys" | "Values" | "Entries" | "Twice")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    Num(Num),
    Nums(Num, Rc<[Value]>),
    Bool,
    Str,
    Dec,
    Void,
    NullLit,
    Never,
    Struct(usize, Ro),
    Union(usize, Ro),
    Cases(usize, Rc<[usize]>, Ro),
    Mix(Rc<[Ty]>),
    Array(Box<Ty>, Seal, Option<Rc<Elems>>),
    Null(Box<Ty>, Nil),
    Res(usize),
    Fn(usize),
    Method(usize),
    Lits(usize),
    Forms(TextForms),
    Is(bool),
    Places,
    Unknown,
    Made,
    Param(usize),
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Elems {
    pub(crate) known: Option<Known>,
    pub(crate) spots: Option<Rc<[Spot]>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Spot {
    pub(crate) ty: Ty,
    pub(crate) known: Option<Known>,
}

pub(crate) const MAX_TYPE_DEPTH: usize = 64;

impl Ty {
    pub(crate) const I64: Ty = Ty::Num(Num::I64);
    pub(crate) const F64: Ty = Ty::Num(Num::F64);

    pub(crate) fn num(&self) -> Option<Num> {
        match self {
            Ty::Num(n) | Ty::Nums(n, _) => Some(*n),
            _ => None,
        }
    }

    pub(crate) fn compared(&self) -> bool {
        matches!(
            self,
            Ty::Num(_) | Ty::Nums(..) | Ty::Bool | Ty::Str | Ty::Lits(_) | Ty::Forms(_)
        )
    }

    pub(crate) fn nums(base: Num, vals: &[Value]) -> Ty {
        let mut vals = vals.to_vec();
        vals.sort_by(|a, b| a.number().total_cmp(&b.number()));
        vals.dedup();
        Ty::Nums(base, vals.into())
    }

    pub(crate) fn formed(known: &Known) -> Ty {
        Ty::Forms(TextForms::listed(known.vals.iter().filter_map(Value::form)))
    }

    fn placed(&self) -> bool {
        matches!(self, Ty::Nums(..) | Ty::Forms(_))
    }

    pub(crate) fn opened(self) -> (Ty, Option<Known>) {
        let held = |vals: Rc<[Value]>| Some(Known::listed(vals));
        match self {
            Ty::Nums(n, vals) => (Ty::Num(n), held(vals)),
            Ty::Forms(all) => (
                Ty::Str,
                held(all.forms().iter().map(Value::of_form).collect()),
            ),
            Ty::Null(t, nil) if t.placed() => {
                let (t, known) = t.opened();
                (t.or(Some(nil)), known)
            }
            t => (t, None),
        }
    }

    pub(crate) fn held_to(self, known: Option<&Known>) -> Ty {
        let vals = known.filter(|k| !k.fresh && !k.is_empty());
        let nil = self.nil();
        match (self.there(), vals) {
            (Ty::Num(n), Some(k)) => Ty::nums(*n, &k.vals).or(nil),
            (Ty::Str, Some(k)) if k.has_form() => Ty::formed(k).or(nil),
            _ => self,
        }
    }

    pub(crate) fn int(&self) -> Option<Num> {
        self.num().filter(|n| !n.is_float())
    }

    pub(crate) fn too_deep(&self) -> bool {
        let mut t = self;
        for _ in 0..=MAX_TYPE_DEPTH {
            match t {
                Ty::Array(el, ..) | Ty::Null(el, _) => t = el,
                _ => return false,
            }
        }
        true
    }

    pub(crate) fn or_null(self) -> Ty {
        self.or(Some(Nil::Null))
    }

    pub(crate) fn or(self, nil: Option<Nil>) -> Ty {
        match (self, nil) {
            (t, None) => t,
            (Ty::Null(t, own), Some(n)) if *t != Ty::Unknown => Ty::Null(t, own.or(n)),
            (Ty::Null(t, own), _) => Ty::Null(t, own),
            (Ty::NullLit | Ty::Never, _) => Ty::NullLit,
            (Ty::Unknown, Some(Nil::Null)) => Ty::Unknown,
            (Ty::Unknown, _) => Ty::Null(Box::new(Ty::Unknown), Nil::Missing),
            (t, Some(Nil::Null)) if t == every_kind() => Ty::Unknown,
            (t, Some(n)) if t == every_kind() => Ty::Null(Box::new(Ty::Unknown), n),
            (t, Some(n)) => Ty::Null(Box::new(t), n),
        }
    }

    pub(crate) fn nil(&self) -> Option<Nil> {
        match self {
            Ty::Null(t, n) if **t == Ty::Unknown => Some(Nil::Null.or(*n)),
            Ty::Null(_, n) => Some(*n),
            Ty::NullLit | Ty::Unknown => Some(Nil::Null),
            _ => None,
        }
    }

    pub(crate) fn may_be_missing(&self) -> bool {
        self.nil().is_some_and(|n| n != Nil::Null)
    }

    pub(crate) fn there(&self) -> &Ty {
        match self {
            Ty::Null(t, _) => t,
            t => t,
        }
    }

    pub(crate) fn arr(el: Ty) -> Ty {
        Ty::Array(Box::new(el), Seal::Open, None)
    }

    pub(crate) fn list(el: Ty, known: Option<Known>) -> Ty {
        let elems = known.map(|k| Elems {
            known: Some(k.kept()),
            spots: None,
        });
        Ty::Array(Box::new(el), Seal::Open, elems.map(Rc::new))
    }

    pub(crate) fn fixed_list(el: &Ty, known: Option<Known>, spots: Vec<Spot>) -> Ty {
        let elems = Elems {
            known: known.map(|k| k.kept()),
            spots: Some(spots.into()),
        };
        Ty::Array(Box::new(el.clone()), Seal::Read, Some(Rc::new(elems)))
    }

    pub(crate) fn elem_known(&self) -> Option<&Known> {
        match self {
            Ty::Array(_, _, elems) => elems.as_ref()?.known.as_ref(),
            _ => None,
        }
    }

    pub(crate) fn spots(&self) -> Option<&Rc<[Spot]>> {
        match self {
            Ty::Array(_, _, elems) => elems.as_ref()?.spots.as_ref(),
            _ => None,
        }
    }

    pub(crate) fn is_ptr(&self) -> bool {
        matches!(
            self,
            Ty::Str
                | Ty::Forms(_)
                | Ty::Dec
                | Ty::Struct(..)
                | Ty::Union(..)
                | Ty::Cases(..)
                | Ty::Mix(..)
                | Ty::Array(..)
                | Ty::Fn(_)
                | Ty::Method(_)
                | Ty::Unknown
                | Ty::Made
                | Ty::Param(_)
        )
    }

    pub(crate) fn deep(&self) -> Ty {
        match self {
            Ty::Struct(i, _) => Ty::Struct(*i, Ro::Deep),
            Ty::Union(u, _) => Ty::Union(*u, Ro::Deep),
            Ty::Cases(u, vs, _) => Ty::Cases(*u, Rc::clone(vs), Ro::Deep),
            Ty::Mix(all) => Ty::Mix(all.iter().map(Ty::deep).collect()),
            Ty::Array(el, s, k) => Ty::Array(Box::new(el.deep()), s.held(), k.clone()),
            Ty::Null(t, n) => Ty::Null(Box::new(t.deep()), *n),
            t => t.clone(),
        }
    }

    pub(crate) fn to_read(&self) -> Ty {
        match self {
            Ty::Array(el, _, k) => Ty::Array(Box::new(el.deep()), Seal::Read, k.clone()),
            Ty::Null(t, n) => Ty::Null(Box::new(t.to_read()), *n),
            t => t.deep(),
        }
    }

    pub(crate) fn told(&self) -> Ty {
        match self {
            Ty::Struct(i, _) => Ty::Struct(*i, Ro::Mut),
            Ty::Union(u, _) => Ty::Union(*u, Ro::Mut),
            Ty::Cases(u, vs, _) => Ty::Cases(*u, Rc::clone(vs), Ro::Mut),
            t => t.clone(),
        }
    }

    pub(crate) fn plain(&self) -> Ty {
        match self {
            Ty::Struct(i, _) => Ty::Struct(*i, Ro::Mut),
            Ty::Union(u, _) => Ty::Union(*u, Ro::Mut),
            Ty::Cases(u, vs, _) => Ty::Cases(*u, Rc::clone(vs), Ro::Mut),
            Ty::Mix(all) => Ty::Mix(all.iter().map(Ty::plain).collect()),
            Ty::Array(el, ..) => Ty::arr(el.plain()),
            Ty::Null(t, n) => Ty::Null(Box::new(t.plain()), *n),
            t => t.clone(),
        }
    }

    pub(crate) fn whole(&self) -> Ty {
        match self {
            Ty::Cases(u, ..) => Ty::Union(*u, Ro::Mut),
            t => t.plain(),
        }
    }

    pub(crate) fn readonly(&self) -> bool {
        match self {
            Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Cases(_, _, r) => *r == Ro::Deep,
            Ty::Mix(all) => all.iter().any(Ty::readonly),
            Ty::Array(_, s, _) => s.readonly(),
            _ => false,
        }
    }

    pub(crate) fn parts_readonly(&self) -> bool {
        match self {
            Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Cases(_, _, r) => *r != Ro::Mut,
            _ => false,
        }
    }

    pub(crate) fn value(self) -> Ty {
        match self.every_case() {
            Ty::Is(_) => Ty::Bool,
            Ty::Null(t, n) if matches!(*t, Ty::Is(_)) => Ty::Bool.or(Some(n)),
            t => t,
        }
    }

    pub(crate) fn every_case(self) -> Ty {
        match self {
            Ty::Cases(u, _, r) => Ty::Union(u, r),
            t if t == every_kind() => Ty::Unknown,
            Ty::Mix(all) => Ty::Mix(all.iter().cloned().map(Ty::every_case).collect()),
            Ty::Null(t, n) => t.every_case().or(Some(n)),
            t => t,
        }
    }

    pub(crate) fn scalar_vt(&self) -> Option<ValType> {
        match self {
            Ty::Num(n) | Ty::Nums(n, _) => Some(n.val()),
            Ty::Bool | Ty::Is(_) | Ty::Res(_) | Ty::Lits(_) | Ty::Places => Some(ValType::I32),
            _ => None,
        }
    }
    pub(crate) fn vals(&self) -> Vec<ValType> {
        match self {
            Ty::Void | Ty::NullLit | Ty::Never | Ty::Open => vec![],
            Ty::Null(t, _) if t.is_ptr() => vec![ValType::I32],
            Ty::Null(t, _) => vec![t.scalar_vt().unwrap(), ValType::I32],
            t if t.is_ptr() => vec![ValType::I32],
            t => vec![t.scalar_vt().unwrap()],
        }
    }
    pub(crate) fn plain_lits(&self) -> Option<usize> {
        match self {
            Ty::Lits(i) => Some(*i),
            Ty::Null(t, _) => t.plain_lits(),
            _ => None,
        }
    }

    pub(crate) fn elem_shift(&self) -> u32 {
        match self {
            Ty::Null(t, _) if !t.is_ptr() => 4,
            Ty::Num(n) | Ty::Nums(n, _) => n.shift(),
            _ => 2,
        }
    }

    pub(crate) fn slots(&self) -> u32 {
        match self {
            Ty::Null(t, _) if !t.is_ptr() => 2,
            _ => 1,
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct StructDef {
    pub(crate) name: String,
    pub(crate) shape: Shape,
    pub(crate) own: Option<Rc<Own>>,
    pub(crate) table: bool,
    pub(crate) fields: Vec<(String, Ty)>,
    pub(crate) cls: Option<usize>,
    pub(crate) ro: Vec<bool>,
    pub(crate) opt: Vec<bool>,
    pub(crate) known: Vec<Option<Known>>,
    pub(crate) unread: &'static [&'static str],
    pub(crate) part_of: Option<usize>,
}

#[derive(Clone, Default)]
pub(crate) struct Fields {
    pub(crate) shape: Shape,
    pub(crate) all: Vec<(String, Ty)>,
    pub(crate) ro: Vec<bool>,
    pub(crate) opt: Vec<bool>,
    pub(crate) known: Vec<Option<Known>>,
}

impl Fields {
    pub(crate) fn push(&mut self, name: String, ty: Ty, ro: bool, opt: bool) {
        self.all.push((name, ty));
        self.ro.push(ro);
        self.opt.push(opt);
    }

    pub(crate) fn find(&self, name: &str) -> Option<usize> {
        self.all.iter().position(|(n, _)| n == name)
    }
}

impl StructDef {
    pub(crate) fn of(name: String, fields: Vec<(String, Ty)>) -> StructDef {
        StructDef {
            name,
            fields,
            ..StructDef::default()
        }
    }

    pub(crate) fn fill(&mut self, f: Fields) {
        self.shape = f.shape;
        self.fields = f.all;
        self.ro = f.ro;
        self.opt = f.opt;
        self.known = f.known;
    }

    pub(crate) fn fields_there(&self) -> Fields {
        Fields {
            shape: self.shape,
            all: self.fields.clone(),
            ro: self.ro.clone(),
            opt: self.opt.clone(),
            known: self.known.clone(),
        }
    }

    pub(crate) fn set_type(&mut self, i: usize, ty: Ty, known: Option<Known>) {
        self.fields[i].1 = ty;
        if known.is_some() {
            self.known.resize(self.fields.len(), None);
            self.known[i] = known;
        }
    }

    pub(crate) fn is(&self, f: &Fields) -> bool {
        self.shape == f.shape
            && self.fields == f.all
            && self.ro == f.ro
            && self.opt == f.opt
            && self.known == f.known
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FnSig {
    pub(crate) params: Vec<Ty>,
    pub(crate) rest: bool,
    pub(crate) ret: Ty,
    pub(crate) asy: bool,
}

#[derive(Clone)]
pub(crate) struct Method {
    pub(crate) name: String,
    pub(crate) func: usize,
    pub(crate) sig: Option<usize>,
    pub(crate) private: bool,
}

#[derive(Clone)]
pub(crate) struct GenericMethod {
    pub(crate) name: String,
    pub(crate) private: bool,
}

#[derive(Clone)]
pub(crate) struct ClassDef {
    pub(crate) base: Option<usize>,
    pub(crate) init: Option<usize>,
    pub(crate) st: usize,
    pub(crate) at: Span,
    pub(crate) closed: bool,
    pub(crate) methods: Vec<Method>,
    pub(crate) generics: Vec<GenericMethod>,
    pub(crate) ctor: usize,
    pub(crate) ctor_params: Vec<Ty>,
    pub(crate) readonly: Vec<bool>,
    pub(crate) private: Vec<bool>,
    pub(crate) owner: Vec<usize>,
    pub(crate) fits: Vec<(Ty, Span)>,
    pub(crate) half_read: bool,
}

#[derive(Clone)]
pub(crate) struct LitSet {
    pub(crate) name: Option<String>,
    pub(crate) members: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct UnionDef {
    pub(crate) name: String,
    pub(crate) tag: String,
    pub(crate) told: Vec<String>,
    pub(crate) in_place: bool,
    pub(crate) variants: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Found {
    Asked,
    Left,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Rigid {
    Named(String, u32),
    Part(usize, Ty, Found),
    Keys(Ty),
    At(Ty, Ty),
    Made(String, Vec<Ty>),
}

#[derive(Clone)]
pub(crate) struct ParamDef {
    pub(crate) rigid: Rigid,
    pub(crate) bound: Option<Ty>,
}

#[derive(Clone)]
pub(crate) struct ResDef {
    pub(crate) name: String,
    pub(crate) host_name: String,
    pub(crate) methods: Vec<(String, usize)>,
    pub(crate) drop: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Num {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
}

impl Num {
    pub(crate) const ALL: [Num; 10] = [
        Num::I8,
        Num::I16,
        Num::I32,
        Num::I64,
        Num::U8,
        Num::U16,
        Num::U32,
        Num::U64,
        Num::F32,
        Num::F64,
    ];

    pub(crate) fn of(name: &str) -> Option<Num> {
        Num::ALL.into_iter().find(|n| n.name() == name)
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Num::I8 => "i8",
            Num::I16 => "i16",
            Num::I32 => "i32",
            Num::I64 => "i64",
            Num::U8 => "u8",
            Num::U16 => "u16",
            Num::U32 => "u32",
            Num::U64 => "u64",
            Num::F32 => "f32",
            Num::F64 => "f64",
        }
    }

    pub(crate) fn conv(self) -> String {
        format!("to{}", self.name().to_uppercase())
    }

    pub(crate) fn is_float(self) -> bool {
        matches!(self, Num::F32 | Num::F64)
    }

    pub(crate) fn signed(self) -> bool {
        matches!(self, Num::I8 | Num::I16 | Num::I32 | Num::I64)
    }

    pub(crate) fn bits(self) -> u32 {
        match self {
            Num::I8 | Num::U8 => 8,
            Num::I16 | Num::U16 => 16,
            Num::I32 | Num::U32 | Num::F32 => 32,
            Num::I64 | Num::U64 | Num::F64 => 64,
        }
    }

    pub(crate) fn wide(self) -> bool {
        self.bits() == 64
    }

    pub(crate) fn shift(self) -> u32 {
        match self.bits() {
            8 => 0,
            16 => 1,
            32 => 2,
            _ => 3,
        }
    }

    pub(crate) fn bytes(self) -> u32 {
        self.bits() / 8
    }

    pub(crate) fn min(self) -> i128 {
        if self.signed() {
            -(1i128 << (self.bits() - 1))
        } else {
            0
        }
    }

    pub(crate) fn max(self) -> i128 {
        if self.signed() {
            (1i128 << (self.bits() - 1)) - 1
        } else {
            (1i128 << self.bits()) - 1
        }
    }

    pub(crate) fn wit(self) -> crate::wit::Wit {
        use crate::wit::Wit;
        match self {
            Num::I8 => Wit::S8,
            Num::I16 => Wit::S16,
            Num::I32 => Wit::S32,
            Num::I64 => Wit::S64,
            Num::U8 => Wit::U8,
            Num::U16 => Wit::U16,
            Num::U32 => Wit::U32,
            Num::U64 => Wit::U64,
            Num::F32 => Wit::F32,
            Num::F64 => Wit::F64,
        }
    }

    pub(crate) fn load(self, off: u32) -> Instruction<'static> {
        match self {
            Num::I8 => Instruction::I32Load8S(ma(off, 0)),
            Num::U8 => Instruction::I32Load8U(ma(off, 0)),
            Num::I16 => Instruction::I32Load16S(ma(off, 1)),
            Num::U16 => Instruction::I32Load16U(ma(off, 1)),
            Num::I32 | Num::U32 => Instruction::I32Load(ma(off, 2)),
            Num::I64 | Num::U64 => Instruction::I64Load(ma(off, 3)),
            Num::F32 => Instruction::F32Load(ma(off, 2)),
            Num::F64 => Instruction::F64Load(ma(off, 3)),
        }
    }

    pub(crate) fn store(self, off: u32) -> Instruction<'static> {
        match self {
            Num::I8 | Num::U8 => Instruction::I32Store8(ma(off, 0)),
            Num::I16 | Num::U16 => Instruction::I32Store16(ma(off, 1)),
            Num::I32 | Num::U32 => Instruction::I32Store(ma(off, 2)),
            Num::I64 | Num::U64 => Instruction::I64Store(ma(off, 3)),
            Num::F32 => Instruction::F32Store(ma(off, 2)),
            Num::F64 => Instruction::F64Store(ma(off, 3)),
        }
    }

    pub(crate) fn val(self) -> ValType {
        match self {
            Num::F32 => ValType::F32,
            Num::F64 => ValType::F64,
            Num::I64 | Num::U64 => ValType::I64,
            _ => ValType::I32,
        }
    }
}
