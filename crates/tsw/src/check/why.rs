use crate::types::{Ro, Seal, Shape, Ty};

use super::Check;

pub(crate) fn unread(name: &str) -> String {
    let why = match name {
        "calendar" => "every date here is in the ISO calendar",
        "monthCode" => "a month is its number, `month`",
        _ => "a date with a time zone is a `Temporal.ZonedDateTime`",
    };
    format!("its `{name}` would not be read: {why}")
}

impl Check<'_> {
    pub(crate) fn why_not(&self, from: &Ty, to: &Ty) -> Option<String> {
        match (from, to) {
            (Ty::Null(a, _), Ty::Null(b, _)) => self.why_not(a, b),
            (a, Ty::Null(b, _)) => self.why_not(a, b),
            (Ty::Array(a, _, k), Ty::Array(b, Seal::Open, w)) => {
                let read = Ty::Array(b.clone(), Seal::Read, w.clone());
                let fits = self
                    .t
                    .assignable(&Ty::Array(a.clone(), Seal::Read, k.clone()), &read);
                if fits {
                    let read = self.name(&read);
                    return Some(format!(
                        " (other elements could be put in the list there: take `{read}`)"
                    ));
                }
                self.why_not(a, b)
            }
            (Ty::Array(a, ..), Ty::Array(b, ..)) if self.t.assignable(a, b) => Some(
                " (its elements are kept in another form there: copy it, `[...xs]`)".to_owned(),
            ),
            (Ty::Array(a, ..), Ty::Array(b, ..)) => self.why_not(a, b),
            (Ty::Struct(a, _), Ty::Struct(b, _))
                if [a, b].iter().any(|st| self.t.structs[**st].own.is_some()) =>
            {
                None
            }
            (Ty::Struct(a, _), Ty::Struct(b, _)) if self.t.unread(*a, *b).is_some() => {
                let name = self.t.unread(*a, *b)?;
                Some(format!(" ({})", unread(name)))
            }
            (Ty::Struct(a, f), Ty::Struct(b, t)) if self.t.structs[*b].cls.is_none() => {
                (0..self.t.fields(*b).len()).find_map(|j| self.field_apart((*a, *f), (*b, *t), j))
            }
            (Ty::Union(u, _) | Ty::Cases(u, ..), Ty::Struct(..)) => {
                let fits = self.t.members(from).into_iter();
                let fits = fits.filter(|m| self.t.assignable(&Ty::Struct(*m, Ro::Mut), to));
                (fits.count() > 0).then(|| {
                    let tag = &self.t.unions[*u].tag;
                    format!(" (only some members of it fit: test `.{tag}` first)")
                })
            }
            _ => None,
        }
    }

    fn copy_shown(&self, st: usize) -> String {
        match self.t.structs[st].shape {
            Shape::Object => "{ ...x }".to_owned(),
            Shape::Tuple => self.tuple_copy("x", st),
        }
    }

    fn field_apart(&self, from: (usize, Ro), to: (usize, Ro), j: usize) -> Option<String> {
        let (name, want) = &self.t.fields(to.0)[j];
        let shown = |(st, r): (usize, Ro)| self.name(&Ty::Struct(st, r));
        let Some(i) = self.t.public_field(from.0, name) else {
            let copy = if self.t.left_out(to.0, j) {
                ", and an object is made with room for it: copy it, `{ ...x }`"
            } else {
                ""
            };
            return Some(match self.t.structs[to.0].shape {
                Shape::Object => format!(" (it has no field `{name}`{copy})"),
                Shape::Tuple => format!(
                    " (it is not a tuple of {} values)",
                    self.t.fields(to.0).len()
                ),
            });
        };
        let own = &self.t.fields(from.0)[i].1;
        let tuple = self.t.structs[to.0].shape == Shape::Tuple;
        let read = to.1 == Ro::Deep || self.t.field_kept(to.0, j);
        if self.t.stored_alike(own, want) && (read || self.t.same(own, want)) {
            let kept = !read && self.t.field_kept(from.0, i);
            if kept && tuple {
                return Some(format!(
                    " (it is readonly here: copy it, `{}`)",
                    self.copy_shown(to.0)
                ));
            }
            return kept.then(|| {
                format!(
                    " (`{name}` is readonly in {}: write `readonly {name}` in {} too)",
                    shown(from),
                    shown(to)
                )
            });
        }
        if read && !tuple && self.t.only_written(&own.deep(), &want.deep()) {
            return Some(format!(
                " (`{name}` is written {} here and {} there: write it readonly in {} too, or copy it)",
                self.name(own),
                self.name(want),
                self.name(&Ty::Struct(to.0, Ro::Mut))
            ));
        }
        if !read && !tuple && self.t.stored_alike(own, want) {
            return Some(format!(
                " (`{name}` could be set to {} there, and it is {} here: write `readonly {name}` in {})",
                self.name(want),
                self.name(own),
                shown(to)
            ));
        }
        let copy = if self.t.assignable(own, want) {
            format!(
                ", kept in another form: copy it, `{}`",
                self.copy_shown(to.0)
            )
        } else {
            String::new()
        };
        Some(format!(
            " (`{name}` is {} there and {} here{copy})",
            self.name(want),
            self.name(own)
        ))
    }
}
