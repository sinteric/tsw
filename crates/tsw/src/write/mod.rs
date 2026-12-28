use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use oxc_span::Span;
use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::R;
use crate::check::{Checked, Together};
use crate::files::Texts;
use crate::ir::{Func, FuncId, Host, LocalId, Shape, Stands, Stmt};
use crate::layout::{F_ALLOC, N_HELPERS, STACK_AT};
use crate::regex::Regex;
use crate::sites::{STACK_SLOTS, TrapSite};
use crate::sitetable::SiteTable;
use crate::telling::Comes;
use crate::textform::TextForms;
use crate::types::{Ro, Ty};
use crate::typetab::Types;
use crate::widenings::Widenings;
use crate::wit::Interface;

mod abi;
mod across;
mod arrays;
mod asyncs;
mod budget;
mod calm;
mod casts;
mod chain;
mod core;
mod crossing;
mod each;
mod errors;
mod expr;
mod fixed;
mod fncalls;
mod groups;
mod grow;
mod iface;
mod ints;
mod keyed;
mod keys;
mod lits;
mod mixes;
mod module;
mod nums;
mod object;
mod order;
mod origins;
mod places;
mod plan;
mod ran;
pub(crate) mod reach;
mod regexes;
mod shape;
mod sort;
mod steps;
mod still;
mod stmt;
mod strings;
mod tables;
mod throws;
mod together;
mod trial;
mod values;
mod wires;

use across::{Trees, unused_tree};
use asyncs::AsyncOut;
use budget::Made;
use crossing::Crossing;
use errors::{Label, OpenFinally, Placed};
use fixed::{Fixed, Thing};
use lits::{LitIds, lit_ids};
use origins::Origins;
use places::Places;
use plan::{FnAt, HostAt, Import, Job};
use ran::Ran;
use regexes::Slot;
use shape::Sig;
use throws::Throws;
use trial::Trial;

pub(crate) struct Out<'c> {
    pub(crate) t: Types,
    pub(crate) hosts: &'c [Host],
    pub(crate) funcs: &'c [Option<Func>],
    pub(crate) spaces: &'c HashSet<String>,
    pub(crate) types: Vec<Sig>,
    pub(crate) strings: HashMap<String, i32>,
    pub(crate) data: Vec<u8>,
    pub(crate) call_stack: bool,
    pub(crate) library: u32,
    pub(crate) in_library: bool,
    pub(crate) caller: Option<u32>,
    pub(crate) uses_dec: bool,
    pub(crate) uses_numparse: bool,
    pub(crate) uses_ftos: bool,
    pub(crate) uses_append: bool,
    pub(crate) uses_case: bool,
    pub(crate) order_at: Option<u32>,
    pub(crate) uses_inbox: bool,
    pub(crate) regexes: &'c [Regex],
    pub(crate) regex_slots: Vec<Slot>,
    pub(crate) form_at: HashMap<TextForms, Vec<usize>>,
    pub(crate) regex_at: HashMap<usize, i32>,
    pub(crate) lit_ids: LitIds,
    pub(crate) lit_texts: Option<u32>,
    pub(crate) places: Places,
    pub(crate) constants: HashSet<FuncId>,
    pub(crate) library_used: HashSet<FuncId>,
    pub(crate) fixed: HashMap<FuncId, Fixed>,
    fixed_room: Cell<usize>,
    pub(crate) fixed_places: HashMap<FuncId, i32>,
    pub(crate) things: HashMap<Thing, (Fixed, u64)>,
    pub(crate) ran: Ran,
    trial: Option<Trial<'c>>,
    pub(crate) sites: SiteTable,
    pub(crate) cur_span: Span,
    pub(crate) imports: Vec<Import>,
    pub(crate) wit_imports: Vec<Host>,
    pub(crate) boundary: BTreeMap<String, (Vec<Ty>, Ty)>,
    pub(crate) host_at: Vec<HostAt>,
    pub(crate) crossing: Rc<Crossing>,
    pub(crate) call_hosts: HashMap<usize, HostAt>,
    pub(crate) call_fns: HashMap<usize, u32>,
    pub(crate) trees: Trees,
    pub(crate) keep_idx: Option<u32>,
    pub(crate) any_changes: bool,
    pub(crate) fb: u32,
    pub(crate) fn_at: Vec<FnAt>,
    pub(crate) n_lifts: u32,
    pub(crate) calls_values: bool,
    pub(crate) env_ptrs: Vec<Vec<(u32, Ty)>>,
    pub(crate) tids: Vec<Ty>,
    pub(crate) tid_at: HashMap<Ty, usize>,
    pub(crate) code: Vec<I<'static>>,
    pub(crate) locals: Vec<ValType>,
    pub(crate) n_params: u32,
    pub(crate) ck: Option<[u32; 3]>,
    pub(crate) labels: Vec<Placed>,
    pub(crate) depth: u32,
    pub(crate) finals: Vec<OpenFinally>,
    pub(crate) throws: Throws,
    pub(crate) error_tid: i32,
    pub(crate) together: Option<Together>,
    pub(crate) passes: &'c HashSet<FuncId>,
    pub(crate) comes: &'c Comes,
    pub(crate) stands: &'c HashMap<FuncId, Stands>,
    pub(crate) origins: Origins,
    pub(crate) woken: Vec<FuncId>,
    pub(crate) wakes: usize,
    pub(crate) ret: Ty,
    pub(crate) func: Option<&'c Func>,
    pub(crate) vars: Vec<u32>,
    pub(crate) own: HashMap<LocalId, u32>,
    pub(crate) shown: Vec<LocalId>,
    pub(crate) in_lams: u32,
    pub(crate) asy: Option<AsyncOut>,
    pub(crate) guarded: bool,
    pub(crate) body_span: Option<Span>,
    pub(crate) made: Option<Made>,
}

pub(crate) struct Written {
    pub(crate) wasm: Vec<u8>,
    pub(crate) interface: Interface,
    pub(crate) sites: Vec<TrapSite>,
    pub(crate) widenings: Widenings,
}

#[derive(Default)]
struct Built {
    types: Vec<Sig>,
    bodies: Vec<WFunction>,
    made: Vec<Option<Made>>,
}

impl Built {
    fn push(&mut self, (sig, body): (Sig, WFunction), made: Option<Made>) {
        self.types.push(sig);
        self.bodies.push(body);
        self.made.push(made);
    }
}

fn any_changes(funcs: &[Option<Func>]) -> bool {
    let mut shapes = funcs.iter().flatten().map(|f| &f.shape);
    shapes.any(|s| matches!(s, Shape::Value { changes: true, .. }))
}

pub(crate) fn write(
    checked: &mut Checked,
    (library, call_stack): (u32, bool),
    at: &Texts<'_>,
) -> R<Written> {
    let (mut out, widenings) = Out::new(checked, library, call_stack);
    out.fix_constants();
    let left = out.left();
    if left.is_empty() {
        return out.written(checked, at.src, widenings);
    }
    let fixed = std::mem::take(&mut out.fixed);
    let ran = trial::work_out(checked, fixed, &left, (library, at))?;
    let (mut out, _) = Out::new(checked, library, call_stack);
    (out.fixed, out.ran) = ran;
    out.written(checked, at.src, widenings)
}

impl<'c> Out<'c> {
    fn new(checked: &'c Checked, library: u32, call_stack: bool) -> (Out<'c>, Widenings) {
        let crossing = Crossing::of(checked);
        let (places, widenings) = Places::of(checked, &crossing);
        let mut out = Out {
            t: checked.types.clone(),
            hosts: &checked.hosts,
            funcs: &checked.funcs,
            spaces: &checked.spaces,
            types: vec![],
            strings: HashMap::new(),
            data: vec![0; STACK_AT as usize],
            call_stack,
            library,
            caller: None,
            in_library: false,
            uses_dec: false,
            uses_numparse: false,
            uses_ftos: false,
            uses_append: false,
            uses_case: false,
            order_at: None,
            uses_inbox: false,
            regexes: &checked.regexes,
            regex_slots: vec![],
            form_at: HashMap::new(),
            regex_at: HashMap::new(),
            lit_ids: lit_ids(&checked.types),
            lit_texts: None,
            places,
            constants: HashSet::new(),
            library_used: HashSet::new(),
            fixed: HashMap::new(),
            fixed_room: Cell::new(fixed::FIXED_ROOM),
            fixed_places: HashMap::new(),
            things: HashMap::new(),
            ran: Ran::of(vec![]),
            trial: None,
            sites: SiteTable::default(),
            cur_span: Span::default(),
            imports: vec![],
            wit_imports: vec![],
            boundary: BTreeMap::new(),
            host_at: vec![],
            crossing: Rc::new(crossing),
            call_hosts: HashMap::new(),
            call_fns: HashMap::new(),
            trees: Trees::default(),
            keep_idx: None,
            any_changes: any_changes(&checked.funcs),
            fb: 0,
            fn_at: vec![],
            n_lifts: 0,
            calls_values: false,
            env_ptrs: vec![],
            tids: vec![],
            tid_at: HashMap::new(),
            code: vec![],
            locals: vec![],
            n_params: 0,
            ck: None,
            labels: vec![],
            depth: 0,
            finals: vec![],
            throws: Throws::default(),
            error_tid: 0,
            together: checked.together,
            passes: &checked.passes,
            comes: &checked.comes,
            stands: &checked.stands,
            origins: Origins::none(),
            woken: vec![],
            wakes: 0,
            ret: Ty::Void,
            func: None,
            vars: vec![],
            own: HashMap::new(),
            shown: vec![],
            in_lams: 0,
            asy: None,
            guarded: false,
            body_span: None,
            made: None,
        };
        if call_stack {
            let slots = STACK_SLOTS as usize * 4;
            out.data.resize(STACK_AT as usize + slots, 0);
        }
        (out, widenings)
    }

    fn written(mut self, checked: &'c Checked, src: &str, widenings: Widenings) -> R<Written> {
        self.used_library();
        let wasm = self.program(checked)?;
        Ok(Written {
            wasm,
            interface: self.interface(checked),
            sites: self.sites.resolve(src),
            widenings,
        })
    }

    fn program(&mut self, checked: &'c Checked) -> R<Vec<u8>> {
        let mut exports = self.plan(&checked.exports);
        self.throws = Throws::of(checked, self.call_hosts.keys().copied());
        if self.throws.used {
            let error = self.t.classes[self.t.error].st;
            self.error_tid = self.tid_of(&Ty::Struct(error, Ro::Mut));
        }
        let jobs = self.jobs(&checked.exports);
        let base = self.fb + N_HELPERS;
        let mut built = Built::default();
        for job in &jobs {
            self.made = None;
            let done = self.job(*job);
            let made = self.made.take();
            built.push(done, made);
        }
        let lifts_from = built.made.len();
        for f in 0..self.funcs.len() {
            if self.fn_at[f].slot.is_none() {
                continue;
            }
            self.made = None;
            let done = self.lift(f);
            let made = self.made.take();
            built.push(done, made);
            if self.func(f).asy {
                built.push(self.lift_resume(f), None);
            }
        }
        let Built {
            mut types,
            mut bodies,
            made,
        } = built;
        self.spend_on_entry(base, lifts_from, made, &mut bodies);
        let trees_from = types.len();
        for _ in 0..self.trees.count() {
            let (t, b) = unused_tree();
            types.push(t);
            bodies.push(b);
        }
        let mut next = base + types.len() as u32;
        let mut more = self.call_exports();
        more.extend(self.makers());
        for (n, t, b) in more {
            types.push(t);
            bodies.push(b);
            exports.push((n, next));
            next += 1;
        }
        let raising = self.raising(&checked.exports);
        for ex in &mut exports {
            let throws = raising.contains(&ex.1);
            let (t, b) = if let Some((params, ret)) = self.boundary.get(&ex.0).cloned() {
                if !throws && !self.needs_wrapper(&params, &ret) {
                    continue;
                }
                let inner = types[(ex.1 - base) as usize].clone();
                self.export_wrapper((ex.1, throws), &params, &ret, inner)
            } else if throws {
                self.resume_wrapper(ex.1)
            } else {
                continue;
            };
            types.push(t);
            bodies.push(b);
            ex.1 = next;
            next += 1;
        }
        for (at, body) in self.tree_fns() {
            bodies[trees_from + at] = body;
        }
        self.finish(types, bodies, exports, base + lifts_from as u32)
    }

    fn job(&mut self, job: Job) -> (Sig, WFunction) {
        match job {
            Job::Body(f) => self.body(f),
            Job::AsyncBody(f) => self.async_body(f),
            Job::AsyncStart(f) => self.async_start(f),
            Job::AsyncResult(f) => self.async_result(f),
            Job::CallFn(k) => self.call_fn(k),
            Job::StartFn(k) => self.start_fn(k),
        }
    }

    pub(crate) fn begin_fn(&mut self, ret: &Ty) {
        self.code.clear();
        self.locals.clear();
        self.wakes = 0;
        self.ck = None;
        self.labels.clear();
        self.depth = 0;
        self.ret = ret.clone();
        self.func = None;
        self.vars.clear();
        self.own.clear();
        self.shown.clear();
        self.in_lams = 0;
        self.asy = None;
        self.guarded = false;
        self.body_span = None;
        self.caller = None;
        self.in_library = false;
    }

    pub(crate) fn func(&self, f: FuncId) -> &'c Func {
        self.funcs[f]
            .as_ref()
            .expect("a function in use has its body")
    }

    pub(crate) fn open_fn(&mut self, f: FuncId, first: u32, free: u32) {
        let func = self.func(f);
        self.begin_fn(&func.ret);
        self.func = Some(func);
        self.in_library = func.span.start >= self.library;
        self.body_span = (!self.in_library).then_some(func.span);
        self.vars = vec![u32::MAX; func.locals.len()];
        let mut at = first;
        if func.asy {
            self.n_params = free;
        } else {
            for p in &func.params {
                self.vars[*p] = at;
                at += func.locals[*p].ty.vals().len() as u32;
            }
            self.n_params = at;
        }
        self.find_grown(func);
    }

    pub(crate) fn var(&mut self, id: LocalId) -> u32 {
        if self.vars[id] == u32::MAX {
            let func = self.func.expect("a function is being written");
            let l = &func.locals[id];
            self.vars[id] = if l.cell {
                self.tmp(ValType::I32)
            } else {
                self.new_local(&l.ty)
            };
        }
        self.vars[id]
    }

    pub(crate) fn end_fn(&mut self) -> WFunction {
        self.code.push(I::End);
        self.note_caller();
        let mut func = WFunction::new(self.locals.iter().map(|v| (1u32, *v)));
        for i in &self.code {
            func.instruction(i);
        }
        self.made = Some(Made::of(
            &self.code,
            &self.locals,
            self.body_span.take(),
            self.wakes,
        ));
        self.asy = None;
        func
    }

    pub(crate) fn whole_body(&mut self, body: &'c [Stmt]) {
        self.stmts(body);
        if self.ret != Ty::Void {
            self.e(I::Unreachable);
        }
    }

    fn body(&mut self, f: FuncId) -> (Sig, WFunction) {
        let func = self.func(f);
        self.open_fn(f, 0, 0);
        self.runs_after(f);
        let throws = self.throws.func(f);
        self.may_throw(throws);
        if let Shape::Ctor { this } = func.shape {
            self.new_object(this);
            self.stmts(&func.body);
            let me = self.var(this);
            self.e(I::LocalGet(me));
            if throws {
                self.e(I::Return);
            }
        } else {
            self.whole_body(&func.body);
        }
        if throws {
            self.end_throwing(&func.ret);
        }
        ((self.params_of(f), func.ret.vals()), self.end_fn())
    }

    fn new_object(&mut self, this: LocalId) {
        let func = self.func.expect("a constructor is being written");
        let ty = &func.locals[this].ty;
        let Ty::Struct(st, _) = ty else {
            unreachable!("a class is an object")
        };
        let size = self.struct_size(*st) as i32;
        let tid = self.tid_of(&Ty::Struct(*st, Ro::Mut));
        self.e(I::I32Const(size));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let me = self.var(this);
        self.e(I::LocalTee(me));
        self.e(I::I32Const(0));
        self.e(I::I32Const(size));
        self.e(I::MemoryFill(0));
    }

    pub(crate) fn params_of(&self, f: FuncId) -> Vec<ValType> {
        let func = self.func(f);
        let params = func.params.iter();
        params.flat_map(|p| func.locals[*p].ty.vals()).collect()
    }

    pub(crate) fn local_ty(&self, id: LocalId) -> &'c Ty {
        &self.func.expect("a function is being written").locals[id].ty
    }

    pub(crate) fn is_cell(&self, id: LocalId) -> bool {
        self.func.expect("a function is being written").locals[id].cell
    }
}
