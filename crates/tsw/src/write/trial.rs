use std::collections::{HashMap, HashSet};

use oxc_span::Span;
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I};
use wasmi::{
    Caller, Config, Engine, Error, Extern, ExternType, Func as WFunc, Instance, Memory, Module,
    Store, StoreLimits, StoreLimitsBuilder, TrapCode, Val,
};

use crate::check::computed::NO_HOST;
use crate::check::{Checked, Together};
use crate::compiler::rule_error;
use crate::files::{Texts, unsealed};
use crate::ir::{Export, Func, FuncId, Shape};
use crate::layout::ma;
use crate::sites::{
    BUDGET_GLOBAL, SITE_GLOBAL, THROWN_GLOBAL, Thrown, TrapKind, site_kind, thrown,
};
use crate::types::Ty;
use crate::{CompileError, R};

use super::fixed::Fixed;
use super::ran::{Ran, Reading, Unheld, functions_in};
use super::shape::Sig;
use super::{Out, reach};

const ABOVE: &str = "constants-above";
const FINISH: &str = "constants-that-finish";
const STAY: &str = "constants-that-stay";
const MOST_ROUNDS: i64 = 10_000_000;
const MOST_STEPS: u64 = 1_000_000_000;
const MOST_MEMORY: usize = 256 << 20;
const MOST_CALLS: usize = 10_000;
const MOST_STACK: usize = 16 << 20;
const LIBRARY_FIRST: u32 = u32::MAX;

pub(crate) struct Trial<'c> {
    now: u32,
    slots: HashMap<FuncId, u32>,
    order: Vec<FuncId>,
    placed: HashMap<u32, Fixed>,
    starts: &'c HashMap<FuncId, u32>,
}

type Fixeds = HashMap<FuncId, Fixed>;

enum Stop {
    Host(String),
    Early(u32),
    Thrown(Thrown),
    At(u32),
    Long,
    Deep,
    Other(String),
}

struct State {
    limits: StoreLimits,
    asked: Option<String>,
}

struct Run {
    store: Store<State>,
    instance: Instance,
    memory: Memory,
    now: usize,
}

fn internal(e: &dyn std::fmt::Display) -> CompileError {
    CompileError {
        msg: format!("internal: working out the constants: {e}"),
        ..CompileError::default()
    }
}

fn maker(f: FuncId) -> String {
    format!("$make{f}")
}

fn asked_for(module: &str, name: &str) -> String {
    let name = name.strip_prefix("[method]").unwrap_or(name);
    if module == "host" {
        name.to_owned()
    } else {
        format!("{module}.{name}")
    }
}

impl Run {
    fn new(wasm: &[u8], now: u32) -> Result<Run, Error> {
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .set_max_stack_height(MOST_STACK)
            .set_max_recursion_depth(MOST_CALLS);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, wasm)?;
        let state = State {
            limits: StoreLimitsBuilder::new().memory_size(MOST_MEMORY).build(),
            asked: None,
        };
        let mut store = Store::new(&engine, state);
        store.limiter(|s| &mut s.limits);
        store.set_fuel(MOST_STEPS)?;
        let mut given = vec![];
        for i in module.imports() {
            let ExternType::Func(ty) = i.ty() else {
                return Err(Error::new("an import that is no function"));
            };
            let name = asked_for(i.module(), i.name());
            let refuse = move |mut c: Caller<'_, State>, _: &[Val], _: &mut [Val]| {
                c.data_mut().asked = Some(name.clone());
                Err(Error::new("a call of the host"))
            };
            given.push(Extern::Func(WFunc::new(&mut store, ty.clone(), refuse)));
        }
        let instance = Instance::new(&mut store, &module, &given)?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| Error::new("no memory"))?;
        let budget = instance
            .get_global(&store, BUDGET_GLOBAL)
            .ok_or_else(|| Error::new("no budget"))?;
        budget
            .set(&mut store, Val::I64(MOST_ROUNDS))
            .map_err(|e| Error::new(e.to_string()))?;
        Ok(Run {
            store,
            instance,
            memory,
            now: now as usize,
        })
    }

    fn global(&self, name: &str) -> u32 {
        let global = self.instance.get_global(&self.store, name);
        match global.map(|g| g.get(&self.store)) {
            Some(Val::I32(v)) => v.cast_unsigned(),
            _ => 0,
        }
    }

    fn data(&self) -> &[u8] {
        self.memory.data(&self.store)
    }

    fn make(&mut self, f: FuncId, now: u32) -> Result<(), Stop> {
        self.memory.data_mut(&mut self.store)[self.now..][..4].copy_from_slice(&now.to_le_bytes());
        let made = self.instance.get_func(&self.store, &maker(f));
        let made = made.ok_or_else(|| Stop::Other("a constant is not written".to_owned()))?;
        let done = made.call(&mut self.store, &[], &mut []);
        done.map_err(|e| self.stop(&e))
    }

    fn stop(&mut self, e: &Error) -> Stop {
        if let Some(name) = self.store.data_mut().asked.take() {
            return Stop::Host(name);
        }
        match e.as_trap_code() {
            Some(TrapCode::OutOfFuel) => return Stop::Long,
            Some(TrapCode::StackOverflow) => return Stop::Deep,
            Some(_) => {}
            None => return Stop::Other(e.to_string()),
        }
        let data = self.data();
        let early: [u8; 4] = data[self.now + 4..][..4].try_into().expect("four bytes");
        let early = u32::from_le_bytes(early);
        if early != 0 {
            return Stop::Early(early - 1);
        }
        let error = thrown(data, self.global(THROWN_GLOBAL));
        match error.filter(|_| self.global(THROWN_GLOBAL) != 0) {
            Some(error) => Stop::Thrown(error),
            None => Stop::At(self.global(SITE_GLOBAL)),
        }
    }
}

struct Told<'o, 'c> {
    checked: &'c Checked,
    out: &'o Out<'c>,
    at: &'o Texts<'o>,
}

impl Told<'_, '_> {
    fn placed(&self, site: u32, on: Span) -> String {
        match self.out.sites.span(site) {
            Some(span) if span.start < self.out.library && !span.is_empty() => {
                format!(", at {}", self.at.at(span, on.start))
            }
            _ => String::new(),
        }
    }

    fn stopped(&self, f: FuncId, stop: Stop, site: u32) -> CompileError {
        let func = self.out.func(f);
        let (span, name) = (func.span, unsealed(&func.name));
        let place = |site| self.placed(site, span);
        let begun = format!("`{name}` is worked out while the program compiles, and");
        let here = place(site);
        let (rule, msg) = match stop {
            Stop::Host(asked) => (
                NO_HOST,
                format!(
                    "{begun} this asks the host for `{asked}`{here}: ask for it inside a function"
                ),
            ),
            Stop::Early(start) => (ABOVE, self.early(&name, span, start)),
            Stop::Thrown(e) => {
                let words = match (e.name.as_str(), e.message.as_str()) {
                    (name, "") => name.to_owned(),
                    (name, message) => format!("{name}: {message}"),
                };
                let here = place(e.site);
                (
                    FINISH,
                    format!("{begun} this throws an error{here}: {words}"),
                )
            }
            Stop::At(site) => match site_kind(site) {
                Some(TrapKind::Budget) => (FINISH, long(&begun, &here)),
                Some(TrapKind::Memory) => (
                    FINISH,
                    format!(
                        "{begun} this takes more than 256 MiB of memory: work it out inside a function"
                    ),
                ),
                kind => {
                    let kind = kind.unwrap_or(TrapKind::Stop).message();
                    (FINISH, format!("{begun} this stops{here}: {kind}"))
                }
            },
            Stop::Long => (FINISH, long(&begun, &here)),
            Stop::Deep => (
                FINISH,
                format!("{begun} its calls nest more than 10,000 deep{here}"),
            ),
            Stop::Other(e) => return internal(&e),
        };
        rule_error(span, rule, msg)
    }

    fn early(&self, name: &str, on: Span, start: u32) -> String {
        if start == on.start {
            return format!("`{name}` needs its own value to be worked out");
        }
        let place = self.at.at(Span::empty(start), on.start);
        format!(
            "`{name}` is worked out where it stands, and this uses what is declared further down, at {place}: move `{name}` below it"
        )
    }

    fn unheld(&self, f: FuncId, why: Unheld) -> CompileError {
        let func = self.out.func(f);
        let name = unsealed(&func.name);
        let (rule, msg) = match why {
            Unheld::TooBig => (
                FINISH,
                format!(
                    "the value of `{name}` takes more than 4 MiB, which the module would carry: make it inside a function"
                ),
            ),
            Unheld::Generator => (
                STAY,
                format!(
                    "`{name}` holds a generator, which changes with every value it gives, and a constant never changes: make a list of its values, `[...values]`, or call the `function*` where the values are needed"
                ),
            ),
            Unheld::Walk => (
                STAY,
                format!(
                    "`{name}` holds a walk over values, which changes with every step, and a constant never changes: make a list of them, `[...values]`"
                ),
            ),
            Unheld::Changing(g) => {
                let at = self.checked.changes_at.get(&g).copied();
                let at = at.unwrap_or(self.out.func(g).span.start);
                let at = self.at.at(Span::empty(at), func.span.start);
                (
                    STAY,
                    format!(
                        "`{name}` holds a function that may change what it keeps, or hands it out to be changed, at {at}, and a constant never changes: call `{}` inside a function, where the value is used, or let the function only read what it keeps",
                        self.made_by(func),
                    ),
                )
            }
            Unheld::Untyped(st) => {
                let class = unsealed(&self.out.t.structs[st].name);
                (
                    STAY,
                    format!(
                        "`{name}` holds an object of the class `{class}` as an `unknown`, and a test would give it back as one that may change, but a constant never changes: write its type, `{class}`, or make its fields `readonly`"
                    ),
                )
            }
        };
        rule_error(func.span, rule, msg)
    }

    fn made_by(&self, func: &Func) -> String {
        let text = &self.at.src[func.span.start as usize..func.span.end as usize];
        let made = text.split_once('=').map_or(text, |(_, made)| made).trim();
        let short = made.lines().count() == 1 && made.chars().count() <= 40;
        if short {
            made.to_owned()
        } else {
            "...".to_owned()
        }
    }
}

fn long(begun: &str, here: &str) -> String {
    format!("{begun} this takes too long{here}: work it out inside a function, or write its value")
}

struct Away {
    funcs: Vec<(FuncId, Func)>,
    exports: Vec<Export>,
}

impl Away {
    fn take(checked: &mut Checked, keep: &HashSet<FuncId>) -> Away {
        let funcs = checked.funcs.iter_mut().enumerate();
        let funcs = funcs.filter(|(f, _)| !keep.contains(f));
        Away {
            funcs: funcs
                .filter_map(|(f, func)| Some((f, func.take()?)))
                .collect(),
            exports: std::mem::take(&mut checked.exports),
        }
    }

    fn back(self, checked: &mut Checked) {
        for (f, func) in self.funcs {
            checked.funcs[f] = Some(func);
        }
        checked.exports = self.exports;
    }
}

fn always(checked: &Checked) -> Vec<FuncId> {
    let wires = checked.types.wires.values();
    let mut out: Vec<FuncId> = wires.flat_map(|w| [w.out, w.into]).collect();
    out.extend(checked.together.iter().flat_map(Together::written));
    out
}

pub(crate) fn work_out(
    checked: &mut Checked,
    fixed: Fixeds,
    left: &[FuncId],
    (library, at): (u32, &Texts<'_>),
) -> R<(Fixeds, Ran)> {
    let mut from = always(checked);
    from.extend(left);
    let calls = reach::calls(checked);
    let needed = reach::reached(&calls, from);
    let away = Away::take(checked, &needed);
    let worked = run(checked, fixed, left, (library, at));
    away.back(checked);
    let (fixed, ran) = worked?;
    for f in left {
        if let Some(func) = &mut checked.funcs[*f] {
            func.body = vec![];
        }
    }
    drop_made(checked, &needed, (&fixed, &ran), left);
    Ok((fixed, ran))
}

fn drop_made(
    checked: &mut Checked,
    needed: &HashSet<FuncId>,
    (fixed, ran): (&Fixeds, &Ran),
    left: &[FuncId],
) {
    let mut from = always(checked);
    from.extend(ran.functions());
    for f in left {
        functions_in(&fixed[f], &mut from);
    }
    from.extend(checked.exports.iter().map(|e| e.func));
    from.extend((0..checked.funcs.len()).filter(|f| !needed.contains(f)));
    let used = reach::reached(&reach::calls(checked), from);
    for f in needed.difference(&used) {
        checked.funcs[*f] = None;
    }
}

fn run(
    checked: &Checked,
    fixed: Fixeds,
    left: &[FuncId],
    (library, at): (u32, &Texts<'_>),
) -> R<(Fixeds, Ran)> {
    let (mut out, _) = Out::new(checked, library, false);
    out.fixed = fixed;
    out.constants = left.iter().copied().collect();
    let now = out.begin_trial(left, &checked.starts);
    out.used_library();
    let wasm = out.program(checked)?;
    let mut run = Run::new(&wasm, now).map_err(|e| internal(&e))?;
    let told = Told {
        checked,
        out: &out,
        at,
    };
    for f in left {
        let start = out.func(*f).span.start;
        let now = if start < library {
            start
        } else {
            LIBRARY_FIRST
        };
        if let Err(stop) = run.make(*f, now) {
            return Err(told.stopped(*f, stop, run.global(SITE_GLOBAL)));
        }
    }
    let heap = run.global("__heap_base");
    let mut reading = Reading::new((checked, &out), run.data(), heap);
    let mut made = vec![];
    for f in left {
        let slot = out.trial.as_ref().expect("this is the trial").slots[f];
        let v = reading.whole(&out.func(*f).ret, slot);
        made.push((*f, v.map_err(|why| told.unheld(*f, why))?));
    }
    let ran = Ran::of(std::mem::take(&mut reading.blocks));
    let mut fixed = std::mem::take(&mut out.fixed);
    fixed.extend(made);
    Ok((fixed, ran))
}

impl<'c> Out<'c> {
    fn begin_trial(&mut self, left: &[FuncId], starts: &'c HashMap<FuncId, u32>) -> u32 {
        let now = self.room(8 + 16 * left.len());
        let slots = (now as u32 + 8..).step_by(16);
        self.trial = Some(Trial {
            now: now as u32,
            slots: left.iter().copied().zip(slots).collect(),
            order: left.to_vec(),
            placed: HashMap::new(),
            starts,
        });
        now as u32
    }

    pub(crate) fn placed(&mut self, v: &Fixed, at: u64) {
        let Some(trial) = &mut self.trial else {
            return;
        };
        if let Fixed::Object(..)
        | Fixed::Box(..)
        | Fixed::List(_)
        | Fixed::Regex(..)
        | Fixed::Function(_) = v
        {
            trial.placed.insert(at as u32, v.clone());
        }
    }

    pub(crate) fn placed_at(&self, at: u32) -> Option<&Fixed> {
        self.trial.as_ref()?.placed.get(&at)
    }

    pub(crate) fn read_after(&mut self, f: FuncId) {
        let func = self.func(f);
        if matches!(func.shape, Shape::Constant) {
            self.made_before(func.span.start);
        }
    }

    pub(crate) fn runs_after(&mut self, f: FuncId) {
        if matches!(self.func(f).shape, Shape::Constant) {
            return;
        }
        if let Some(start) = self.trial.as_ref().and_then(|t| t.starts.get(&f)) {
            self.made_before(*start);
        }
    }

    fn made_before(&mut self, start: u32) {
        let Some(trial) = self.trial.as_ref().filter(|_| start < self.library) else {
            return;
        };
        let now = trial.now;
        self.e(I::I32Const(start.cast_signed()));
        self.e(I::I32Const(0));
        self.e(I::I32Load(ma(now, 2)));
        self.e(I::I32GeU);
        self.e(I::If(BlockType::Empty));
        self.e(I::I32Const(0));
        self.e(I::I32Const(start.cast_signed() + 1));
        self.e(I::I32Store(ma(now + 4, 2)));
        self.code.push(I::Unreachable);
        self.e(I::End);
    }

    pub(crate) fn read_made(&mut self, f: FuncId) -> bool {
        let slot = self.trial.as_ref().and_then(|t| t.slots.get(&f));
        let Some(slot) = slot.copied() else {
            return false;
        };
        self.e(I::I32Const(0));
        self.load(&self.func(f).ret, slot);
        true
    }

    pub(crate) fn makers(&mut self) -> Vec<(String, Sig, WFunction)> {
        let all = self
            .trial
            .as_ref()
            .map_or_else(Vec::new, |t| t.order.clone());
        let make = |f| {
            let (sig, body) = self.make(f);
            (maker(f), sig, body)
        };
        all.into_iter().map(make).collect()
    }

    fn make(&mut self, f: FuncId) -> (Sig, WFunction) {
        let slot = self.trial.as_ref().expect("this is the trial").slots[&f];
        let func = self.func(f);
        self.begin_fn(&Ty::Void);
        self.n_params = 0;
        self.cur_span = func.span;
        self.e(I::I32Const(0));
        self.e(I::Call(self.fn_at[f].idx));
        self.raised_out(self.throws.func(f));
        self.store(&func.ret, slot);
        ((vec![], vec![]), self.end_fn())
    }
}
