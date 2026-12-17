use oxc_ast::ast::{ArrayExpression, Expression};
use oxc_span::{GetSpan, Span};

use crate::cx::Cx;
use crate::syntax::unparen;
use crate::types::{Ro, Ty};
use crate::{R, err, err_rule, err_rule_fix};

impl<'s> Cx<'s> {
    pub(crate) fn text(&self, span: Span) -> &'s str {
        &self.src[span.start as usize..span.end as usize]
    }

    pub(crate) fn ro_mismatch(&self, got: &Ty, want: &Ty, span: Span, fixable: bool) -> R<()> {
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
        let (gn, wn) = (self.ty_name(got), self.ty_name(want));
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
                self.ty_name(&got.clone().value())
            )
        };
        let how = match (&fix, kept) {
            (Some(f), Some(_)) => format!(
                "declare that place as {}, or copy it on every run, `{f}`",
                self.ty_name(&got.clone().value())
            ),
            (Some(f), None) => format!("copy it, `{f}`{place}"),
            (None, _) => format!("copy it into a new value{place}"),
        };
        let rule = if kept.is_some() {
            "kept-reads-only"
        } else {
            "readonly-value"
        };
        err_rule_fix(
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
        let l = self.lookup(n)?;
        self.frozen.contains(&l.idx).then_some(n)
    }

    pub(crate) fn copy_text(&self, x: &str, from: &Ty, to: &Ty, depth: usize) -> Option<String> {
        if self.assignable(from, to) {
            return Some(x.to_owned());
        }
        let to = match to {
            Ty::Null(t) => &**t,
            t => t,
        };
        match (from, to) {
            (Ty::Array(fe, _), Ty::Array(te, _)) => {
                if self.assignable(fe, te) {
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
            (Ty::Struct(i, _), Ty::Struct(j, _)) if i == j && self.structs[*i].cls.is_none() => {
                if self.assignable(&Ty::Struct(*i, Ro::Parts), to) {
                    return Some(format!("{{ ...{x} }}"));
                }
                if !is_path(x) {
                    return None;
                }
                let mut parts = vec![format!("...{x}")];
                for (n, ft) in &self.structs[*i].fields {
                    let read = ft.deep();
                    if !self.assignable(&read, ft) {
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
            Ty::Struct(i, _) if self.structs[*i].cls.is_none() => Some(format!("{{ ...{x} }}")),
            _ => None,
        }
    }

    pub(crate) fn writable(&self, obj: &'s Expression<'s>, ot: &Ty) -> R<()> {
        if !ot.readonly() {
            return Ok(());
        }
        let span = obj.span();
        let text = self.text(span);
        let tn = self.ty_name(ot);
        let root = Self::root_name(obj);
        let local = root.and_then(|(n, _)| self.lookup(n).cloned());
        let direct = matches!(unparen(obj), Expression::Identifier(_));
        let copy = self.copy1(text, ot);
        let suggest = |name: &str| match &copy {
            Some(c) => format!("copy it into a local, `const {name} = {c};`, and change the copy"),
            None => "build a new value and change that".to_owned(),
        };
        if let Some((n, _)) = root
            && local.is_none()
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
            return err_rule(
                span,
                "constants-do-not-change",
                format!("{what}, which does not change: {}", suggest(&name)),
            );
        }
        if direct
            && let Some(l) = &local
            && let Some(init) = self.ro_init.get(&l.idx)
        {
            let init_text = self.text(*init);
            if let Some(c) = self.copy1(init_text, ot) {
                return err_rule_fix(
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
            return err_rule(
                span,
                "readonly-no-change",
                format!(
                    "`{text}` is {tn}, so it does not change: {}",
                    suggest("copy")
                ),
            );
        }
        err_rule(
            span,
            "readonly-no-change",
            format!(
                "`{text}` is {tn}: it is read from a readonly value, or from a shallow copy of one, so it does not change: {}",
                suggest(&last_name(text))
            ),
        )
    }
}

impl<'s> Cx<'s> {
    pub(crate) fn shallow_copy(
        &self,
        a: &'s ArrayExpression<'s>,
        arg: &'s Expression<'s>,
        at: &Ty,
        el: &Ty,
        whole: bool,
    ) -> R<Ty> {
        let Ty::Array(se, _) = at else { unreachable!() };
        let (sn, en) = (self.ty_name(se), self.ty_name(el));
        if se.plain() != el.plain() {
            return err(
                arg.span(),
                format!("expected elements of type {en}, got {sn}"),
            );
        }
        let x = self.text(arg.span());
        let (span, fix) = if whole {
            (a.span, self.copy_text(x, at, &Ty::arr(el.clone()), 0))
        } else {
            (
                arg.span(),
                self.copy_text(x, at, &Ty::Array(Box::new(el.clone()), true), 0),
            )
        };
        let how = match &fix {
            Some(f) => format!("copy them too, `{f}`"),
            None => "copy each of them too".to_owned(),
        };
        err_rule_fix(
            arg.span(),
            "copy-is-shallow",
            format!(
                "the copy `{}` is shallow: its elements are {sn}, and here they must be {en}; {how}",
                self.text(a.span)
            ),
            fix.map(|f| (span, f)),
        )
    }

    pub(crate) fn field_writable(&self, obj: Span, ot: &Ty, name: &str, span: Span) -> R<()> {
        let (def, fields, ro) = match ot {
            Ty::Struct(i, _) if self.structs[*i].cls.is_none() => (
                &self.structs[*i].name,
                &self.structs[*i].fields,
                &self.structs[*i].ro,
            ),
            Ty::Variant(u, v, _) => (
                &self.unions[*u].name,
                &self.unions[*u].variants[*v].fields,
                &self.unions[*u].variants[*v].ro,
            ),
            _ => return Ok(()),
        };
        match fields.iter().position(|(n, _)| n == name) {
            Some(p) if ro.get(p).copied().unwrap_or(false) => err_rule(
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
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Variant(_, _, r) => *r != Ro::Mut,
        Ty::Array(el, ro) => *ro || has_ro(el),
        Ty::Null(t) => has_ro(t),
        _ => false,
    }
}

fn has_parts(t: &Ty) -> bool {
    match t {
        Ty::Struct(_, r) | Ty::Union(_, r) | Ty::Variant(_, _, r) => *r == Ro::Parts,
        Ty::Array(el, _) => has_parts(el),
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
