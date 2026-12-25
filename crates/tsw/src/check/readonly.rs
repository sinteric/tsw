use oxc_ast::ast::{ArrayExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::syntax::unparen;
use crate::types::{Ro, Ty};

use super::expr::root_ident;
use super::{C, Check, Name, Var, fail, fail_fix};

impl<'s> Check<'s> {
    pub(crate) fn ro_mismatch<T>(&self, got: &Ty, want: &Ty, span: Span, fixable: bool) -> C<T> {
        let text = self.text(span);
        let g = match got {
            Ty::Null(t) => &**t,
            t => t,
        };
        let fix = if fixable {
            self.copy_text(text, got, want, 0)
        } else {
            None
        };
        let (gn, wn) = (self.name(got), self.name(want));
        let shared = !g.readonly() && !has_ro(g);
        let kept = self.kept_root(text);
        let why = if let Some(n) = kept {
            format!(
                "`{n}` is used by a function the host keeps, and every later run shares it, so it is readonly all the way down"
            )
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
        let rule = if kept.is_some() {
            "kept-reads-only"
        } else {
            "readonly-value"
        };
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

    pub(crate) fn copy_text(&self, x: &str, from: &Ty, to: &Ty, depth: usize) -> Option<String> {
        if self.t.assignable(from, to) {
            return Some(x.to_owned());
        }
        let to = match to {
            Ty::Null(t) => &**t,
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
                let inner = self.copy_text(&v, fe, te, depth + 1)?;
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
            (Ty::Struct(i, _), Ty::Struct(j, _)) if i == j && self.t.structs[*i].cls.is_none() => {
                if self.t.assignable(&Ty::Struct(*i, Ro::Parts), to) {
                    return Some(format!("{{ ...{x} }}"));
                }
                if !is_path(x) {
                    return None;
                }
                let mut parts = vec![format!("...{x}")];
                for (n, ft) in &self.t.structs[*i].fields {
                    let read = ft.deep();
                    if !self.t.assignable(&read, ft) {
                        let inner = self.copy_text(&format!("{x}.{n}"), &read, ft, depth)?;
                        parts.push(format!("{n}: {inner}"));
                    }
                }
                Some(format!("{{ {} }}", parts.join(", ")))
            }
            _ => None,
        }
    }

    fn copy1(&self, x: &str, t: &Ty) -> Option<String> {
        match t {
            Ty::Array(..) => Some(format!("[...{x}]")),
            Ty::Struct(i, _) if self.t.structs[*i].cls.is_none() => Some(format!("{{ ...{x} }}")),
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
        arg: &'s Expression<'s>,
        at: &Ty,
        el: &Ty,
        whole: bool,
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
        let x = self.text(arg.span());
        let (span, fix) = if whole {
            (a.span, self.copy_text(x, at, &Ty::arr(el.clone()), 0))
        } else {
            (
                arg.span(),
                self.copy_text(x, at, &Ty::Array(Box::new(el.clone()), true, None), 0),
            )
        };
        let how = match &fix {
            Some(f) => format!("copy them too, `{f}`"),
            None => "copy each of them too".to_owned(),
        };
        fail_fix(
            arg.span(),
            "copy-is-shallow",
            format!(
                "the copy `{}` is shallow: its elements are {sn}, and here they must be {en}; {how}",
                self.text(a.span)
            ),
            fix.map(|f| (span, f)),
        )
    }

    pub(crate) fn field_writable(&self, obj: Span, ot: &Ty, name: &str, span: Span) -> C<()> {
        let (def, fields, ro) = match ot {
            Ty::Struct(i, _) if self.t.structs[*i].cls.is_none() => (
                &self.t.structs[*i].name,
                &self.t.structs[*i].fields,
                &self.t.structs[*i].ro,
            ),
            Ty::Variant(u, v, _) => (
                &self.t.unions[*u].name,
                &self.t.unions[*u].variants[*v].fields,
                &self.t.unions[*u].variants[*v].ro,
            ),
            _ => return Ok(()),
        };
        match fields.iter().position(|(n, _)| n == name) {
            Some(p) if ro.get(p).copied().unwrap_or(false) => fail(
                span,
                "readonly-field-set-once",
                format!(
                    "`{name}` is a readonly field of {def}: it is set when the object is made; make a new object, `{{ ...{}, {name}: ... }}`",
                    self.text(obj)
                ),
            ),
            _ => Ok(()),
        }
    }
}

fn has_ro(t: &Ty) -> bool {
    match t {
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Variant(_, _, r) | Ty::Cases(_, _, r) => {
            *r != Ro::Mut
        }
        Ty::Array(el, ro, _) => *ro || has_ro(el),
        Ty::Null(t) => has_ro(t),
        _ => false,
    }
}

fn has_parts(t: &Ty) -> bool {
    match t {
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Variant(_, _, r) | Ty::Cases(_, _, r) => {
            *r == Ro::Parts
        }
        Ty::Array(el, ..) => has_parts(el),
        Ty::Null(t) => has_parts(t),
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
