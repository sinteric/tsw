use oxc_span::Span;

use crate::library::DATES;
use crate::types::{Own, Ro, Ty};

use super::regex::{MATCH, PATTERN};
use super::sigs::host_rest;
use super::{C, Check, fail};

impl Check<'_> {
    pub(crate) fn crossing_ok(&self, t: &Ty, span: Span) -> C<()> {
        self.crossing_in(t, span, &mut vec![])
    }

    pub(crate) fn crossing_result(&self, t: &Ty, span: Span) -> C<()> {
        self.crossing_out(t, span, &mut vec![])
    }

    fn crossing_out(&self, t: &Ty, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        match t {
            Ty::Never => Ok(()),
            t => self.crossing_in(t, span, seen),
        }
    }

    fn crossing_in(&self, t: &Ty, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        match t {
            Ty::Num(_)
            | Ty::Nums(..)
            | Ty::Bool
            | Ty::Str
            | Ty::Res(_)
            | Ty::Void
            | Ty::Dec
            | Ty::Places
            | Ty::Lits(_)
            | Ty::Forms(_) => Ok(()),
            Ty::Array(el, ..) => self.crossing_in(el, span, seen),
            Ty::Null(x, _) => self.crossing_in(x, span, seen),
            Ty::Struct(i, _) => self.crossing_struct(*i, span, seen),
            Ty::Union(u, _) | Ty::Cases(u, _, _) => self.crossing_union(*u, span, seen),
            Ty::Fn(k) => {
                let ft = &self.t.fns[*k];
                if ft.rest {
                    return host_rest(span);
                }
                for p in &ft.params {
                    self.crossing_in(p, span, seen)?;
                }
                self.crossing_out(&ft.ret, span, seen)
            }
            Ty::Mix(all) => all.iter().try_for_each(|t| self.crossing_in(t, span, seen)),
            Ty::Method(_) => fail(
                span,
                "stays-in-program",
                "an object type with a method stays in the program: give the host a type with a function field, `name: () => T`",
            ),
            Ty::Is(b) => fail(
                span,
                "whole-boolean-across",
                format!("`{b}` as a type cannot cross to the host: write `boolean`"),
            ),
            Ty::Unknown | Ty::Made => fail(
                span,
                "no-unknown-across",
                "`unknown` cannot cross to the host, which needs to know what comes: give the type that it is",
            ),
            Ty::Param(_) => Ok(()),
            Ty::Open => unreachable!("a value has a whole type"),
            Ty::Never => fail(
                span,
                "never-in-functions",
                "`never` crosses to the host only as what a function returns",
            ),
            Ty::NullLit => fail(
                span,
                "null-with-a-type",
                "`null` alone cannot cross to the host",
            ),
        }
    }

    fn crossing_union(&self, u: usize, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        let key = Ty::Union(u, Ro::Mut);
        if seen.contains(&key) {
            return Ok(());
        }
        seen.push(key);
        let def = &self.t.unions[u];
        if !def.told.is_empty() {
            return fail(
                span,
                "stays-in-program",
                format!(
                    "{} is told apart by its fields and stays in the program: give each member a field that says what it is, `kind: \"a\"`, or write it as text with `JSON.stringify`",
                    def.name
                ),
            );
        }
        for v in &def.variants {
            if def.tag.is_empty() || self.t.structs[*v].cls.is_some() {
                self.crossing_struct(*v, span, seen)?;
                continue;
            }
            for (_, f) in self.t.fields(*v).iter().filter(|(n, _)| *n != def.tag) {
                self.crossing_in(f, span, seen)?;
            }
        }
        Ok(())
    }

    fn crossing_struct(&self, i: usize, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        let st = &self.t.structs[i];
        if st.cls.is_some() {
            return fail(
                span,
                "no-classes-across",
                format!(
                    "class {} cannot cross to the host: the host gets a copy, and a copy has no methods; pass a plain object type",
                    st.name
                ),
            );
        }
        if let Some(own) = &st.own {
            return self.crossing_own(own, &st.name, span, seen);
        }
        let key = Ty::Struct(i, Ro::Mut);
        if seen.contains(&key) {
            return Ok(());
        }
        seen.push(key);
        let mut fields = st.fields.iter();
        fields.try_for_each(|(_, f)| self.crossing_in(f, span, seen))
    }

    fn crossing_own(&self, own: &Own, name: &str, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        let instead = match own.family() {
            family @ ("Map" | "Set") if self.t.by_place(&own.args[0]) => {
                return fail(
                    span,
                    "stays-in-program",
                    format!(
                        "{name} cannot cross to the host: {}, and the host gets copies: pass a list, `[...x]`",
                        match family {
                            "Map" => "its keys are found by which object they are",
                            _ => "it holds each object once by which one it is",
                        }
                    ),
                );
            }
            "Map" | "Set" | "Record" | "Partial" | "Keyed" => {
                return own
                    .args
                    .iter()
                    .try_for_each(|t| self.crossing_in(t, span, seen));
            }
            kind if DATES.contains(&kind) => return Ok(()),
            PATTERN => "its text, `x.source`",
            MATCH => "a list of its texts, `[...m]`",
            _ => "a list of what it gives, `[...x]`",
        };
        fail(
            span,
            "stays-in-program",
            format!("{name} cannot cross to the host: pass {instead}"),
        )
    }
}
