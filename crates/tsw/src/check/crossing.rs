use oxc_span::Span;

use crate::types::{Ro, Ty};

use super::{C, Check, fail};

impl Check<'_> {
    pub(crate) fn crossing_ok(&self, t: &Ty, span: Span) -> C<()> {
        self.crossing_in(t, span, &mut vec![])
    }

    fn crossing_in(&self, t: &Ty, span: Span, seen: &mut Vec<Ty>) -> C<()> {
        match t {
            Ty::Num(_) | Ty::Bool | Ty::Str | Ty::Res(_) | Ty::Void | Ty::Dec | Ty::Places => {
                Ok(())
            }
            Ty::Array(el, ..) => self.crossing_in(el, span, seen),
            Ty::Null(x, _) => self.crossing_in(x, span, seen),
            Ty::Lits(i) => self.lits_crossing(*i, span),
            Ty::Struct(i, _) => self.crossing_struct(*i, span, seen),
            Ty::Union(u, _) | Ty::Cases(u, _, _) => self.crossing_union(*u, span, seen),
            Ty::Fn(k) => {
                let ft = &self.t.fns[*k];
                for p in ft.params.iter().chain([&ft.ret]) {
                    self.crossing_in(p, span, seen)?;
                }
                Ok(())
            }
            Ty::Is(b) => fail(
                span,
                "name-unions-across",
                format!("`{b}` as a type cannot cross to the host: write `boolean`"),
            ),
            Ty::Unknown => fail(
                span,
                "no-unknown-across",
                "`unknown` cannot cross to the host, which needs to know what comes: give the type that it is",
            ),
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
        if self.union_parts.iter().any(|(k, _)| *k == u) {
            return fail(
                span,
                "name-unions-across",
                format!(
                    "a union crosses to the host as a variant, and a variant needs a name: `type Name = {}`",
                    def.name
                ),
            );
        }
        seen.push(key);
        for v in &def.variants {
            for (_, f) in self.t.fields(*v).iter().filter(|(n, _)| *n != def.tag) {
                self.crossing_in(f, span, seen)?;
            }
        }
        seen.pop();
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

    fn lits_crossing(&self, set: usize, span: Span) -> C<()> {
        if self.t.lits[set].name.is_some() {
            return Ok(());
        }
        fail(
            span,
            "name-unions-across",
            format!(
                "a string union crosses to the host as an enum, and an enum needs a name: `type Name = {}`",
                self.t.lits_shape(set)
            ),
        )
    }
}
