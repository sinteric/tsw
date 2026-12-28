use oxc_allocator::Allocator;
use oxc_ast::ast::Program;

use crate::compiler::R;

mod indexed;
mod lists;
mod methods;
mod names;
mod privates;
mod properties;
mod statics;
mod taken;
mod together;
mod walks;
mod yields;

pub(crate) use indexed::as_records;
pub(crate) use lists::as_lists;
pub(crate) use methods::as_arrows;
pub(crate) use names::spelled;
pub(crate) use properties::{as_fields, makes_field};
pub(crate) use statics::Statics;
pub(crate) use taken::{as_functions, may_take};
pub(crate) use together::as_waits;
pub(crate) use walks::{WALK, is_walk, named_walks};
pub(crate) use yields::one_by_one;

pub(crate) fn needed(src: &str) -> bool {
    src.contains('#') || src.contains("static")
}

pub(crate) fn lower<'a>(
    program: &mut Program<'a>,
    statics: &Statics,
    alloc: &'a Allocator,
) -> R<()> {
    privates::as_named(program, alloc)?;
    statics::moved_out(program, statics, alloc)
}
