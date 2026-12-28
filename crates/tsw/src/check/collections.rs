use oxc_ast::ast::{
    ArrayPatternElement, BindingPattern, CallExpression, Expression, ForOfStatement, NewExpression,
    StaticMemberExpression,
};
use oxc_span::{GetSpan, Span};
use std::rc::Rc;

use crate::ir::{Expr, Kind, Loop, Stmt, StmtKind, Target, Walked};
use crate::library::{GENERATOR, PREFIX};
use crate::syntax::unparen;
use crate::types::{Nil, Own, Seal, Ty};

use super::arrays::is_array_method;
use super::arrows::Given;
use super::calls::{plain_call, takes};
use super::destructure::{From, Holds};
use super::flow::Fact;
use super::library::Called;
use super::records::RECORDS;
use super::regex::MATCH;
use super::rest::Args;
use super::widen::Origin;
use super::{C, Check, Goal, fail, fail_fix};

const KEY_RULE: &str = "keys-are-values";
const KEY: &str = "K";

const KINDS: [&str; 13] = [
    "Map",
    "ReadonlyMap",
    "Set",
    "ReadonlySet",
    "Cursor",
    "Keys",
    "Values",
    "Entries",
    "Twice",
    "Items",
    "Places",
    "Numbered",
    GENERATOR,
];
const NAMED: usize = 4;
const WALKS: [&str; 4] = [
    "tsw$Map$_from",
    "tsw$Set$_from",
    "tsw$Array$from$copy",
    "tsw$Array$from$map",
];
const CHANGES: [&str; 4] = ["set", "add", "delete", "clear"];

fn table_kind(kind: &str) -> bool {
    KINDS[..NAMED].contains(&kind)
}

const TABLE: &str = "tsw$Table";

fn pairs(kind: &str) -> bool {
    matches!(kind, "Entries" | "Twice" | "Numbered")
}

pub(crate) fn walks(name: &str) -> bool {
    WALKS.contains(&name)
}

pub(crate) fn kind_named(name: &str) -> Option<&'static str> {
    let kind = name.strip_prefix(PREFIX)?;
    let mut all = KINDS.into_iter().chain(RECORDS).chain([MATCH]);
    all.find(|k| *k == kind)
}

fn two_names<'s>(p: &'s BindingPattern<'s>) -> Option<Vec<Option<&'s BindingPattern<'s>>>> {
    let BindingPattern::ArrayPattern(ap) = p else {
        return None;
    };
    if ap.rest.is_some() || ap.elements.len() > 2 {
        return None;
    }
    let one = |el: &'s ArrayPatternElement<'s>| match el {
        ArrayPatternElement::Elision(_) => Some(None),
        ArrayPatternElement::AssignmentPattern(_) => None,
        el => Some(el.as_binding_pattern()),
    };
    ap.elements.iter().map(one).collect()
}

fn part_origin<'s>(code: &'s Expression<'s>, part: &str) -> Origin<'s> {
    let whole = Origin::of(code).element();
    match part {
        "_first" => whole.field("0"),
        "_second" => whole.field("1"),
        _ => whole,
    }
}

impl<'s> Check<'s> {
    pub(crate) fn free_name(&self, n: &str) -> bool {
        !(self.gtypes.contains_key(n)
            || self.aliases.contains_key(n)
            || self.gcx.get(n).is_some()
            || self.class_named(n).is_some())
    }

    pub(crate) fn library_type(&self, n: &str) -> Option<&'s str> {
        if !(KINDS[..NAMED].contains(&n) || n == GENERATOR) || !self.free_name(n) {
            return None;
        }
        let name = format!("{PREFIX}{n}");
        self.gtypes.get_key_value(name.as_str()).map(|(n, _)| *n)
    }

    pub(crate) fn note_own(&mut self, n: &str, made: &Ty, args: &[Ty]) {
        let Ty::Struct(st, _) = made else {
            return;
        };
        if n == TABLE {
            Rc::make_mut(&mut self.t.structs[*st]).table = true;
        }
        let Some(kind) = kind_named(n) else {
            return;
        };
        let shown = |s: &Self, i: usize| s.name(&args[i]);
        let gives = match kind {
            "Keys" | "Items" | GENERATOR => Some(shown(self, 0)),
            "Values" => Some(shown(self, 1)),
            "Entries" => Some(format!("[{}, {}]", shown(self, 0), shown(self, 1))),
            "Twice" => Some(format!("[{0}, {0}]", shown(self, 0))),
            "Places" => Some("i64".to_owned()),
            "Numbered" => Some(format!("[i64, {}]", shown(self, 0))),
            _ => None,
        };
        let record = match args {
            [k, v] => Self::note_record(kind, [k, v].map(|t| self.name(t))),
            _ => None,
        };
        let def = Rc::make_mut(&mut self.t.structs[*st]);
        if let Some(gives) = gives {
            let whole = if kind == GENERATOR { kind } else { "Iterator" };
            def.name = format!("{whole}<{gives}>");
        }
        if let Some(record) = record {
            def.name = record;
        }
        if kind == MATCH {
            "RegExpExecArray".clone_into(&mut def.name);
        }
        def.own = Some(Rc::new(Own {
            kind,
            args: args.to_vec(),
            seal: if kind.starts_with("Readonly") || kind == MATCH {
                Seal::Read
            } else {
                Seal::Open
            },
        }));
    }

    pub(crate) fn keys_ok(&self, params: &[&str], args: &[Ty], span: Span) -> C<()> {
        let key = params.iter().position(|p| *p == KEY);
        let Some(key) = key.and_then(|i| args.get(i)) else {
            return Ok(());
        };
        let value = self.t.compared(self.t.bound(key).there());
        if value && key.nil() != Some(Nil::Either) {
            return Ok(());
        }
        let shown = self.name(key);
        if value {
            return fail(
                span,
                KEY_RULE,
                format!(
                    "a key that may be `null` and may be missing would be two keys in JavaScript and one here: make it {} with `?? null`",
                    self.name(&key.there().clone().or_null())
                ),
            );
        }
        let way = match self.dated(key) {
            Some(_) => "use its text, `${x}`",
            None => "use what tells one from another",
        };
        fail(
            span,
            KEY_RULE,
            format!(
                "a key of a `Map` and a value of a `Set` is a number, a string, a boolean, or an object, a list or a function that is found by being the same one, not {shown}: {way}"
            ),
        )
    }

    pub(crate) fn part_of(
        &mut self,
        own: &Own,
        part: &str,
        args: Vec<Expr>,
        span: Span,
    ) -> C<Expr> {
        let name = match (part, own.steps()) {
            ("_step", true) => self.gfns.get_key_value("tsw$step").map(|(n, _)| *n),
            _ => self.library_fn(own.family(), part),
        };
        let Some(name) = name.filter(|_| !self.in_const) else {
            return super::consts::not_constant(span);
        };
        let targs = match part {
            "_step" if own.steps() => own.args[..1].to_vec(),
            _ => own.args.clone(),
        };
        let target = self.inst_fn(name, targs, span)?;
        let sig = self.target_sig(target);
        let gives = self.result_of(target)?;
        let Target::Func(func) = target else {
            unreachable!("the library is part of the program")
        };
        let args = args.into_iter().zip(&sig.params);
        let args = args.map(|(x, p)| self.convert(x, p)).collect();
        Ok(Expr::new(Kind::Call(func, args), gives.ty, span).with(gives.known))
    }

    pub(crate) fn walkable(&self, t: &Ty) -> bool {
        self.t.own(t).is_some_and(|own| KINDS.contains(&own.kind))
    }

    pub(crate) fn walked(&mut self, x: Expr) -> C<Option<Expr>> {
        let own = self.t.own(&x.ty);
        let Some(own) = own.filter(|_| self.walkable(&x.ty)) else {
            return Ok(None);
        };
        let span = x.span;
        if !table_kind(own.kind) {
            self.goes_on(&x)?;
            return Ok(Some(x));
        }
        let all = if own.family() == "Map" {
            "entries"
        } else {
            "values"
        };
        self.part_of(&own, all, vec![x], span).map(Some)
    }

    fn goes_on(&self, walk: &Expr) -> C<()> {
        if !walk.ty.readonly() {
            return Ok(());
        }
        let x = self.text(walk.span);
        fail(
            walk.span,
            "no-change-captured",
            format!(
                "going over `{x}` moves it on, and it is readonly here: a function that runs later holds a copy, which would start over each time. Make it where you go over it, or keep a list of it, `[...{x}]`"
            ),
        )
    }

    pub(crate) fn walked_list(&mut self, x: Expr, most: Option<usize>) -> C<Expr> {
        let span = x.span;
        let walk = self.walked(x)?.expect("a collection or its iterator");
        let own = self.t.own(&walk.ty).expect("an iterator");
        let most = Kind::Int(most.map_or(-1, |n| n as i128));
        let most = Expr::new(most, Ty::I64, span);
        self.part_of(&own, "_list", vec![walk, most], span)
    }

    pub(crate) fn own_size(&mut self, on: Expr, span: Span) -> C<Expr> {
        let own = self.t.own(&on.ty).expect("a collection has a size");
        self.part_of(&own, "_size", vec![on], span)
    }

    pub(crate) fn has_size(&self, t: &Ty) -> bool {
        self.t.own(t).is_some_and(|own| table_kind(own.kind))
    }

    pub(crate) fn by_key(&self, t: &Ty) -> &'static str {
        match self.t.own(t).map(|own| own.kind) {
            Some("Map") => ": `.get(key)` finds a value and `.set(key, value)` puts one in",
            Some("ReadonlyMap") => ": `.get(key)` finds a value",
            Some("Set" | "ReadonlySet") => {
                ": `.has(value)` says whether it holds one, and `[...set]` is a list of them"
            }
            _ => "",
        }
    }

    pub(crate) fn hidden_field<T>(&self, t: &Ty, name: &str, span: Span) -> C<T> {
        if let Some(kind) = self.dated(t) {
            return self.no_date_name(kind, t, name, span);
        }
        if let Some(kind) = self.patterned(t) {
            return self.no_pattern_part(kind, name, span);
        }
        let own = self.t.own(t).expect("a collection hides its fields");
        if self.library_fn(own.family(), name).is_some() {
            return fail(
                span,
                "no-detached-method",
                format!(
                    "methods cannot be taken as values: call it, `x.{name}(...)`; there are no detached methods or closures"
                ),
            );
        }
        let text = format!("{} has no field `{name}`", self.name(t));
        if name == "length" && table_kind(own.kind) {
            let at = Span::new(span.end - name.len() as u32, span.end);
            let fix = Some((at, "size".to_owned()));
            return fail_fix(span, "known-field", format!("{text}: it has `size`"), fix);
        }
        fail(span, "known-field", format!("{text}{}", self.by_key(t)))
    }

    pub(crate) fn no_own_literal<T>(&self, t: &Ty, span: Span) -> C<T> {
        if let Some(kind) = self.patterned(t) {
            return self.no_match_literal(kind, span);
        }
        if self.dated(t).is_some() {
            let (name, text) = (self.name(t), self.text(span));
            return fail_fix(
                span,
                "new-for-classes",
                format!("{name} is made from an object with `{name}.from({text})`"),
                Some((span, format!("{name}.from({text})"))),
            );
        }
        fail(
            span,
            "new-for-classes",
            format!(
                "{} is made with `new`, not with an object literal",
                self.name(t)
            ),
        )
    }

    pub(crate) fn own_method(
        &mut self,
        own: &Own,
        (on, m): (Expr, &'s StaticMemberExpression<'s>),
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let method = m.property.name.as_str();
        if CHANGES.contains(&method) && own.seal.readonly() {
            self.change_ok(&m.object)?;
            self.writable(&m.object, &on.ty)?;
            return fail(
                m.span,
                "readonly-no-change",
                format!(
                    "`{method}` changes it, and `{x}` is {}: change a copy, `new {}({x})`",
                    self.name(&on.ty),
                    own.family(),
                    x = self.text(m.object.span()),
                ),
            );
        }
        if method == "forEach" && table_kind(own.kind) {
            return self.for_each(on, &m.object, c, args);
        }
        let of_list = is_array_method(method) || self.library_fn("Array", method).is_some();
        if self.library_fn(own.family(), method).is_none() && of_list {
            let at = m.object.span();
            let list = format!("[...{}]", self.text(at));
            return fail_fix(
                m.span,
                "known-method",
                format!(
                    "{} has no method `{method}`, which an array has: `{list}.{method}(...)`",
                    self.name(&on.ty)
                ),
                Some((at, list)),
            );
        }
        if self.library_fn(own.family(), method).is_none() {
            return self.no_method(&on.ty, method, m.span);
        }
        self.library_method(own.family(), (on, m), c, args, exp)
    }

    fn for_each(
        &mut self,
        on: Expr,
        code: &'s Expression<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Expr> {
        let span = c.span;
        plain_call(c, "forEach")?;
        let [f] = args.counted()? else {
            return fail(span, "argument-count", "forEach takes one function");
        };
        let walk = self.walked(on)?.expect("a collection");
        let own = self.t.own(&walk.ty).expect("an iterator");
        let ty = walk.ty.clone();
        let held = self.new_local(ty.clone());
        let at = || vec![Expr::new(Kind::Local(held), ty.clone(), span)];
        let step = self.part_of(&own, "_step", at(), span)?;
        let parts = if pairs(own.kind) {
            ["_second", "_first"]
        } else {
            ["_item"; 2]
        };
        let mut given = vec![];
        let mut asked = vec![];
        for part in parts {
            let x = self.part_of(&own, part, at(), span)?;
            asked.push(Given::new(Fact::of(&x), part_origin(code, part)));
            given.push(x);
        }
        let back = self.back(f, &asked, None, Goal::Nothing, span)?.back;
        let walked = Walked {
            held,
            walk,
            step,
            given,
            back,
        };
        Ok(Expr::new(Kind::Walk(Box::new(walked)), Ty::Void, span))
    }

    pub(crate) fn new_collection(
        &mut self,
        kind: &str,
        x: &'s NewExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let args = Args::of(&x.arguments);
        let form = match args.counted()? {
            [] => "_new",
            [from] if self.copies(kind, x, from) => "_copy",
            [_] => "_from",
            _ => return takes(x.span, &format!("`new {kind}`"), 1),
        };
        let name = self
            .library_fn(kind, form)
            .filter(|_| !kind.starts_with("Readonly"));
        let Some(name) = name else {
            if let Some(plain) = kind.strip_prefix("Readonly") {
                return fail_fix(
                    x.span,
                    "no-new-resource",
                    format!("`{kind}` is only a type: make a `{plain}` and give it that type"),
                    Some((x.callee.span(), plain.to_owned())),
                );
            }
            return super::consts::not_constant(x.span);
        };
        let called = Called {
            name,
            types: x.type_arguments.as_deref(),
            args: &args,
            on: None,
            span: x.span,
        };
        self.library_function(called, exp)
    }

    fn copies(&mut self, kind: &str, x: &NewExpression<'s>, from: &'s Expression<'s>) -> bool {
        let plain = matches!(
            unparen(from),
            Expression::Identifier(_)
                | Expression::StaticMemberExpression(_)
                | Expression::NewExpression(_)
        );
        if !plain || x.type_arguments.is_some() {
            return false;
        }
        let own = self.tried(|s| s.expr(from, None).map(|x| x.ty));
        let own = own.and_then(|t| self.t.own(&t));
        own.is_some_and(|own| own.family() == kind)
    }

    pub(crate) fn for_of_walk(
        &mut self,
        f: &'s ForOfStatement<'s>,
        (p, mutable): (&'s BindingPattern<'s>, bool),
        all: Expr,
    ) -> C<StmtKind> {
        let span = f.right.span();
        let walk = self.walked(all)?.expect("a collection or its iterator");
        let own = self.t.own(&walk.ty).expect("an iterator");
        let ty = walk.ty.clone();
        let held = self.new_local(ty.clone());
        let at = || vec![Expr::new(Kind::Local(held), ty.clone(), span)];
        let test = self.part_of(&own, "_step", at(), span)?;
        let names = two_names(p).filter(|_| pairs(own.kind));
        let names = match names {
            Some(names) => names.into_iter().zip(["_first", "_second"]).collect(),
            None => vec![(Some(p), "_item")],
        };
        let mut given = vec![];
        for (name, part) in names {
            if let Some(name) = name {
                let x = self.part_of(&own, part, at(), span)?;
                given.push((name, part, x.ty));
            }
        }
        let frozen = given.iter().map(|(.., ty)| self.alias_frozen(&f.right, ty));
        let frozen: Vec<bool> = frozen.collect::<C<_>>()?;
        let body = self.run_loop(f.span, |s| {
            let done = s.fr().flow.clone();
            let mut body = vec![];
            for ((name, part, _), frozen) in given.iter().zip(&frozen) {
                let r = s.part_of(&own, part, at(), span).and_then(|x| {
                    let from = From::item(x, part_origin(&f.right, part), *frozen);
                    s.bind(name, from, Holds::of(mutable), &mut body)
                });
                s.told(r);
                s.no_names(name);
            }
            body.extend(s.round(&f.body));
            s.join_continues();
            (body, done)
        });
        let first = Stmt {
            kind: StmtKind::Let(held, walk),
            span,
        };
        let turns = Loop {
            test: Some(test),
            after: false,
            step: vec![],
            body,
        };
        let mut turns = Stmt {
            kind: StmtKind::Loop(Box::new(turns)),
            span: f.span,
        };
        if own.kind == GENERATOR {
            turns = self.closed_after(turns, &own, at())?;
        }
        Ok(StmtKind::Block(vec![first, turns]))
    }
}
