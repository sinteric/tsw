use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::TSType;
use wasm_encoder::{Instruction, ValType};

use crate::layout::ma;

use crate::syntax::Waits;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Ro {
    Mut,
    Parts,
    Deep,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    Num(Num),
    Bool,
    Str,
    Dec,
    Void,
    NullLit,
    Struct(usize, Ro),
    Union(usize, Ro),
    Variant(usize, usize, Ro),
    Array(Box<Ty>, bool),
    Null(Box<Ty>),
    Res(usize),
    Fn(usize),
    Lits(usize),
    Places,
}

pub(crate) const MAX_TYPE_DEPTH: usize = 64;

impl Ty {
    pub(crate) const I64: Ty = Ty::Num(Num::I64);
    pub(crate) const F64: Ty = Ty::Num(Num::F64);

    pub(crate) fn num(&self) -> Option<Num> {
        match self {
            Ty::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub(crate) fn int(&self) -> Option<Num> {
        self.num().filter(|n| !n.is_float())
    }

    pub(crate) fn too_deep(&self) -> bool {
        let mut t = self;
        for _ in 0..=MAX_TYPE_DEPTH {
            match t {
                Ty::Array(el, _) | Ty::Null(el) => t = el,
                _ => return false,
            }
        }
        true
    }

    pub(crate) fn or_null(self) -> Ty {
        match self {
            Ty::Null(_) => self,
            t => Ty::Null(Box::new(t)),
        }
    }

    pub(crate) fn arr(el: Ty) -> Ty {
        Ty::Array(Box::new(el), false)
    }

    pub(crate) fn is_ptr(&self) -> bool {
        matches!(
            self,
            Ty::Str
                | Ty::Dec
                | Ty::Struct(..)
                | Ty::Union(..)
                | Ty::Variant(..)
                | Ty::Array(..)
                | Ty::Fn(_)
        )
    }

    pub(crate) fn deep(&self) -> Ty {
        match self {
            Ty::Struct(i, _) => Ty::Struct(*i, Ro::Deep),
            Ty::Union(u, _) => Ty::Union(*u, Ro::Deep),
            Ty::Variant(u, v, _) => Ty::Variant(*u, *v, Ro::Deep),
            Ty::Array(el, _) => Ty::Array(Box::new(el.deep()), true),
            Ty::Null(t) => Ty::Null(Box::new(t.deep())),
            t => t.clone(),
        }
    }

    pub(crate) fn plain(&self) -> Ty {
        match self {
            Ty::Struct(i, _) => Ty::Struct(*i, Ro::Mut),
            Ty::Union(u, _) => Ty::Union(*u, Ro::Mut),
            Ty::Variant(u, v, _) => Ty::Variant(*u, *v, Ro::Mut),
            Ty::Array(el, _) => Ty::arr(el.plain()),
            Ty::Null(t) => Ty::Null(Box::new(t.plain())),
            t => t.clone(),
        }
    }

    pub(crate) fn readonly(&self) -> bool {
        match self {
            Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Variant(_, _, r) => *r == Ro::Deep,
            Ty::Array(_, ro) => *ro,
            _ => false,
        }
    }

    pub(crate) fn parts_readonly(&self) -> bool {
        match self {
            Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Variant(_, _, r) => *r != Ro::Mut,
            _ => false,
        }
    }

    pub(crate) fn value(self) -> Ty {
        match self {
            Ty::Variant(u, _, r) => Ty::Union(u, r),
            t => t,
        }
    }
    pub(crate) fn scalar_vt(&self) -> Option<ValType> {
        match self {
            Ty::Num(n) => Some(n.val()),
            Ty::Bool | Ty::Res(_) | Ty::Lits(_) | Ty::Places => Some(ValType::I32),
            _ => None,
        }
    }
    pub(crate) fn vals(&self) -> Vec<ValType> {
        match self {
            Ty::Void | Ty::NullLit => vec![],
            Ty::Null(t) if t.is_ptr() => vec![ValType::I32],
            Ty::Null(t) => vec![t.scalar_vt().unwrap(), ValType::I32],
            t if t.is_ptr() => vec![ValType::I32],
            t => vec![t.scalar_vt().unwrap()],
        }
    }
    pub(crate) fn plain_lits(&self) -> Option<usize> {
        match self {
            Ty::Lits(i) => Some(*i),
            Ty::Null(t) => t.plain_lits(),
            _ => None,
        }
    }

    pub(crate) fn elem_shift(&self) -> u32 {
        match self {
            Ty::Null(t) if !t.is_ptr() => 4,
            Ty::Num(n) => n.shift(),
            _ => 2,
        }
    }

    pub(crate) fn slots(&self) -> u32 {
        match self {
            Ty::Null(t) if !t.is_ptr() => 2,
            _ => 1,
        }
    }
}

pub(crate) fn slot_off(fields: &[(String, Ty)], p: usize) -> u32 {
    8 * fields[..p].iter().map(|(_, t)| t.slots()).sum::<u32>()
}

pub(crate) fn slots_size(fields: &[(String, Ty)]) -> u32 {
    slot_off(fields, fields.len())
}

#[derive(Clone)]
pub(crate) struct StructDef {
    pub(crate) name: String,
    pub(crate) fields: Vec<(String, Ty)>,
    pub(crate) cls: Option<usize>,
    pub(crate) ro: Vec<bool>,
}

#[derive(Clone)]
pub(crate) struct Method {
    pub(crate) name: String,
    pub(crate) sig: FnSig,
    pub(crate) private: bool,
}

#[derive(Clone)]
pub(crate) struct ClassDef {
    pub(crate) st: usize,
    pub(crate) methods: Vec<Method>,
    pub(crate) ctor: u32,
    pub(crate) ctor_params: Vec<Ty>,
    pub(crate) readonly: Vec<bool>,
    pub(crate) private: Vec<bool>,
}

#[derive(Clone, Debug)]
pub(crate) enum AsyncSig {
    App { body: u32, frame: usize },
    Host { result: u32 },
}

#[derive(Clone)]
pub(crate) struct AsyncCx {
    pub(crate) frame: usize,
    pub(crate) fp: u32,
    pub(crate) rs: u32,
    pub(crate) next: i64,
    pub(crate) slots: HashMap<u32, u32>,
    pub(crate) waits: Rc<Waits>,
}

#[derive(Clone)]
pub(crate) struct Variant {
    pub(crate) kind: String,
    pub(crate) fields: Vec<(String, Ty)>,
    pub(crate) ro: Vec<bool>,
}

#[derive(Clone)]
pub(crate) struct LitSet {
    pub(crate) name: Option<String>,
    pub(crate) members: Vec<String>,
}

#[derive(Clone)]
pub(crate) struct UnionDef {
    pub(crate) name: String,
    pub(crate) variants: Vec<Variant>,
}

#[derive(Clone)]
pub(crate) struct FnSig {
    pub(crate) idx: u32,
    pub(crate) params: Vec<Ty>,
    pub(crate) ret: Ty,
    pub(crate) asy: Option<AsyncSig>,
}

#[derive(Clone)]
pub(crate) struct Local {
    pub(crate) ty: Ty,
    pub(crate) idx: u32,
    pub(crate) mutable: bool,
    pub(crate) lam: Option<usize>,
    pub(crate) cell: bool,
    pub(crate) lit: Option<std::rc::Rc<str>>,
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Label {
    Other,
    Break,
    Continue,
    Ret,
}

#[derive(Clone)]
pub(crate) enum Alias<'s> {
    Struct(usize),
    Union(usize),
    Res(usize),
    Plain(&'s TSType<'s>),
}

#[derive(Clone)]
pub(crate) struct ResDef {
    pub(crate) name: String,
    pub(crate) methods: Vec<(String, u32, Vec<Ty>, Ty)>,
    pub(crate) asy_methods: Vec<(String, FnSig)>,
    pub(crate) drop_idx: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

#[derive(Clone)]
pub(crate) struct Import {
    pub(crate) name: String,
    pub(crate) params: Vec<ValType>,
    pub(crate) results: Vec<ValType>,
}
