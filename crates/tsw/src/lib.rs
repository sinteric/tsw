mod decls;
mod iface;
mod sites;
mod templates;
mod version;
mod wit;
mod world;

#[cfg(feature = "compile")]
mod abi;
#[cfg(feature = "compile")]
mod arrays;
#[cfg(feature = "compile")]
mod async_values;
#[cfg(feature = "compile")]
mod asyncs;
#[cfg(feature = "compile")]
mod budget;
#[cfg(feature = "compile")]
mod casedata;
#[cfg(feature = "compile")]
mod casemap;
#[cfg(feature = "compile")]
mod chains;
#[cfg(feature = "compile")]
mod closures;
#[cfg(feature = "compile")]
mod compiler;
#[cfg(feature = "compile")]
mod consts;
#[cfg(feature = "compile")]
mod cx;
#[cfg(feature = "compile")]
mod decimal;
#[cfg(feature = "compile")]
mod decops;
#[cfg(feature = "compile")]
mod defaults;
#[cfg(feature = "compile")]
mod destructure;
#[cfg(feature = "compile")]
mod expr;
#[cfg(feature = "compile")]
mod files;
#[cfg(feature = "compile")]
mod fncalls;
#[cfg(feature = "compile")]
mod fnvals;
#[cfg(feature = "compile")]
mod generics;
#[cfg(feature = "compile")]
mod handlers;
#[cfg(feature = "compile")]
mod layout;
#[cfg(feature = "compile")]
mod leaves;
#[cfg(feature = "compile")]
mod limits;
#[cfg(feature = "compile")]
mod lits;
#[cfg(feature = "compile")]
mod module;
#[cfg(feature = "compile")]
mod numbers;
#[cfg(feature = "compile")]
mod numops;
#[cfg(feature = "compile")]
mod numparse;
#[cfg(feature = "compile")]
mod optional;
#[cfg(feature = "compile")]
mod program;
#[cfg(feature = "compile")]
mod readonly;
#[cfg(feature = "compile")]
mod runtime;
#[cfg(feature = "compile")]
mod sitetable;
#[cfg(feature = "compile")]
mod sort;
#[cfg(feature = "compile")]
mod stmt;
#[cfg(feature = "compile")]
mod strings;
#[cfg(feature = "compile")]
mod strops;
#[cfg(feature = "compile")]
mod syntax;
#[cfg(feature = "compile")]
mod text;
#[cfg(feature = "compile")]
mod typepass;
#[cfg(feature = "compile")]
mod types;
#[cfg(feature = "compile")]
mod worldcheck;

pub use iface::{INTERFACE_FORMAT, read_interface, write_interface};
pub use sites::{
    BUDGET_GLOBAL, DEPTH_GLOBAL, SITE_GLOBAL, STACK_GLOBAL, STACK_SLOTS, TrapKind, TrapSite,
    call_stack, lookup_site, site_kind, site_number, stack_sites, strip_sites, trap_site,
    trap_sites,
};
pub use version::{ABI_VERSION, abi_version};
pub use wit::{
    FuncType, HOST_FN, Interface, Item, Wit, call_export_name, call_host_name, param_name,
};
pub use world::{World, WorldExport, WorldFunc, WorldParam, WorldResource, WorldType, camel};

#[cfg(feature = "compile")]
pub use compiler::{
    CompileError, Fix, Module, NumberAt, Options, Output, RUNTIME_HELPERS, compile, compile_files,
    compile_files_for, compile_files_with, compile_for, compile_with,
};
#[cfg(feature = "compile")]
pub(crate) use compiler::{
    R, deep_stack, err, err_rule, err_rule_fix, in_prelude, line_col, locate, syntax_message,
};
