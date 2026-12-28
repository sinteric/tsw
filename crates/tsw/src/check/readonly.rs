use oxc_ast::ast::{ArrayExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::syntax::unparen;
use crate::types::{Ro, Seal, Ty};

use super::expr::root_ident;
use super::lends::{KEPT, READONLY, SHALLOW};
use super::{C, Check, Name, Var, fail, fail_fix};

impl<'s> Check<'s> {
    pub(crate) fn ro_mismatch<T>(&self, got: &Ty, want: &Ty, span: Span, fixable: bool) -> C<T> {
        let text = self.text(span);
        let g = match got {
            Ty::Null(t, _) => &**t,
            t => t,
        };
        let fix = if fixable {
            self.copy_text(text, got, want)
        } else {
            None
        };
        let (gn, wn) = (self.name(got), self.name(want));
        if self.t.only_written(got, want) {
            let copy = fix
                .as_ref()
                .map_or_else(String::new, |f| format!("copy it, `{f}`, or "));
            return fail_fix(
                span,
                "readonly-value",
                format!(
                    "expected {}, got {gn}: the value is only read here, and still a type written with `readonly` goes only to a type written with it; {copy}declare that place as {gn}",
                    self.name(&want.plain())
                ),
                fix.map(|f| (span, f)),
            );
        }
        let shared = !g.readonly() && !has_ro(g);
        let kept = self.kept_root(text);
        let more = self.readers.why();
        let why = if let Some(n) = kept {
            let more = more.map_or_else(String::new, |more| format!(", and {more}"));
            format!(
                "`{n}` is used by a function the host keeps, and every later run shares it, so it is readonly all the way down{more}"
            )
        } else if let Some(more) = more {
            more.to_owned()
        } else if g.readonly() {
            "a readonly value cannot go where it could be changed".to_owned()
        } else if shared {
            format!(
                "both would be one array, and a readonly value put in as {wn} could then be changed as {gn}"
            )
        } else {
            "its parts are readonly, and here they could be changed".to_owned()
        };
        let place = if shared || has_parts(got) {
            String::new()
        } else if let Some(class) = self.t.class_in(got) {
            format!(", or write `readonly` at every field of `{class}`")
        } else {
            format!(
                ", or declare that place as {}",
                self.name(&got.clone().value())
            )
        };
        let how = match (&fix, kept) {
            (Some(f), Some(_)) => format!(
                "declare that place as {}, or copy it on every run, `{f}`",
                self.name(&got.clone().value())
            ),
            (Some(f), None) => format!("copy it, `{f}`{place}"),
            (None, _) => format!("copy it into a new value{place}"),
        };
        let rule = if kept.is_some() { KEPT } else { READONLY };
        fail_fix(
            span,
            rule,
            format!("expected {wn}, got {gn}: {why}; {how}"),
            fix.map(|f| (span, f)),
        )
    }

    fn kept_root(&self, text: &'s str) -> Option<&'s str> {
        let end = text
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
            .unwrap_or(text.len());
        let n = &text[..end];
        let frozen = self.fr().names.iter().any(|(sym, name)| {
            matches!(name, Name::Var(v) if v.frozen) && self.scoping.symbol_name(*sym) == n
        });
        frozen.then_some(n)
    }

    pub(crate) fn copy_text(&self, x: &str, from: &Ty, to: &Ty) -> Option<String> {
        self.copy_within(x, (from, to), 0, &mut vec![])
    }

    fn copy_within(
        &self,
        x: &str,
        (from, to): (&Ty, &Ty),
        depth: usize,
        inside: &mut Vec<usize>,
    ) -> Option<String> {
        if self.t.assignable(from, to) {
            return Some(x.to_owned());
        }
        let to = match to {
            Ty::Null(t, _) => &**t,
            t => t,
        };
        match (from, to) {
            (Ty::Array(fe, ..), Ty::Array(te, ..)) => {
                if self.t.assignable(fe, te) {
                    return Some(format!("[...{x}]"));
                }
                let v = if depth == 0 {
                    "r".to_owned()
                } else {
                    format!("r{depth}")
                };
                let inner = self.copy_within(&v, (fe, te), depth + 1, inside)?;
                let x = if is_path(x) {
                    x.to_owned()
                } else {
                    format!("({x})")
                };
                let inner = if inner.starts_with('{') {
                    format!("({inner})")
                } else {
                    inner
                };
                Some(format!("{x}.map({v} => {inner})"))
            }
            (Ty::Struct(i, _), Ty::Struct(j, _)) if i == j && self.t.plain_struct(*i) => {
                if self.t.assignable(&Ty::Struct(*i, Ro::Parts), to) {
                    return Some(format!("{{ ...{x} }}"));
                }
                if !is_path(x) || inside.contains(i) {
                    return None;
                }
                inside.push(*i);
                let mut parts = vec![format!("...{x}")];
                for (n, ft) in &self.t.structs[*i].fields {
                    let read = ft.deep();
                    if !self.t.assignable(&read, ft) {
                        let inner =
                            self.copy_within(&format!("{x}.{n}"), (&read, ft), depth, inside)?;
                        parts.push(format!("{n}: {inner}"));
                    }
                }
                inside.pop();
                Some(format!("{{ {} }}", parts.join(", ")))
            }
            _ => None,
        }
    }

    fn copy1(&self, x: &str, t: &Ty) -> Option<String> {
        match t {
            Ty::Array(..) => Some(format!("[...{x}]")),
            t if self.walkable(t) && !self.has_size(t) => None,
            Ty::Struct(..) if let Some(own) = self.t.own(t) => {
                Some(format!("new {}({x})", own.family()))
            }
            Ty::Struct(i, _) if self.t.plain_struct(*i) || self.t.record(t).is_some() => {
                Some(format!("{{ ...{x} }}"))
            }
            Ty::Struct(i, _) if self.t.tuple(t).is_some() && is_path(x) => {
                Some(self.tuple_copy(x, *i))
            }
            _ => None,
        }
    }

    pub(crate) fn writable(&mut self, obj: &'s Expression<'s>, ot: &Ty) -> C<()> {
        if !ot.readonly() {
            return Ok(());
        }
        let span = obj.span();
        let text = self.text(span);
        let tn = self.name(ot);
        let root = root_ident(obj);
        let local = match root {
            Some(id) => self.lookup(id)?,
            None => None,
        };
        let direct = matches!(unparen(obj), Expression::Identifier(_));
        let copy = self.copy1(text, ot);
        let suggest = |name: &str| match &copy {
            Some(c) => format!("copy it into a local, `const {name} = {c};`, and change the copy"),
            None => "build a new value and change that".to_owned(),
        };
        if let Some(id) = root
            && local.is_none()
            && let n = id.name.as_str()
            && self.const_names.contains_key(n)
        {
            let what = if direct {
                format!("`{n}` is a module constant")
            } else {
                format!("`{text}` is part of the module constant `{n}`")
            };
            let name = if direct && n.to_lowercase() != n {
                n.to_lowercase()
            } else if direct {
                "copy".to_owned()
            } else {
                last_name(text)
            };
            return fail(
                span,
                "constants-do-not-change",
                format!("{what}, which does not change: {}", suggest(&name)),
            );
        }
        if direct
            && let Some(Name::Var(Var {
                ro_init: Some(init),
                ..
            })) = &local
        {
            let init_text = self.text(*init);
            if let Some(c) = self.copy1(init_text, ot) {
                return fail_fix(
                    span,
                    "readonly-no-change",
                    format!(
                        "`{text}` is {tn}, because it holds `{init_text}` itself: copy it where it is made, `{c}`, and change the copy"
                    ),
                    Some((*init, c)),
                );
            }
        }
        if direct {
            return fail(
                span,
                "readonly-no-change",
                format!(
                    "`{text}` is {tn}, so it does not change: {}",
                    suggest("copy")
                ),
            );
        }
        fail(
            span,
            "readonly-no-change",
            format!(
                "`{text}` is {tn}: it is read from a readonly value, or from a shallow copy of one, so it does not change: {}",
                suggest(&last_name(text))
            ),
        )
    }
}

impl<'s> Check<'s> {
    pub(crate) fn shallow_copy(
        &self,
        a: &'s ArrayExpression<'s>,
        (arg, walked): (&'s Expression<'s>, bool),
        at: &Ty,
        el: &Ty,
    ) -> C<()> {
        let Ty::Array(se, ..) = at else {
            unreachable!()
        };
        let (sn, en) = (self.name(se), self.name(el));
        if se.plain() != el.plain() {
            return fail(
                arg.span(),
                "type-mismatch",
                format!("expected elements of type {en}, got {sn}"),
            );
        }
        let mut x = self.text(arg.span()).to_owned();
        if walked {
            x = format!("[...{x}]");
        }
        let (span, fix) = if a.elements.len() == 1 {
            (a.span, self.copy_text(&x, at, &Ty::arr(el.clone())))
        } else {
            (
                arg.span(),
                self.copy_text(&x, at, &Ty::Array(Box::new(el.clone()), Seal::Read, None)),
            )
        };
        let how = match &fix {
            Some(f) => format!("copy them too, `{f}`"),
            None => "copy each of them too".to_owned(),
        };
        fail_fix(
            arg.span(),
            SHALLOW,
            format!(
                "the copy `{}` is shallow: its elements are {sn}, and here they must be {en}; {how}",
                self.text(a.span)
            ),
            fix.map(|f| (span, f)),
        )
    }

    pub(crate) fn field_writable(&self, obj: Span, ot: &Ty, name: &str, span: Span) -> C<()> {
        let kept = |st: &usize| {
            let own = self.t.structs[*st].cls.is_none();
            let p = self.t.field_named(*st, name);
            own && p.is_some_and(|p| self.t.field_kept(*st, p))
        };
        match self.t.members(ot).into_iter().find(kept) {
            Some(_) if self.patterned(ot).is_some() => fail(
                span,
                "readonly-field-set-once",
                format!("{} never changes", self.name(ot)),
            ),
            Some(st) if self.dated(ot).is_some() => fail(
                span,
                "readonly-field-set-once",
                format!(
                    "{} never changes: make another one, `{}.with({{ {name}: ... }})`",
                    self.t.structs[st].name,
                    self.text(obj)
                ),
            ),
            Some(st) => fail(
                span,
                "readonly-field-set-once",
                format!(
                    "`{name}` is a readonly field of {}: it is set when the object is made; make a new object, `{{ ...{}, {name}: ... }}`",
                    self.t.structs[st].name,
                    self.text(obj)
                ),
            ),
            None => Ok(()),
        }
    }
}

fn has_ro(t: &Ty) -> bool {
    match t {
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Cases(_, _, r) => *r != Ro::Mut,
        Ty::Array(el, seal, _) => seal.readonly() || has_ro(el),
        Ty::Null(t, _) => has_ro(t),
        _ => false,
    }
}

fn has_parts(t: &Ty) -> bool {
    match t {
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Cases(_, _, r) => *r == Ro::Parts,
        Ty::Array(el, ..) => has_parts(el),
        Ty::Null(t, _) => has_parts(t),
        _ => false,
    }
}

fn is_path(x: &str) -> bool {
    !x.is_empty()
        && x.split('.').all(|w| {
            let mut cs = w.chars();
            cs.next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
                && cs.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        })
}

fn last_name(x: &str) -> String {
    let w = x.rsplit('.').next().unwrap_or(x);
    if is_path(w) {
        w.to_owned()
    } else {
        "copy".to_owned()
    }
}
