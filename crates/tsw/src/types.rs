use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::TSType;
use wasm_encoder::ValType;

use crate::syntax::Waits;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Ro {
    Mut,
    Parts,
    Deep,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    I64,
    F64,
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
    Arms(usize),
}

pub(crate) const MAX_TYPE_DEPTH: usize = 64;

impl Ty {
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
                | Ty::Arms(_)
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
            Ty::I64 => Some(ValType::I64),
            Ty::F64 => Some(ValType::F64),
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
            Ty::I64 | Ty::F64 => 3,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Num {
    F32,
    I32,
    U32,
}

impl Num {
    pub(crate) fn of(name: &str) -> Option<(Num, Ty)> {
        Some(match name {
            "f32" => (Num::F32, Ty::F64),
            "i32" => (Num::I32, Ty::I64),
            "u32" => (Num::U32, Ty::I64),
            _ => return None,
        })
    }

    pub(crate) fn wit(self) -> crate::wit::Wit {
        match self {
            Num::F32 => crate::wit::Wit::F32,
            Num::I32 => crate::wit::Wit::S32,
            Num::U32 => crate::wit::Wit::U32,
        }
    }

    pub(crate) fn val(self) -> ValType {
        match self {
            Num::F32 => ValType::F32,
            Num::I32 | Num::U32 => ValType::I32,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Narrow {
    pub(crate) params: Vec<Option<Num>>,
    pub(crate) ret: Option<Num>,
}

impl Narrow {
    pub(crate) fn is_empty(&self) -> bool {
        self.ret.is_none() && self.params.iter().all(Option::is_none)
    }
}

#[derive(Clone)]
pub(crate) struct Import {
    pub(crate) name: String,
    pub(crate) params: Vec<ValType>,
    pub(crate) results: Vec<ValType>,
}
