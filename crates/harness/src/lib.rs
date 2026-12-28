pub mod canon;
mod clock;
mod diff;
mod generator;
mod js;
mod node;
mod order;
mod programs;
mod split;
mod tsc;
mod wasm;

pub use diff::{Checker, Mismatch, Report};
pub use generator::{
    generate, generate_dates, generate_json, generate_keepers, generate_kinds, generate_maps,
    generate_members, generate_objects, generate_patterns, generate_records, generate_steps,
    generate_text_types, generate_texts, generate_together, generate_unknown,
};
pub use js::{Export, Scalar, exports, to_js};
pub use node::{Answer, Node};
pub use order::order_table;
pub use programs::{
    Block, BlockKind, block_files, block_world, folders, generated, generated_text, root,
    rule_blocks, rules_doc, sources, with_world,
};
pub use split::split;
pub use tsc::{Source, TscError, tsc};
pub use wasm::{Mode, Program, Runner};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    I64(i64),
    F64(u64),
    Bool(bool),
    Str(String),
    Void,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Value(Value),
    Trap(String),
    Thrown(String),
}

impl Value {
    fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::F64(a), Value::F64(b)) => {
                a == b || (f64::from_bits(*a).is_nan() && f64::from_bits(*b).is_nan())
            }
            (a, b) => a == b,
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::I64(x) => write!(f, "{x}"),
            Value::F64(b) => write!(f, "{:?}", f64::from_bits(*b)),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Void => f.write_str("void"),
        }
    }
}

impl std::fmt::Display for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Outcome::Value(v) => v.fmt(f),
            Outcome::Trap(m) => write!(f, "trap ({m})"),
            Outcome::Thrown(m) => write!(f, "threw {m:?}"),
        }
    }
}

pub fn options() -> tsw::Options<'static> {
    tsw::Options {
        call_stack: std::env::var_os("TSW_CALL_STACK").is_some(),
        ..tsw::Options::default()
    }
}
