mod apart;
mod decls;
mod iface;
mod kinds;
mod sites;
mod templates;
mod textform;
mod trees;
mod typenames;
mod version;
mod wit;
mod world;

#[cfg(feature = "compile")]
mod casedata;
#[cfg(feature = "compile")]
mod casemap;
#[cfg(feature = "compile")]
mod casts;
#[cfg(feature = "compile")]
mod chars;
#[cfg(feature = "compile")]
mod check;
#[cfg(feature = "compile")]
mod circles;
#[cfg(feature = "compile")]
mod compiler;
#[cfg(feature = "compile")]
mod crossed;
#[cfg(feature = "compile")]
mod decops;
#[cfg(feature = "compile")]
mod files;
#[cfg(feature = "compile")]
mod fits;
#[cfg(feature = "compile")]
mod folds;
#[cfg(feature = "compile")]
mod formfits;
#[cfg(feature = "compile")]
mod hash;
#[cfg(feature = "compile")]
mod ir;
#[cfg(feature = "compile")]
mod known;
#[cfg(feature = "compile")]
mod layout;
#[cfg(feature = "compile")]
mod leaves;
#[cfg(feature = "compile")]
mod library;
#[cfg(feature = "compile")]
mod limits;
#[cfg(feature = "compile")]
mod lower;
#[cfg(feature = "compile")]
mod match_loops;
#[cfg(feature = "compile")]
mod mixes;
#[cfg(feature = "compile")]
mod numparse;
#[cfg(feature = "compile")]
#[cfg(feature = "compile")]
mod regex;
#[cfg(feature = "compile")]
mod remainder;
#[cfg(feature = "compile")]
mod rigid;
#[cfg(feature = "compile")]
mod runtime;
#[cfg(feature = "compile")]
mod sitetable;
#[cfg(feature = "compile")]
mod strops;
#[cfg(feature = "compile")]
mod syntax;
#[cfg(feature = "compile")]
mod telling;
#[cfg(feature = "compile")]
mod text;
#[cfg(feature = "compile")]
mod to_wit;
#[cfg(feature = "compile")]
mod types;
#[cfg(feature = "compile")]
mod typetab;
#[cfg(feature = "compile")]
mod visit;
#[cfg(feature = "compile")]
mod waits;
#[cfg(feature = "compile")]
mod widenings;
#[cfg(feature = "compile")]
mod worldcheck;
#[cfg(feature = "compile")]
mod write;

pub use iface::{INTERFACE_FORMAT, read_interface, write_interface};
pub use kinds::{Class, Kind, Kinds};
pub use sites::{
    ANSWER_GLOBAL, BUDGET_GLOBAL, DEPTH_GLOBAL, NEW_ERROR, SITE_GLOBAL, STACK_GLOBAL, STACK_SLOTS,
    THROW, THROWN_GLOBAL, Thrown, TrapKind, TrapSite, call_stack, lookup_site, site_kind,
    site_number, stack_sites, strip_sites, thrown, trap_site, trap_sites,
};
pub use textform::{Hole, TextForm, TextForms};
pub use trees::{MAX_DEEP, Pairs, Tree};
pub use typenames::{fill_name, list_name, type_args};
pub use version::{ABI_VERSION, abi_version};
pub use wit::{
    Choices, DateKind, Field, FuncType, HOST_FN, Interface, Item, MapKind, Tag, Wit,
    call_export_name, call_host_name, param_name,
};
pub use world::{World, WorldExport, WorldFunc, WorldResource, WorldType, camel};

#[cfg(feature = "compile")]
pub use compiler::{
    CompileError, Fix, Module, NumberAt, Options, Output, RUNTIME_HELPERS, TextAt, TurnAt, compile,
    compile_files, compile_files_for, compile_files_with, compile_for, compile_with,
};
#[cfg(feature = "compile")]
pub(crate) use compiler::{
    R, deep_stack, err_rule, err_rule_fix, in_prelude, line_col, locate, semantic_message,
    syntax_message,
};
#[cfg(feature = "compile")]
pub use widenings::Turn;
