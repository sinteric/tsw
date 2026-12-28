use crate::types::{Ro, Seal, Shape, Ty};

use super::Check;
use super::accessors::getter;

pub(crate) fn unread(name: &str) -> String {
    let why = match name {
        "calendar" => "every date here is in the ISO calendar",
        "monthCode" => "a month is its number, `month`",
        _ => "a date with a time zone is a `Temporal.ZonedDateTime`",
    };
    format!("its `{name}` would not be read: {why}")
}

impl Check<'_> {
    fn another_form(&self, from: &Ty, to: &Ty) -> Option<String> {
        let how = if self.t.assignable(from, to) {
            "its elements are kept in another form there: copy it, `[...xs]`"
        } else if from.nil().is_some() && self.t.assignable(from.there(), to) {
            "a place of it may be `null`: `xs.filter((x) => x !== null)` is a list of those that are set"
        } else {
            return None;
        };
        Some(format!(" ({how})"))
    }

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
                self.another_form(a, b).or_else(|| self.why_not(a, b))
            }
            (Ty::Array(a, ..), Ty::Array(b, ..)) => {
                self.another_form(a, b).or_else(|| self.why_not(a, b))
            }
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
                    let how = self.t.how_to_tell(*u);
                    format!(" (only some members of it fit: {how} first)")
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
        let (name, want) = &self.t.field(to.0, j);
        let shown = |(st, r): (usize, Ro)| self.name(&Ty::Struct(st, r));
        if let Ty::Method(k) = want {
            return self.method_apart(from, name, *k);
        }
        let Some(i) = self.t.public_field(from.0, name) else {
            let class = self.t.structs[from.0].cls;
            if class.is_some_and(|c| self.t.class_method(c, &getter(name)).is_some()) {
                return Some(format!(
                    " (`{name}` is a getter of {} and a field there: ask for a method there, `{name}(): {}`)",
                    shown(from),
                    self.name(want)
                ));
            }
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
        let own = &self.t.field(from.0, i).1;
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

    fn method_apart(&self, from: (usize, Ro), name: &str, want: usize) -> Option<String> {
        let shown = |k| format!("`{name}{}`", self.name(&Ty::Method(k)));
        let of_class = Ty::Struct(from.0, from.1);
        let of = self.name(&of_class);
        let Some(class) = self.t.structs[from.0].cls else {
            let i = self.t.public_field(from.0, name);
            let own = i.map(|i| &self.t.field(from.0, i).1);
            return match own {
                None => Some(format!(" (it has no method `{name}`)")),
                Some(Ty::Fn(k) | Ty::Method(k)) => (!self.t.may_be_called_as(*k, want))
                    .then(|| format!(" (it needs {} and has {})", shown(want), shown(*k))),
                Some(t) => Some(format!(
                    " (it needs {}, and `{name}` is {} here)",
                    shown(want),
                    self.name(t)
                )),
            };
        };
        let own = self.t.class_method(class, name);
        Some(match own {
            None if self.t.class_method(class, &getter(name)).is_some() => format!(
                " (it needs {}, and `{name}` is a getter of {of}: write it as a method)",
                shown(want)
            ),
            None if self.t.field_named(from.0, name).is_some() => format!(
                " (it needs {}, and `{name}` is a field of {of}: write it as a method)",
                shown(want)
            ),
            None if self.has_generic(&of_class, name) => format!(
                " (it needs {}, and `{name}` is generic in {of}: write one that takes these types)",
                shown(want)
            ),
            None => format!(" (it has no method `{name}`)"),
            Some(m) if m.private => format!(" (`{name}` is private to {of})"),
            Some(m) => match m.sig {
                Some(k) if self.t.may_be_called_as(k, want) => {
                    if from.1 == Ro::Mut {
                        return None;
                    }
                    format!(" (it is readonly here, and `{name}` may change it)")
                }
                Some(k) => format!(" (it needs {} and has {})", shown(want), shown(k)),
                None => return None,
            },
        })
    }
}
