use oxc_ast::ast::{CallExpression, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;

use crate::ir::{Expr, Kind, Piece};
use crate::syntax::{ident_of, unparen};
use crate::types::{Nil, Ty};

use super::flow::Fact;
use super::held::Held;
use super::objlit::key_name;
use super::written::{MAX_DEPTH, literal, value_in};
use super::{C, Check};

pub(crate) const LISTS: [&str; 3] = ["keys", "values", "entries"];

fn place(name: &str) -> Option<u32> {
    let at: u32 = name.parse().ok()?;
    (at < u32::MAX && at.to_string() == name).then_some(at)
}

impl<'s> Check<'s> {
    fn constant_value(
        &mut self,
        e: &'s Expression<'s>,
        depth: usize,
    ) -> C<Option<&'s Expression<'s>>> {
        let next = match value_in(e) {
            _ if depth > MAX_DEPTH => return Ok(None),
            Expression::Identifier(id) => {
                if self.lookup(id)?.is_some() {
                    return Ok(None);
                }
                let Some(k) = self.const_named(id.name.as_str(), id.span)? else {
                    return Ok(None);
                };
                self.consts[k].as_ref().map(|def| def.init)
            }
            Expression::StaticMemberExpression(m) => {
                let on = self.constant_value(&m.object, depth + 1)?;
                on.and_then(literal)
                    .and_then(|o| self.field_written(o, m.property.name.as_str(), 0))
            }
            other => return Ok((depth > 0).then_some(other)),
        };
        match next {
            Some(e) => self.constant_value(e, depth + 1),
            None => Ok(None),
        }
    }

    fn constant_names(&mut self, o: &'s ObjectExpression<'s>) -> C<Option<Vec<&'s str>>> {
        let mut names: Vec<&'s str> = vec![];
        for p in &o.properties {
            let new = match p {
                ObjectPropertyKind::ObjectProperty(p) => key_name(&p.key).map(|n| vec![n]),
                ObjectPropertyKind::MethodProperty(_) => None,
                ObjectPropertyKind::SpreadProperty(s) => {
                    match self.constant_value(&s.argument, 1)?.and_then(literal) {
                        Some(o) => self.constant_names(o)?,
                        None => None,
                    }
                }
            };
            let Some(new) = new else {
                return Ok(None);
            };
            for name in new {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names.sort_by_key(|n| place(n).unwrap_or(u32::MAX));
        Ok(Some(names))
    }

    pub(crate) fn lists_constant(&self, c: &'s CallExpression<'s>) -> Option<&'s Expression<'s>> {
        let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
            return None;
        };
        let object = ident_of(&m.object) == Some("Object") && !self.named_here("Object");
        let [on] = &c.arguments[..] else {
            return None;
        };
        (object && LISTS.contains(&m.property.name.as_str())).then(|| on.as_expression())?
    }

    pub(crate) fn constant_listed(
        &mut self,
        (name, on): (&str, &Ty),
        e: &'s Expression<'s>,
        c: &'s CallExpression<'s>,
        exp: Option<&Ty>,
    ) -> C<Option<Expr>> {
        let plain = matches!(on, Ty::Struct(st, _) if self.t.plain_struct(*st));
        let value = if plain {
            self.constant_value(e, 0)?
        } else {
            None
        };
        let Some(literal) = value.and_then(literal) else {
            return Ok(None);
        };
        let Some(names) = self.constant_names(literal)?.filter(|n| !n.is_empty()) else {
            return Ok(None);
        };
        let whole = self.keys_of(on, "keyof", c.span)?;
        let set = self.t.lit_set(whole);
        let at = names.iter().map(|n| self.t.lit_index(set, n));
        let Some(at) = at.collect::<Option<Vec<usize>>>() else {
            return Ok(None);
        };
        let keys = at.into_iter();
        let keys = keys.map(|k| Expr::new(Kind::Lit(k), Ty::Lits(set), c.span));
        let keys: Vec<Expr> = keys.collect();
        let el = match exp.map(Ty::there) {
            Some(Ty::Array(el, ..)) if !self.t.open(el) => Some((**el).clone()),
            _ => None,
        };
        let (all, el) = match name {
            "keys" => (keys, Fact::bare(self.wanted(el, Ty::Lits(set)))),
            "values" => self.constant_values(&names, e, el)?,
            _ => {
                let pair = el.as_ref().and_then(|t| self.t.tuple(t));
                let pair = pair.map(|(st, _)| self.t.fields(st));
                let part = |i: usize| pair.and_then(|f| Some(f.get(i)?.1.clone()));
                let (key, value) = (part(0), part(1));
                let key = self.wanted(key, Ty::Lits(set));
                let (values, own) = self.constant_values(&names, e, value)?;
                let mut pairs = vec![];
                for (k, v) in keys.into_iter().zip(values) {
                    let mut v = v;
                    v.known.clone_from(&own.known);
                    pairs.push(self.made_tuple(vec![self.convert(k, &key), v], c.span));
                }
                let ty = pairs[0].ty.clone();
                (pairs, Fact::bare(ty))
            }
        };
        let all = all.into_iter().map(|x| Piece::One(self.convert(x, &el.ty)));
        let all = all.collect();
        Ok(Some(Expr::new(Kind::Array(all), el.list(), c.span)))
    }

    fn wanted(&self, want: Option<Ty>, own: Ty) -> Ty {
        want.filter(|t| self.t.assignable(&own, t)).unwrap_or(own)
    }

    fn constant_values(
        &mut self,
        names: &[&str],
        e: &'s Expression<'s>,
        want: Option<Ty>,
    ) -> C<(Vec<Expr>, Fact)> {
        let mut values = vec![];
        for name in names {
            let on = self.expr(e, None)?;
            let x = self.member(on, name, e.span())?;
            let x = match &x.ty {
                Ty::Null(t, Nil::Missing) => {
                    let ty = (**t).clone();
                    let known = x.known.clone();
                    Expr::new(Kind::Narrow(Box::new(x), false), ty, e.span()).with(known)
                }
                _ => x,
            };
            values.push(if x.ty == Ty::NullLit {
                x
            } else {
                self.own_type(x)?
            });
        }
        let goes = |t: &Ty| values.iter().all(|x| self.t.assignable(&x.ty, t));
        if let Some(ty) = want.filter(goes) {
            let all = values.into_iter().map(|x| self.convert(x, &ty));
            return Ok((all.collect(), Fact::bare(ty)));
        }
        let parts: Vec<Fact> = values.iter().map(Fact::of).collect();
        let (all, ty) = match self.one_type_of_parts(&parts) {
            Some(ty) => {
                let all = values.into_iter().map(|x| self.convert(x, &ty));
                (all.collect(), ty)
            }
            None => self.one_type_for(values, names, (e, e.span()))?,
        };
        let mut held = Held::default();
        for x in &all {
            held.add(self, self.exact(&ty, x));
        }
        Ok((all, held.all(self, Fact::bare(ty))))
    }
}
