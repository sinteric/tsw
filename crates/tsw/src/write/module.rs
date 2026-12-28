use std::borrow::Cow;

use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, DataSection, ElementSection, Elements, EntityType,
    ExportKind, ExportSection, Function as WFunction, FunctionSection, GlobalSection, GlobalType,
    ImportSection, Instruction as I, MemorySection, MemoryType, Module, RefType, TableSection,
    TableType, TypeSection, ValType,
};

use oxc_span::Span;

use super::Out;
use super::fncalls::HOST_FN;
use super::stmt::element;
use crate::layout::{
    ENV_TID, F_BLOB, F_COMPACT, F_FWD, F_GC, F_GIVE, F_HOLD, F_NEW_ERROR, F_PACK, F_REALLOC,
    F_RELF, F_RESET, F_THAW, F_UNPACK, G_BUDGET, G_DEPTH, G_HEAP, G_HEAP_BASE, G_HELD_LO, G_INBOX,
    G_INBOX_LEN, G_LIVE_HI, G_LIVE_LO, G_RMODE, G_SITE, G_STACK, G_THROWN, G_TO, INBOX_LEN,
    N_HELPERS, STACK_AT, THROWN_SIZE, TID_RAW, ma,
};
use crate::mixes::ANY_FN;
use crate::regex::help;
use crate::runtime::{self, helpers};
use crate::sites::{
    ANSWER_GLOBAL, BUDGET_GLOBAL, DEPTH_GLOBAL, NEW_ERROR, SITE_GLOBAL, STACK_GLOBAL, THROW,
    THROWN_GLOBAL,
};
use crate::types::Ty;
use crate::{R, casemap, chars, decops, err_rule, hash, numparse, remainder, strops, text};

const MAX_PAGES: u64 = 1 << 16;

impl Out<'_> {
    pub(crate) fn import_place(&self, name: &str) -> (String, String) {
        let (head, rest) = match name.strip_prefix("[result]") {
            Some(r) => ("[result]", r),
            None => ("", name),
        };
        if let Some((space, field)) = rest.split_once('.')
            && self.spaces.contains(space)
        {
            return (space.to_owned(), format!("{head}{field}"));
        }
        ("host".to_owned(), name.to_owned())
    }

    fn import_section(&mut self) -> ImportSection {
        let mut out = ImportSection::new();
        for i in 0..self.imports.len() {
            let (p, r) = (
                self.imports[i].params.clone(),
                self.imports[i].results.clone(),
            );
            let (m, n) = self.import_place(&self.imports[i].name);
            out.import(&m, &n, EntityType::Function(self.type_idx(p, r)));
        }
        out
    }

    pub(crate) fn finish(
        &mut self,
        mut types: Vec<(Vec<ValType>, Vec<ValType>)>,
        mut bodies: Vec<WFunction>,
        exports: Vec<(String, u32)>,
        lift_base: u32,
    ) -> R<Vec<u8>> {
        let regexes = types.len() as u32 + self.fb + N_HELPERS;
        for body in self.regex_fns() {
            types.push((vec![ValType::I32; 3], vec![ValType::I32]));
            bodies.push(body);
        }
        let imps = self.import_section();
        let mut fsec = FunctionSection::new();
        for (p, r) in helper_types() {
            let ti = self.type_idx(p, r);
            fsec.function(ti);
        }
        for (p, r) in types {
            let ti = self.type_idx(p, r);
            fsec.function(ti);
        }
        let mut tsec = TypeSection::new();
        for (p, r) in &self.types {
            tsec.ty().function(p.iter().copied(), r.iter().copied());
        }
        let mut module = Module::new();
        module.section(&tsec);
        if !imps.is_empty() {
            module.section(&imps);
        }
        module.section(&fsec);
        let n_lifts = self.n_lifts as u64 + self.woken.len() as u64;
        let has_table = n_lifts > 0 || self.calls_values || !self.call_hosts.is_empty();
        if has_table {
            let mut tab = TableSection::new();
            tab.table(TableType {
                element_type: RefType::FUNCREF,
                table64: false,
                minimum: n_lifts,
                maximum: Some(n_lifts),
                shared: false,
            });
            module.section(&tab);
        }
        let words = self.text_data();
        let cases = self.uses_case.then(|| casemap::place(&mut self.data));
        let scratch = self.uses_dec.then(|| self.area(decops::SCRATCH));
        let thrown = self.throws.used.then(|| self.area(THROWN_SIZE));
        let inbox = ((self.data.len() + 15) & !15) as i32;
        let inbox_len = if self.uses_inbox { INBOX_LEN } else { 0 };
        let heap_base = inbox + inbox_len;
        let pages = (heap_base as u64 + 16).div_ceil(1 << 16);
        if pages > MAX_PAGES {
            return err_rule(
                Span::default(),
                "program-size",
                format!(
                    "the program's text, tables and host inbox take {heap_base} bytes, more than the 4 GiB a wasm memory holds"
                ),
            );
        }
        let mut mem = MemorySection::new();
        mem.memory(MemoryType {
            minimum: pages,
            maximum: Some(MAX_PAGES),
            memory64: false,
            shared: false,
            page_size_log2: None,
        });
        module.section(&mem);
        let stack = self.call_stack.then_some(STACK_AT as i32);
        let together = self.together.is_some();
        module.section(&globals([heap_base, inbox, inbox_len], stack, together));
        let fb = self.fb;
        module.section(&export_section(
            fb,
            &exports,
            self.call_stack,
            (self.throws.used, self.together.map(|_| self.turns_at() + 1)),
        ));
        if n_lifts > 0 {
            let woken = self.woken.iter().map(|f| self.fn_at[*f].resume);
            let idx: Vec<u32> = (0..self.n_lifts)
                .map(|k| lift_base + k)
                .chain(woken)
                .collect();
            let mut el = ElementSection::new();
            el.active(
                Some(0),
                &ConstExpr::i32_const(0),
                Elements::Functions(Cow::Owned(idx)),
            );
            module.section(&el);
        }
        let areas = (scratch, thrown);
        let code = self.code_section(words.as_ref(), cases.as_ref(), areas, (regexes, &bodies));
        module.section(&code);
        let mut data = DataSection::new();
        data.active(0, &ConstExpr::i32_const(0), self.data.iter().copied());
        module.section(&data);
        Ok(module.finish())
    }

    fn also_reset(&self) -> Vec<I<'static>> {
        let mut out = vec![];
        if self.call_stack {
            out.extend([I::I32Const(0), I::GlobalSet(G_DEPTH)]);
        }
        if self.together.is_some() {
            let at = self.turns_at();
            out.extend([
                I::I32Const(0),
                I::GlobalSet(at),
                I::I64Const(0),
                I::GlobalSet(at + 1),
            ]);
        }
        out
    }

    fn area(&mut self, len: usize) -> i32 {
        let at = self.data.len().next_multiple_of(16);
        self.data.resize(at + len, 0);
        at as i32
    }

    fn code_section(
        &self,
        words: Option<&text::Words>,
        cases: Option<&casemap::Tables>,
        (scratch, thrown): (Option<i32>, Option<i32>),
        (regexes, bodies): (u32, &[WFunction]),
    ) -> CodeSection {
        let fb = self.fb;
        let scan = self.scan_fn(false);
        let rscan = self.scan_fn(true);
        let mut code = CodeSection::new();
        let hs = helpers(fb, scan, rscan, &self.also_reset());
        for f in &hs {
            code.function(f);
        }
        for f in &text::bodies(fb, words) {
            code.function(f);
        }
        for f in &runtime::string_fns(fb) {
            code.function(f);
        }
        for f in &runtime::hold_fns(fb, self.any_changes) {
            code.function(f);
        }
        for f in &strops::bodies(fb) {
            code.function(f);
        }
        for f in &casemap::bodies(fb, cases) {
            code.function(f);
        }
        code.function(&runtime::sret_fn());
        code.function(&strops::set_units());
        code.function(&runtime::size_fn());
        code.function(&runtime::units_fn());
        code.function(&runtime::thaw_fn(fb));
        for f in &decops::bodies(fb, scratch) {
            code.function(f);
        }
        for f in &numparse::bodies(fb, self.uses_numparse) {
            code.function(f);
        }
        code.function(&remainder::body());
        code.function(&self.throw_fn());
        code.function(&self.raise_fn());
        code.function(&self.note_fn(thrown));
        code.function(&self.new_error_fn());
        code.function(&self.give_fn());
        code.function(&chars::char_at(fb));
        code.function(&chars::from_code(fb));
        code.function(&hash::of_text());
        for f in &help::bodies(regexes, self.regex_slots.len() as u32) {
            code.function(f);
        }
        code.function(&self.origin_fn());
        for f in &strops::growth(fb, self.uses_append) {
            code.function(f);
        }
        for b in bodies {
            code.function(b);
        }
        code
    }

    fn text_data(&mut self) -> Option<text::Words> {
        if !self.uses_ftos {
            return None;
        }
        let nan = self.intern("NaN");
        let inf = self.intern("Infinity");
        let neg_inf = self.intern("-Infinity");
        let zero = self.intern("0");
        while !self.data.len().is_multiple_of(16) {
            self.data.push(0);
        }
        let (inv_rows, pow_rows) = text::tables();
        let inv = self.data.len() as i32;
        self.data.extend(inv_rows);
        let pow = self.data.len() as i32;
        self.data.extend(pow_rows);
        Some(text::Words {
            nan,
            inf,
            neg_inf,
            zero,
            inv,
            pow,
        })
    }

    pub(crate) fn scan_field(&self, out: &mut Vec<I<'static>>, t: &Ty, off: u32, reloc: bool) {
        let fwd = self.fb + if reloc { F_RELF } else { F_FWD };
        match t {
            Ty::Res(_) if reloc => {}
            Ty::Null(x, _) if reloc && matches!(**x, Ty::Res(_)) => {}
            Ty::Res(_) => {
                out.extend([
                    I::LocalGet(0),
                    I::I32Load(ma(off, 2)),
                    I::Call(self.keep_idx.unwrap()),
                ]);
            }
            Ty::Null(x, _) if matches!(**x, Ty::Res(_)) => {
                out.extend([
                    I::LocalGet(0),
                    I::I32Load(ma(off + 8, 2)),
                    I::If(BlockType::Empty),
                    I::LocalGet(0),
                    I::I32Load(ma(off, 2)),
                    I::Call(self.keep_idx.unwrap()),
                    I::End,
                ]);
            }
            t if self.may_be_host(t) => out.extend(self.fn_slot(0, off, reloc)),
            t if t.is_ptr() || matches!(t, Ty::Null(x, _) if x.is_ptr()) => {
                out.extend([
                    I::LocalGet(0),
                    I::LocalGet(0),
                    I::I32Load(ma(off, 2)),
                    I::Call(fwd),
                    I::I32Store(ma(off, 2)),
                ]);
            }
            _ => {}
        }
    }

    fn may_be_host(&self, t: &Ty) -> bool {
        match t {
            Ty::Fn(ANY_FN) => self.keep_idx.is_some(),
            Ty::Fn(k) | Ty::Method(k) => self.crossing.crosses(&self.t, *k),
            Ty::Null(x, _) => self.may_be_host(x),
            _ => false,
        }
    }

    fn fn_slot(&self, base: u32, off: u32, reloc: bool) -> Vec<I<'static>> {
        let fwd = self.fb + if reloc { F_RELF } else { F_FWD };
        let mut c = vec![
            I::LocalGet(base),
            I::I32Load(ma(off, 2)),
            I::LocalTee(SCRATCH),
            I::I32Const(HOST_FN),
            I::I32And,
        ];
        if reloc {
            c.extend([I::I32Eqz, I::If(BlockType::Empty)]);
        } else {
            c.extend([
                I::If(BlockType::Empty),
                I::LocalGet(SCRATCH),
                I::I32Const(2),
                I::I32ShrU,
                I::Call(self.keep_idx.unwrap()),
                I::Else,
            ]);
        }
        c.extend([
            I::LocalGet(base),
            I::LocalGet(SCRATCH),
            I::Call(fwd),
            I::I32Store(ma(off, 2)),
            I::End,
        ]);
        c
    }

    fn env_scan(&self, f: &mut WFunction, reloc: bool) {
        if self.env_ptrs.is_empty() {
            return;
        }
        let n = self.env_ptrs.len() as u32;
        for i in [
            I::LocalGet(1),
            I::I32Const(ENV_TID),
            I::I32GeS,
            I::If(BlockType::Empty),
            I::Block(BlockType::Empty),
        ] {
            f.instruction(&i);
        }
        for _ in 0..n {
            f.instruction(&I::Block(BlockType::Empty));
        }
        f.instruction(&I::LocalGet(1));
        f.instruction(&I::I32Const(ENV_TID));
        f.instruction(&I::I32Sub);
        let targets: Vec<u32> = (0..n).collect();
        f.instruction(&I::BrTable(targets.into(), n));
        for (k, ptrs) in self.env_ptrs.iter().enumerate() {
            f.instruction(&I::End);
            let mut c = vec![];
            for (off, t) in ptrs {
                self.scan_field(&mut c, t, *off, reloc);
            }
            for i in &c {
                f.instruction(i);
            }
            f.instruction(&I::Br(n - 1 - k as u32));
        }
        f.instruction(&I::End);
        f.instruction(&I::Return);
        f.instruction(&I::End);
    }

    fn struct_case(&self, i: usize, reloc: bool) -> Vec<I<'static>> {
        let mut c = vec![];
        let fs = &self.t.structs[i].fields;
        for (k, (_, t)) in fs.iter().enumerate() {
            self.scan_field(&mut c, t, self.field_off(i, k), reloc);
        }
        if !reloc && let Some(k) = self.stale_field(i) {
            c.extend([
                I::LocalGet(0),
                I::I32Const(1),
                I::I32Store(ma(self.field_off(i, k), 2)),
            ]);
        }
        c
    }

    pub(crate) fn stale_field(&self, st: usize) -> Option<usize> {
        if !self.t.structs[st].table {
            return None;
        }
        let keys = self.t.field_named(st, "keys")?;
        let key = element(&self.t.fields(st)[keys].1);
        let stale = self.t.field_named(st, "stale");
        stale.filter(|_| self.t.by_place(key))
    }

    fn array_case(&self, el: &Ty, reloc: bool) -> Vec<I<'static>> {
        let fwd = self.fb + if reloc { F_RELF } else { F_FWD };
        let sh = el.elem_shift() as i32;
        let mut c = if reloc {
            reloc_head(fwd)
        } else {
            copy_head(sh)
        };
        let per: Vec<I<'static>> = match el {
            Ty::Res(_) if reloc => vec![],
            Ty::Res(_) => vec![
                I::LocalGet(6),
                I::I32Load(ma(0, 2)),
                I::Call(self.keep_idx.unwrap()),
            ],
            Ty::Null(x, _) if matches!(**x, Ty::Res(_)) && reloc => vec![],
            Ty::Null(x, _) if matches!(**x, Ty::Res(_)) => vec![
                I::LocalGet(6),
                I::I32Load(ma(8, 2)),
                I::If(BlockType::Empty),
                I::LocalGet(6),
                I::I32Load(ma(0, 2)),
                I::Call(self.keep_idx.unwrap()),
                I::End,
            ],
            t if self.may_be_host(t) => self.fn_slot(6, 0, reloc),
            t if t.is_ptr() || matches!(t, Ty::Null(x, _) if x.is_ptr()) => vec![
                I::LocalGet(6),
                I::LocalGet(6),
                I::I32Load(ma(0, 2)),
                I::Call(fwd),
                I::I32Store(ma(0, 2)),
            ],
            _ => vec![],
        };
        if !per.is_empty() {
            c.extend([
                I::I32Const(0),
                I::LocalSet(5),
                I::Block(BlockType::Empty),
                I::Loop(BlockType::Empty),
                I::LocalGet(5),
                I::LocalGet(2),
                I::I32GeU,
                I::BrIf(1),
                I::LocalGet(3),
                I::LocalGet(5),
                I::I32Const(sh),
                I::I32Shl,
                I::I32Add,
                I::LocalSet(6),
            ]);
            c.extend(per);
            c.extend([
                I::LocalGet(5),
                I::I32Const(1),
                I::I32Add,
                I::LocalSet(5),
                I::Br(0),
                I::End,
                I::End,
            ]);
        }
        if !reloc {
            c.push(I::End);
        }
        c
    }

    pub(crate) fn scan_fn(&self, reloc: bool) -> WFunction {
        let total = 1 + self.tids.len();
        let mut cases: Vec<Vec<I<'static>>> = vec![vec![]];
        for t in &self.tids {
            cases.push(match t {
                Ty::Struct(i, _) => self.struct_case(*i, reloc),
                Ty::Array(el, ..) => self.array_case(el, reloc),
                _ => unreachable!(),
            });
        }
        assert_eq!(cases.len(), total, "one scan case per heap type");
        let mut f = WFunction::new([(SCRATCH - 1, ValType::I32)]);
        self.env_scan(&mut f, reloc);
        let t = total as u32;
        f.instruction(&I::Block(BlockType::Empty));
        for _ in 0..t {
            f.instruction(&I::Block(BlockType::Empty));
        }
        f.instruction(&I::LocalGet(1));
        let targets: Vec<u32> = (0..t).collect();
        f.instruction(&I::BrTable(targets.into(), t));
        for (k, c) in cases.iter().enumerate() {
            f.instruction(&I::End);
            for i in c {
                f.instruction(i);
            }
            f.instruction(&I::Br(t - 1 - k as u32));
        }
        f.instruction(&I::End);
        f.instruction(&I::End);
        f
    }
}

const SCRATCH: u32 = 7;

fn helper_types() -> Vec<(Vec<ValType>, Vec<ValType>)> {
    vec![
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32, ValType::I64], vec![]),
        (vec![], vec![]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I64]),
        (vec![ValType::I64, ValType::I32], vec![ValType::I32]),
        (vec![ValType::F64, ValType::I32], vec![ValType::I32]),
        (
            vec![ValType::I64, ValType::I32, ValType::I32],
            vec![ValType::I64],
        ),
        (vec![ValType::I64, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32; 4], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32; 3], vec![ValType::I32]),
        (vec![ValType::I32; 3], vec![ValType::I32]),
        (vec![ValType::I32; 3], vec![ValType::I32]),
        (
            vec![ValType::I32, ValType::I64, ValType::I64],
            vec![ValType::I32],
        ),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32; 3], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (
            vec![ValType::I32, ValType::I64, ValType::I32, ValType::I32],
            vec![ValType::I32],
        ),
        (vec![ValType::I32, ValType::I64], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32; 4], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32, ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I64], vec![ValType::I32]),
        (vec![ValType::I64], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
    ]
    .into_iter()
    .chain(decops::types())
    .chain(numparse::types())
    .chain([
        remainder::signature(),
        (vec![ValType::I32, ValType::I32], vec![]),
        (vec![], vec![]),
        (vec![], vec![]),
        (vec![ValType::I32; 4], vec![ValType::I32]),
        (vec![ValType::I32], vec![]),
        (vec![ValType::I32, ValType::I64], vec![ValType::I32]),
        (vec![ValType::I64], vec![ValType::I32]),
        (vec![ValType::I32], vec![ValType::I32]),
    ])
    .chain(help::types())
    .chain([
        (vec![ValType::I32], vec![ValType::I32]),
        (vec![ValType::I32; 3], vec![ValType::I32]),
        (vec![ValType::I32], vec![]),
    ])
    .collect()
}

fn globals(
    [heap_base, inbox, inbox_len]: [i32; 3],
    stack: Option<i32>,
    together: bool,
) -> GlobalSection {
    let mut g = GlobalSection::new();
    let gt = |m| GlobalType {
        val_type: ValType::I32,
        mutable: m,
        shared: false,
    };
    g.global(gt(true), &ConstExpr::i32_const(heap_base));
    g.global(gt(true), &ConstExpr::i32_const(heap_base));
    g.global(gt(true), &ConstExpr::i32_const(0));
    g.global(gt(true), &ConstExpr::i32_const(0));
    g.global(gt(true), &ConstExpr::i32_const(0));
    g.global(gt(true), &ConstExpr::i32_const(heap_base));
    g.global(gt(true), &ConstExpr::i32_const(heap_base));
    for _ in 0..4 {
        g.global(gt(true), &ConstExpr::i32_const(0));
    }
    g.global(gt(false), &ConstExpr::i32_const(heap_base));
    g.global(gt(false), &ConstExpr::i32_const(inbox));
    g.global(gt(false), &ConstExpr::i32_const(inbox_len));
    g.global(gt(true), &ConstExpr::i32_const(0));
    let whole = GlobalType {
        val_type: ValType::I64,
        mutable: true,
        shared: false,
    };
    g.global(whole, &ConstExpr::i64_const(-1));
    g.global(gt(true), &ConstExpr::i32_const(0));
    g.global(gt(true), &ConstExpr::i32_const(0));
    if let Some(stack) = stack {
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(gt(false), &ConstExpr::i32_const(stack));
        g.global(gt(true), &ConstExpr::i32_const(0));
    }
    if together {
        g.global(gt(true), &ConstExpr::i32_const(0));
        g.global(whole, &ConstExpr::i64_const(0));
    }
    g
}

fn export_section(
    fb: u32,
    exports: &[(String, u32)],
    call_stack: bool,
    (throws, answer): (bool, Option<u32>),
) -> ExportSection {
    let mut ex = ExportSection::new();
    ex.export("memory", ExportKind::Memory, 0);
    ex.export("__reset", ExportKind::Func, fb + F_RESET);
    ex.export("__gc", ExportKind::Func, fb + F_GC);
    ex.export("__pack", ExportKind::Func, fb + F_PACK);
    ex.export("__blob", ExportKind::Func, fb + F_BLOB);
    ex.export("__unpack", ExportKind::Func, fb + F_UNPACK);
    ex.export("__hold", ExportKind::Func, fb + F_HOLD);
    ex.export("__compact", ExportKind::Func, fb + F_COMPACT);
    ex.export("__thaw", ExportKind::Func, fb + F_THAW);
    ex.export("cabi_realloc", ExportKind::Func, fb + F_REALLOC);
    ex.export("__heap", ExportKind::Global, G_HEAP);
    ex.export("__heap_base", ExportKind::Global, G_HEAP_BASE);
    ex.export("__held_lo", ExportKind::Global, G_HELD_LO);
    ex.export("__live_lo", ExportKind::Global, G_LIVE_LO);
    ex.export("__live_hi", ExportKind::Global, G_LIVE_HI);
    ex.export("__inbox", ExportKind::Global, G_INBOX);
    ex.export("__inbox_len", ExportKind::Global, G_INBOX_LEN);
    ex.export(SITE_GLOBAL, ExportKind::Global, G_SITE);
    ex.export(BUDGET_GLOBAL, ExportKind::Global, G_BUDGET);
    if throws {
        ex.export(THROWN_GLOBAL, ExportKind::Global, G_THROWN);
        ex.export(NEW_ERROR, ExportKind::Func, fb + F_NEW_ERROR);
        ex.export(THROW, ExportKind::Func, fb + F_GIVE);
    }
    if call_stack {
        ex.export(DEPTH_GLOBAL, ExportKind::Global, G_DEPTH);
        ex.export(STACK_GLOBAL, ExportKind::Global, G_STACK);
    }
    if let Some(at) = answer {
        ex.export(ANSWER_GLOBAL, ExportKind::Global, at);
    }
    for (n, i) in exports {
        ex.export(n, ExportKind::Func, *i);
    }
    ex
}

fn reloc_head(fwd: u32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(0),
        I::I32Load(ma(8, 2)),
        I::LocalSet(3),
        I::LocalGet(0),
        I::LocalGet(3),
        I::Call(fwd),
        I::LocalTee(4),
        I::I32Store(ma(8, 2)),
        I::LocalGet(4),
        I::LocalGet(3),
        I::GlobalGet(G_RMODE),
        I::Select,
        I::LocalSet(3),
        I::LocalGet(0),
        I::I32Load(ma(0, 2)),
        I::LocalSet(2),
    ]
}

fn copy_head(sh: i32) -> Vec<I<'static>> {
    vec![
        I::LocalGet(0),
        I::I32Load(ma(0, 2)),
        I::LocalTee(2),
        I::I32Eqz,
        I::If(BlockType::Empty),
        I::LocalGet(0),
        I::I32Const(0),
        I::I32Store(ma(8, 2)),
        I::LocalGet(0),
        I::I32Const(0),
        I::I32Store(ma(4, 2)),
        I::Else,
        I::LocalGet(2),
        I::I32Const(sh),
        I::I32Shl,
        I::LocalSet(4),
        I::GlobalGet(G_TO),
        I::I32Const(TID_RAW),
        I::I32Store(ma(0, 2)),
        I::GlobalGet(G_TO),
        I::LocalGet(4),
        I::I32Store(ma(4, 2)),
        I::GlobalGet(G_TO),
        I::I32Const(8),
        I::I32Add,
        I::LocalTee(3),
        I::LocalGet(0),
        I::I32Load(ma(8, 2)),
        I::LocalGet(4),
        I::MemoryCopy {
            src_mem: 0,
            dst_mem: 0,
        },
        I::LocalGet(3),
        I::LocalGet(4),
        I::I32Const(7),
        I::I32Add,
        I::I32Const(-8),
        I::I32And,
        I::I32Add,
        I::GlobalSet(G_TO),
        I::LocalGet(0),
        I::LocalGet(3),
        I::I32Store(ma(8, 2)),
        I::LocalGet(0),
        I::LocalGet(2),
        I::I32Store(ma(4, 2)),
    ]
}
