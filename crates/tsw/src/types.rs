use std::collections::HashMap;

use oxc_ast::ast::TSType;
use wasm_encoder::ValType;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ty {
    I64,
    F64,
    Bool,
    Str,
    Void,
    NullLit,
    Struct(usize),
    Union(usize),
    Variant(usize, usize),
    Array(Box<Ty>),
    Null(Box<Ty>),
    Res(usize),
    Fn(usize),
}

impl Ty {
    pub(crate) fn is_ptr(&self) -> bool {
        matches!(
            self,
            Ty::Str | Ty::Struct(_) | Ty::Union(_) | Ty::Variant(..) | Ty::Array(_) | Ty::Fn(_)
        )
    }
    pub(crate) fn scalar_vt(&self) -> Option<ValType> {
        match self {
            Ty::I64 => Some(ValType::I64),
            Ty::F64 => Some(ValType::F64),
            Ty::Bool | Ty::Res(_) => Some(ValType::I32),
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
    pub(crate) fn elem_shift(&self) -> u32 {
        match self {
            Ty::I64 | Ty::F64 => 3,
            _ => 2,
        }
    }
}

pub(crate) struct StructDef {
    pub(crate) name: String,
    pub(crate) fields: Vec<(String, Ty)>,
    pub(crate) cls: Option<usize>,
}

pub(crate) struct Method {
    pub(crate) name: String,
    pub(crate) sig: FnSig,
    pub(crate) private: bool,
}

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

pub(crate) struct AsyncCx {
    pub(crate) frame: usize,
    pub(crate) fp: u32,
    pub(crate) rs: u32,
    pub(crate) next: i64,
    pub(crate) slots: HashMap<u32, u32>,
}

pub(crate) struct Variant {
    pub(crate) kind: String,
    pub(crate) fields: Vec<(String, Ty)>,
}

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
}

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Label {
    Other,
    Break,
    Continue,
    Stage,
    Ret,
}

pub(crate) enum Alias<'s> {
    Struct(usize),
    Union(usize),
    Res(usize),
    Plain(&'s TSType<'s>),
}

pub(crate) struct ResDef {
    pub(crate) name: String,
    pub(crate) methods: Vec<(String, u32, Vec<Ty>, Ty)>,
    pub(crate) drop_idx: u32,
}

pub(crate) struct Import {
    pub(crate) name: String,
    pub(crate) params: Vec<ValType>,
    pub(crate) results: Vec<ValType>,
}
