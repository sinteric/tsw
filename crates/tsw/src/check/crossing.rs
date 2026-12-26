use oxc_span::Span;

use crate::library::DATES;
use crate::types::{Own, Ro, Ty};

use super::regex::{MATCH, PATTERN};
use super::{C, Check, fail};

impl Check<'_> {
    pub(crate) fn crossing_ok(&self, t: &Ty, span: Span) -> C<()> {
        self.crossing_in(t, span, &mut vec![])
    }

    fn crossing_in(&self, t: &Ty, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        match t {
            Ty::Num(_)
            | Ty::Bool
            | Ty::Str
            | Ty::Res(_)
            | Ty::Void
            | Ty::Dec
            | Ty::Places
            | Ty::Lits(_) => Ok(()),
            Ty::Array(el, ..) => self.crossing_in(el, span, seen),
            Ty::Null(x, _) => self.crossing_in(x, span, seen),
            Ty::Struct(i, _) => self.crossing_struct(*i, span, seen),
            Ty::Union(u, _) | Ty::Cases(u, _, _) => self.crossing_union(*u, span, seen),
            Ty::Fn(k) => {
                let ft = &self.t.fns[*k];
                for p in ft.params.iter().chain([&ft.ret]) {
                    self.crossing_in(p, span, seen)?;
                }
                Ok(())
            }
            Ty::Nums(..) => fail(
                span,
                "stays-in-program",
                format!(
                    "{} stays in the program: give the host the whole number type, and take each number apart where it comes in",
                    self.name(t)
                ),
            ),
            Ty::Mix(..) => fail(
                span,
                "stays-in-program",
                format!(
                    "{} stays in the program: give the host an object type with a field that tells the values apart, `{{ kind: \"text\"; text: string }} | {{ kind: \"count\"; count: number }}`",
                    self.name(t)
                ),
            ),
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
            Ty::Unknown => fail(
                span,
                "no-unknown-across",
                "`unknown` cannot cross to the host, which needs to know what comes: give the type that it is",
            ),
            Ty::Open => unreachable!("a value has a whole type"),
            Ty::Never => fail(
                span,
                "never-in-functions",
                "`never` cannot cross to the host: give the result the type `void`",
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
            return fail(
                span,
                "no-trees-across",
                format!(
                    "{} holds itself, and a value that crosses to the host cannot: send a flat list with parent ids",
                    self.t.unions[u].name
                ),
            );
        }
        let def = &self.t.unions[u];
        seen.push(key);
        for v in &def.variants {
            if def.tag.is_empty() || self.t.structs[*v].cls.is_some() {
                self.crossing_struct(*v, span, seen)?;
                return self.told_by_make_across(u, span);
            }
            for (_, f) in self.t.fields(*v).iter().filter(|(n, _)| *n != def.tag) {
                self.crossing_in(f, span, seen)?;
            }
        }
        seen.pop();
        Ok(())
    }

    fn told_by_make_across(&self, u: usize, span: Span) -> C<()> {
        fail(
            span,
            "stays-in-program",
            format!(
                "{} stays in the program: give each member a field that tells them apart, `{{ kind: \"a\"; ... }}`",
                self.t.unions[u].name
            ),
        )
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
            return fail(
                span,
                "no-trees-across",
                format!(
                    "{} holds itself, and a value that crosses to the host cannot: send a flat list with parent ids",
                    st.name
                ),
            );
        }
        seen.push(key);
        for (_, f) in &st.fields {
            self.crossing_in(f, span, seen)?;
        }
        seen.pop();
        Ok(())
    }

    fn crossing_own(&self, own: &Own, name: &str, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        let instead = match own.family() {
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
