use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Expression, FormalParameter, IdentifierReference, Program, TSType, VariableDeclarator,
};
use oxc_semantic::{Scoping, SymbolId};
use oxc_span::Span;

use crate::files::{Spelling, Texts, unsealed};
use crate::ir::{self, FuncId, HostId, Lam, LocalId, Stands};
use crate::known::{Known, Value};
use crate::leaves::Sharing;
use crate::regex::Regex;
use crate::telling::{Comes, Flows};
use crate::types::{FnSig, Num, Ty};
use crate::typetab::Types;
use crate::visit::each_expr;
use crate::widenings::Widenings;
use crate::world::{World, WorldType};
use crate::{CompileError, TextAt};

mod accessors;
mod adapt;
mod any_count;
mod arrays;
mod arrows;
mod assign;
mod assign_when;
mod awaits;
mod by_kind;
mod bytes;
mod calls;
mod casts;
mod chain;
mod chosen;
mod class;
mod collections;
pub(crate) mod computed;
mod cond;
mod constant;
mod consts;
mod crossing;
mod decimal;
mod decl;
mod destructure;
mod echoes;
mod elsewhere;
mod equal;
mod expr;
mod field_types;
mod fit;
mod flats;
mod flow;
mod formats;
mod forms;
mod frozen;
pub(crate) mod generators;
mod generic;
mod generic_local;
mod given;
mod guards;
mod has_field;
mod held;
mod holes;
mod infer;
mod inherit;
mod json;
mod keyed;
mod labels;
mod left_out;
mod lends;
mod library;
mod listed;
mod literal;
mod loops;
mod made;
mod members;
mod named;
mod nested;
mod number_tests;
mod numbers;
mod objects;
mod objlit;
mod operators;
mod optional;
mod params;
mod parts;
mod plain_texts;
mod powers;
mod read_here;
mod reading;
mod readonly;
mod recall;
mod records;
pub(crate) mod regex;
mod reshape;
mod resolve;
mod rest;
mod rigid;
mod said;
mod sigs;
mod split;
mod spreads;
mod statics;
mod stmt;
mod strings;
mod switch;
mod targs;
mod temporal;
mod text_types;
mod there;
mod through;
mod together;
mod told_lists;
mod tries;
mod tuple_lists;
mod tuples;
mod typeofs;
mod unclear;
mod undo;
mod unknown;
mod values;
mod why;
mod widen;
mod wires;
mod words;
mod written;

pub(crate) use arrays::is_array_method;
pub(crate) use given::GIVEN;

use forms::Late;
pub(crate) use records::{RECORD, TABLE, sole_index};
pub(crate) use regex::{MATCH, PATTERN};
use through::Through;
use together::Begins;
pub(crate) use together::Together;
pub(crate) use typeofs::{WORDS, none_word};
pub(crate) use values::kept_in_env;
pub(crate) use widen::mixed;

use consts::ConstDef;
use flow::{Fact, Flow};
use generic::{GenCx, GenDecl, GenFn};
use generic_local::{LocalGen, MadeLocal};
use optional::{Cut, Learned};
use params::Ask;
use resolve::Alias;
use widen::Origin;

pub(crate) enum Fail {
    Told,
    Computed(Span),
    At(Box<CompileError>),
}

pub(crate) type C<T> = Result<T, Fail>;

impl From<CompileError> for Fail {
    fn from(e: CompileError) -> Fail {
        Fail::At(Box::new(e))
    }
}

pub(crate) fn fail<T>(span: Span, rule: &'static str, msg: impl Into<String>) -> C<T> {
    fail_fix(span, rule, msg, None)
}

pub(crate) fn fail_fix<T>(
    span: Span,
    rule: &'static str,
    msg: impl Into<String>,
    fix: Option<(Span, String)>,
) -> C<T> {
    crate::err_rule_fix(span, rule, msg, fix).map_err(Fail::from)
}

#[derive(Clone)]
pub(crate) struct Var {
    pub(crate) id: LocalId,
    pub(crate) mutable: bool,
    pub(crate) last: u32,
    pub(crate) read: Option<u32>,
    pub(crate) known: Option<Known>,
    pub(crate) fixed: Option<Value>,
    pub(crate) ro_init: Option<Span>,
    pub(crate) frozen: bool,
    pub(crate) loose: bool,
    pub(crate) unset: Option<Unset>,
    pub(crate) pending: bool,
    pub(crate) told: Option<Ty>,
}

#[derive(Clone, Copy)]
pub(crate) struct Unset {
    pub(crate) null_goes: Option<u32>,
}

impl Var {
    pub(crate) fn constant(id: LocalId) -> Var {
        Var {
            id,
            mutable: false,
            last: 0,
            read: None,
            known: None,
            fixed: None,
            ro_init: None,
            frozen: false,
            loose: false,
            unset: None,
            pending: false,
            told: None,
        }
    }
}

#[derive(Clone)]
pub(crate) enum Name {
    Var(Var),
    Lam(usize),
    Gen(usize),
    Bad,
}

#[derive(Clone, Copy)]
pub(crate) enum Fill<'s> {
    Must,
    Value(&'s Expression<'s>),
    Missing,
    Rest,
}

impl<'s> Fill<'s> {
    pub(crate) fn of(p: &'s FormalParameter<'s>) -> Fill<'s> {
        match &p.initializer {
            Some(d) => Fill::Value(d),
            None if p.optional => Fill::Missing,
            None => Fill::Must,
        }
    }
}

pub(crate) type Defaults<'s> = Rc<[Fill<'s>]>;

#[derive(Default)]
pub(crate) struct Fills<'s> {
    pub(crate) of: HashMap<FuncId, Defaults<'s>>,
    pub(crate) local: HashMap<SymbolId, Defaults<'s>>,
    pub(crate) typed: HashMap<FuncId, usize>,
}

#[derive(Clone)]
pub(crate) struct LocalFn<'s> {
    pub(crate) lam: usize,
    pub(crate) params: Vec<Ty>,
    pub(crate) defaults: Defaults<'s>,
    pub(crate) ret: Fact,
    pub(crate) written_ret: bool,
    pub(crate) guard: Option<guards::Guard>,
    pub(crate) code: infer::Code<'s>,
    pub(crate) sets: Vec<LocalId>,
    pub(crate) flow: Flow,
    pub(crate) mark: Option<LocalId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Goal {
    Value,
    Nothing,
    Test,
}

pub(crate) struct Returns<'s> {
    pub(crate) want: Option<Ty>,
    pub(crate) hint: Option<Ty>,
    pub(crate) found: Option<Ty>,
    pub(crate) gives: Option<Fact>,
    pub(crate) lam: bool,
    pub(crate) arrow: bool,
    pub(crate) goal: Goal,
    pub(crate) from: Vec<Origin<'s>>,
    pub(crate) last: Option<usize>,
    pub(crate) steps: bool,
    pub(crate) told: Option<guards::Told<'s>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    Loop,
    Switch,
    Block,
}

pub(crate) struct LoopFlow {
    pub(crate) breaks: Flow,
    pub(crate) continues: Flow,
    pub(crate) body: Body,
    pub(crate) at: u32,
}

impl LoopFlow {
    pub(crate) fn new(body: Body, at: u32) -> Self {
        LoopFlow {
            breaks: Flow::default(),
            continues: Flow::default(),
            body,
            at,
        }
    }
}

pub(crate) struct Closure {
    pub(crate) start: u32,
    pub(crate) bare: bool,
    pub(crate) way: ir::Way,
    pub(crate) caps: Vec<ir::Capture>,
    pub(crate) named: Option<Span>,
    pub(crate) why: Option<Span>,
}

pub(crate) struct Frame<'s> {
    pub(crate) locals: Vec<ir::Local>,
    pub(crate) lams: Vec<Rc<Lam>>,
    pub(crate) fns: Vec<LocalFn<'s>>,
    pub(crate) made: Vec<MadeLocal>,
    pub(crate) read_here: Vec<read_here::ReadHere>,
    pub(crate) names: HashMap<SymbolId, Name>,
    pub(crate) this: Option<LocalId>,
    pub(crate) class: Option<usize>,
    pub(crate) ctor: bool,
    pub(crate) value_of: Option<(u32, &'s str)>,
    pub(crate) runs_whole: Vec<&'s str>,
    pub(crate) constant: bool,
    pub(crate) bare: bool,
    pub(crate) asy: bool,
    pub(crate) inline: usize,
    pub(crate) flow: Flow,
    pub(crate) thrown: Vec<Flow>,
    pub(crate) touched: Vec<LocalId>,
    pub(crate) before: Option<inherit::Before<'s>>,
    pub(crate) returns: Vec<Returns<'s>>,
    pub(crate) loops: Vec<LoopFlow>,
    pub(crate) labels: Vec<(&'s str, u32)>,
    pub(crate) left: HashSet<ir::PartId>,
    pub(crate) closure: Option<Closure>,
    pub(crate) sets: Vec<LocalId>,
    pub(crate) lets: Vec<(LocalId, u32)>,
    pub(crate) declared: Vec<(LocalId, u32)>,
    pub(crate) cuts: Vec<Cut<'s>>,
    pub(crate) chains: HashMap<Span, Learned<'s>>,
}

impl Frame<'_> {
    pub(crate) fn new() -> Self {
        Frame {
            locals: vec![],
            lams: vec![],
            fns: vec![],
            made: vec![],
            read_here: vec![],
            names: HashMap::new(),
            this: None,
            class: None,
            ctor: false,
            value_of: None,
            runs_whole: vec![],
            constant: false,
            bare: false,
            asy: false,
            inline: 0,
            flow: Flow::start(),
            thrown: vec![],
            touched: vec![],
            before: None,
            returns: vec![],
            loops: vec![],
            labels: vec![],
            left: HashSet::new(),
            closure: None,
            sets: vec![],
            lets: vec![],
            declared: vec![],
            cuts: vec![],
            chains: HashMap::new(),
        }
    }
}

pub(crate) struct Check<'s> {
    pub(crate) src: &'s str,
    pub(crate) alloc: &'s Allocator,
    pub(crate) scoping: &'s Scoping,
    pub(crate) moved: HashSet<u32>,
    pub(crate) sharing: &'s Sharing,
    pub(crate) entry_from: u32,
    pub(crate) spelling: &'s Spelling,
    pub(crate) library_from: u32,
    pub(crate) world: Option<&'s World>,
    pub(crate) t: Types,
    pub(crate) this_type: Option<Ty>,
    pub(crate) diags: Vec<CompileError>,
    doubts: Vec<echoes::Doubt>,
    pub(crate) failed: usize,
    pub(crate) spaces: HashSet<&'s str>,
    pub(crate) aliases: HashMap<&'s str, Alias<'s>>,
    pub(crate) alias_depth: usize,
    pub(crate) bodies: HashMap<usize, objects::Body<'s>>,
    pub(crate) cases: HashMap<usize, (&'s str, &'s TSType<'s>)>,
    pub(crate) extending: Vec<usize>,
    pub(crate) filling: Vec<objects::Filling<'s>>,
    pub(crate) unsettled: BTreeMap<usize, objects::Unsettled>,
    pub(crate) variants: HashSet<usize>,
    pub(crate) filled: bool,
    pub(crate) asks: Vec<Ask<'s>>,
    pub(crate) asks_wait: bool,
    pub(crate) for_all: Option<(&'s str, Vec<Ty>)>,
    pub(crate) inline_structs: objects::Names,
    pub(crate) inline_unions: objects::Names,
    pub(crate) union_parts: Vec<(usize, Vec<Ty>)>,
    pub(crate) fns: HashMap<&'s str, FuncId>,
    pub(crate) fn_from: HashMap<&'s str, Option<u32>>,
    tops: computed::Tops<'s>,
    pub(crate) fns_known: bool,
    pub(crate) sigs: Vec<Rc<FnSig>>,
    pub(crate) fills: Fills<'s>,
    pub(crate) guards: HashMap<FuncId, guards::Guard>,
    pub(crate) host_fns: HashMap<&'s str, HostId>,
    pub(crate) hosts: Vec<ir::Host>,
    pub(crate) gcx: GenCx<'s>,
    pub(crate) rigid: bool,
    pub(crate) gtypes: HashMap<&'s str, GenDecl<'s>>,
    pub(crate) gfns: HashMap<&'s str, GenFn<'s>>,
    pub(crate) ty_insts: HashMap<(&'s str, Vec<Ty>), Ty>,
    pub(crate) inst_args: HashMap<Ty, (&'s str, Vec<Ty>)>,
    pub(crate) local_gens: Vec<LocalGen<'s>>,
    pub(crate) calling_itself: Vec<(usize, Vec<Ty>)>,
    pub(crate) fn_insts: HashMap<(&'s str, Vec<Ty>), ir::Target>,
    pub(crate) pending: Vec<generic::Pending<'s>>,
    pub(crate) ready: bool,
    pub(crate) made: Vec<undo::Made<'s>>,
    pub(crate) jobs: Vec<decl::Job<'s>>,
    pub(crate) open: HashMap<FuncId, usize>,
    pub(crate) open_methods: HashMap<FuncId, (usize, usize)>,
    pub(crate) through: Vec<Through>,
    pub(crate) late: Vec<Late>,
    pub(crate) together: Option<Together>,
    pub(crate) passes: HashSet<FuncId>,
    pub(crate) stands: HashMap<FuncId, Stands>,
    leaving: values::Leaving,
    pub(crate) beginners: HashMap<Begins, FuncId>,
    pub(crate) needs: Vec<FuncId>,
    readers: lends::Readers,
    held: HashMap<SymbolId, read_here::Held<'s>>,
    pub(crate) typing: Option<usize>,
    pub(crate) field_values: HashMap<(usize, &'s str), &'s Expression<'s>>,
    pub(crate) read_from: HashMap<Span, &'s Expression<'s>>,
    pub(crate) trials: usize,
    pub(crate) asking: bool,
    pub(crate) templates: HashMap<Span, bool>,
    pub(crate) shared_now: Vec<Vec<usize>>,
    pub(crate) gives: HashMap<FuncId, Fact>,
    pub(crate) done: Vec<Option<ir::Func>>,
    pub(crate) named: HashMap<(ir::Target, usize), FuncId>,
    pub(crate) consts: Vec<Option<ConstDef<'s>>>,
    pub(crate) const_names: HashMap<&'s str, usize>,
    pub(crate) restated: HashMap<(usize, Ty), usize>,
    pub(crate) const_decls: HashMap<&'s str, &'s VariableDeclarator<'s>>,
    pub(crate) defining: Vec<&'s VariableDeclarator<'s>>,
    pub(crate) in_const: bool,
    pub(crate) getters: HashSet<Span>,
    pub(crate) assumed_there: HashSet<Span>,
    pub(crate) flats: HashMap<Span, flats::Flat>,
    pub(crate) numbers: Vec<((u32, u32), Num)>,
    pub(crate) texts: BTreeMap<(u32, u32), TextAt>,
    pub(crate) origins: Vec<Option<Origin<'s>>>,
    pub(crate) wide: HashSet<Span>,
    pub(crate) widened: Vec<Span>,
    pub(crate) again: bool,
    pub(crate) widenings: Widenings,
    pub(crate) counts_in: Vec<Span>,
    pub(crate) slot: Option<(Span, bool)>,
    pub(crate) places: Option<(Span, Vec<bool>)>,
    pub(crate) heads: HashMap<(usize, u32), Flow>,
    pub(crate) refused_loops: HashSet<(usize, u32)>,
    pub(crate) frames: Vec<Frame<'s>>,
    pub(crate) patterns: regex::Patterns<'s>,
}

pub(crate) struct Checked {
    pub(crate) types: Types,
    pub(crate) hosts: Vec<ir::Host>,
    pub(crate) funcs: Vec<Option<ir::Func>>,
    pub(crate) exports: Vec<ir::Export>,
    pub(crate) named: Vec<WorldType>,
    pub(crate) spaces: HashSet<String>,
    pub(crate) numbers: BTreeMap<(u32, u32), Num>,
    pub(crate) texts: BTreeMap<(u32, u32), TextAt>,
    pub(crate) widenings: Widenings,
    pub(crate) regexes: Vec<Regex>,
    pub(crate) together: Option<Together>,
    pub(crate) passes: HashSet<ir::FuncId>,
    pub(crate) stands: HashMap<ir::FuncId, ir::Stands>,
    pub(crate) starts: HashMap<ir::FuncId, u32>,
    pub(crate) changes_at: HashMap<ir::FuncId, u32>,
    pub(crate) doubtful: HashSet<ir::FuncId>,
    pub(crate) comes: Comes,
}

pub(crate) struct Input<'s> {
    pub(crate) src: &'s str,
    pub(crate) alloc: &'s Allocator,
    pub(crate) scoping: &'s Scoping,
    pub(crate) sharing: &'s Sharing,
    pub(crate) entry_from: u32,
    pub(crate) spelling: &'s Spelling,
    pub(crate) library_from: u32,
    pub(crate) world: Option<&'s World>,
}

pub(crate) fn check<'s>(
    p: &'s Program<'s>,
    input: &Input<'s>,
) -> Result<Checked, Vec<CompileError>> {
    let faults = Check::faults_for_every_type(p, input);
    let (mut wide, mut refused) = (HashSet::new(), lends::Refused::new());
    loop {
        let mut cx = Check::new(input, wide, refused);
        let exports = cx.program(p);
        if !cx.again {
            faults.join(&mut cx.diags);
            return cx.checked(exports);
        }
        (wide, refused) = (cx.wide, cx.readers.refused());
    }
}

impl<'s> Check<'s> {
    fn new(input: &Input<'s>, wide: HashSet<Span>, refused: lends::Refused) -> Check<'s> {
        Check {
            src: input.src,
            alloc: input.alloc,
            scoping: input.scoping,
            moved: HashSet::new(),
            sharing: input.sharing,
            entry_from: input.entry_from,
            spelling: input.spelling,
            library_from: input.library_from,
            world: input.world,
            t: Types::start(),
            diags: vec![],
            doubts: vec![],
            failed: 0,
            spaces: HashSet::new(),
            aliases: HashMap::new(),
            alias_depth: 0,
            bodies: HashMap::new(),
            cases: HashMap::new(),
            filling: vec![],
            extending: vec![],
            unsettled: BTreeMap::new(),
            variants: HashSet::new(),
            filled: false,
            asks: vec![],
            asks_wait: false,
            for_all: None,
            inline_structs: objects::Names::default(),
            inline_unions: objects::Names::default(),
            union_parts: vec![],
            fns: HashMap::new(),
            fn_from: HashMap::new(),
            tops: computed::Tops::default(),
            fns_known: false,
            sigs: vec![],
            fills: Fills::default(),
            guards: HashMap::new(),
            host_fns: HashMap::new(),
            hosts: vec![],
            gcx: GenCx::default(),
            rigid: false,
            gtypes: HashMap::new(),
            gfns: HashMap::new(),
            ty_insts: HashMap::new(),
            inst_args: HashMap::new(),
            local_gens: vec![],
            calling_itself: vec![],
            fn_insts: HashMap::new(),
            pending: vec![],
            ready: false,
            made: vec![],
            jobs: vec![],
            this_type: None,
            open: HashMap::new(),
            open_methods: HashMap::new(),
            through: vec![],
            late: vec![],
            together: None,
            passes: HashSet::new(),
            stands: HashMap::new(),
            leaving: values::Leaving::default(),
            beginners: HashMap::new(),
            needs: vec![],
            readers: lends::Readers::new(refused),
            held: HashMap::new(),
            typing: None,
            field_values: HashMap::new(),
            read_from: HashMap::new(),
            trials: 0,
            asking: false,
            templates: HashMap::new(),
            shared_now: vec![],
            gives: HashMap::new(),
            done: vec![],
            named: HashMap::new(),
            consts: vec![],
            const_names: HashMap::new(),
            restated: HashMap::new(),
            getters: HashSet::new(),
            assumed_there: HashSet::new(),
            flats: HashMap::new(),
            const_decls: HashMap::new(),
            defining: vec![],
            in_const: false,
            numbers: vec![],
            texts: BTreeMap::new(),
            origins: vec![None; input.scoping.symbols_len()],
            wide,
            widened: vec![],
            again: false,
            widenings: Widenings::new(),
            counts_in: vec![],
            slot: None,
            places: None,
            heads: HashMap::new(),
            refused_loops: HashSet::new(),
            frames: vec![],
            patterns: regex::Patterns::default(),
        }
    }

    fn checked(mut self, exports: Vec<ir::Export>) -> Result<Checked, Vec<CompileError>> {
        if !self.diags.is_empty() {
            self.drop_echoes();
            return Err(self.diags);
        }
        let comes = self.comes();
        if !self.diags.is_empty() {
            return Err(self.diags);
        }
        let doubtful = self.made_for_readers();
        let mut out = Checked {
            doubtful,
            comes,
            starts: self.starts(),
            types: self.t.clone(),
            hosts: std::mem::take(&mut self.hosts),
            funcs: std::mem::take(&mut self.done),
            exports,
            named: vec![],
            spaces: self
                .spaces
                .iter()
                .copied()
                .chain(GIVEN)
                .map(unsealed)
                .collect(),
            numbers: std::mem::take(&mut self.numbers).into_iter().collect(),
            texts: std::mem::take(&mut self.texts),
            widenings: std::mem::take(&mut self.widenings),
            regexes: std::mem::take(&mut self.patterns.all),
            together: self.together,
            passes: std::mem::take(&mut self.passes),
            stands: std::mem::take(&mut self.stands),
            changes_at: std::mem::take(&mut self.leaving.changes_at),
        };
        out.named = named::name_types(self, &out).map_err(|e| vec![e])?;
        Ok(out)
    }

    fn comes(&mut self) -> Comes {
        let Some(mut flows) = Flows::of(&self.t, || {
            let own = |f: &ir::Func| f.span;
            self.done.iter().map(|f| f.as_ref().map(own)).collect()
        }) else {
            return Comes::new();
        };
        for f in self.done.iter().flatten() {
            each_expr(f, |x| flows.note(x));
        }
        match flows.settled() {
            Ok(comes) => comes,
            Err(doubled) => {
                for d in &doubled {
                    self.doubled(d);
                }
                Comes::new()
            }
        }
    }

    pub(crate) fn text(&self, span: Span) -> &'s str {
        &self.src[span.start as usize..span.end as usize]
    }

    pub(crate) fn name(&self, t: &Ty) -> String {
        self.t.name(t)
    }

    pub(crate) fn tell(&mut self, f: Fail) {
        self.failed += 1;
        let e = match f {
            Fail::Told => return,
            Fail::Computed(span) => computed::asked_early(span),
            Fail::At(e) => *e,
        };
        let e = self.labelled(e);
        let again = self
            .diags
            .iter()
            .any(|d| d.col == e.col && d.rule == e.rule && d.msg == e.msg);
        if !again {
            self.diags.push(e);
        }
    }

    pub(crate) fn told<T>(&mut self, r: C<T>) -> Option<T> {
        match r {
            Ok(t) => Some(t),
            Err(f) => {
                self.tell(f);
                None
            }
        }
    }

    pub(crate) fn f(&mut self) -> &mut Frame<'s> {
        self.frames.last_mut().expect("a function is being checked")
    }

    pub(crate) fn fr(&self) -> &Frame<'s> {
        self.frames.last().expect("a function is being checked")
    }

    pub(crate) fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.scoping.get_reference(id.reference_id()).symbol_id()
    }

    pub(crate) fn new_local(&mut self, ty: Ty) -> LocalId {
        let f = self.f();
        f.locals.push(ir::Local { ty, cell: false });
        f.locals.len() - 1
    }

    pub(crate) fn qualify(&self, space: &str, name: &str) -> &'s str {
        self.alloc.alloc_str(&format!("{space}.{name}"))
    }

    pub(crate) fn at(&self, at: Span, from: u32) -> String {
        self.texts().at(at, from)
    }

    pub(crate) fn line(&self, at: Span, from: u32) -> String {
        self.texts().line(at, from)
    }

    fn texts(&self) -> Texts<'s> {
        Texts {
            src: self.src,
            entry_from: self.entry_from,
            spelling: self.spelling,
        }
    }

    pub(crate) fn note_num(&mut self, span: Span, t: &Ty) {
        if let Some(n) = t.num().filter(|n| *n != Num::I64) {
            self.numbers.push(((span.start, span.end), n));
        }
    }
}
