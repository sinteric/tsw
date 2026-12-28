use std::collections::HashSet;
use std::rc::Rc;

use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_span::{GetSpan, Span};

use crate::CompileError;
use crate::ir::{Expr, Kind};
use crate::mixes::unfolded;
use crate::syntax::unparen;
use crate::types::{Nil, Rigid, Ty};

use super::equal::Pair;
use super::generic::{GenCx, GenKind};
use super::keyed::written_key;
use super::lends::Refused;
use super::objlit::key_name;
use super::params::Params;
use super::unknown::is_unknown;
use super::{C, Check, Input, fail};

pub(crate) const ELSEWHERE: &str = "";
pub(crate) const RULE: &str = "type-constraints";

#[derive(Default)]
pub(crate) struct Faults {
    all: Vec<CompileError>,
    within: Vec<Span>,
}

impl Faults {
    pub(crate) fn join(self, told: &mut Vec<CompileError>) {
        let within = |e: &CompileError| self.within.iter().any(|s| holds(*s, e));
        told.retain(|e| !within(e));
        told.extend(self.all);
    }
}

pub(super) fn holds(s: Span, e: &CompileError) -> bool {
    (s.start as usize..s.end as usize).contains(&(e.col - 1))
}

#[derive(Clone, Copy)]
enum Own<'s> {
    Fn(&'s str),
    Type(&'s str),
}

impl<'s> Check<'s> {
    pub(crate) fn faults_for_every_type(p: &'s Program<'s>, input: &Input<'s>) -> Faults {
        let (mut wide, mut refused) = (HashSet::new(), Refused::new());
        loop {
            let mut cx = Check::new(input, wide, refused);
            cx.rigid = true;
            if cx.declared(p).is_none() || !cx.diags.is_empty() {
                return Faults::default();
            }
            let own = cx.own_generics();
            for (one, _) in &own {
                let r = cx.for_every_type(*one);
                cx.told(r);
            }
            cx.around_local_generics();
            if !cx.again {
                let within = own.iter().map(|(_, s)| *s).chain(cx.local_generics());
                let within: Vec<Span> = within.collect();
                let kept = |e: &CompileError| within.iter().any(|s| holds(*s, e));
                cx.diags.retain(|e| e.rule != Some(ELSEWHERE) && kept(e));
                cx.drop_echoes();
                let within = within.into_iter();
                let within = within.filter(|s| cx.diags.iter().any(|e| holds(*s, e)));
                return Faults {
                    within: within.collect(),
                    all: cx.diags,
                };
            }
            (wide, refused) = (cx.wide, cx.readers.refused());
        }
    }

    fn local_generics(&self) -> impl Iterator<Item = Span> {
        let all = self.sharing.generics.iter().copied();
        all.filter(|s| !self.in_library(*s))
    }

    fn around_local_generics(&mut self) {
        let all: Vec<Span> = self.local_generics().collect();
        for at in 0..self.jobs.len() {
            let job = &self.jobs[at];
            let around = |code: Span| all.iter().any(|s| code.contains_inclusive(*s));
            if job.gcx.from.is_empty() && job.code_span().is_some_and(around) {
                self.run_from(at, at + 1);
            }
        }
    }

    fn run_from(&mut self, first: usize, until: usize) {
        let mut at = first;
        while at < self.jobs.len() {
            if at < until || self.jobs[at].for_every_type() {
                self.run_with_needs(at);
            }
            at += 1;
        }
    }

    fn own_generics(&self) -> Vec<(Own<'s>, Span)> {
        let of_instance = |ci: usize| self.inst_args.contains_key(&self.class_ty(ci));
        let fns = self.gfns.iter().filter(|(_, g)| !g.host);
        let fns = fns.filter(|(_, g)| !g.this.is_some_and(of_instance));
        let fns = fns.map(|(n, g)| (Own::Fn(n), g.code.span()));
        let types = self.gtypes.iter().filter_map(|(n, g)| match g.kind {
            GenKind::Res(_) => None,
            GenKind::Class(c) => Some((Own::Type(n), c.span)),
            GenKind::Iface(d) => Some((Own::Type(n), d.span)),
            GenKind::Alias(t) => Some((Own::Type(n), t.span())),
        });
        let from_params = |(one, span): (Own<'s>, Span)| {
            let g = match one {
                Own::Fn(n) => &self.gfns[n].params,
                Own::Type(n) => &self.gtypes[n].params,
            };
            let start = g.decl.map_or(span.start, |d| d.span.start.min(span.start));
            (one, Span::new(start, span.end))
        };
        let mut all: Vec<_> = fns.chain(types).map(from_params).collect();
        all.retain(|(_, span)| !self.in_library(*span));
        all.sort_unstable_by_key(|(_, span)| span.start);
        all
    }

    fn for_every_type(&mut self, one: Own<'s>) -> C<()> {
        let first = self.jobs.len();
        match one {
            Own::Fn(n) => {
                let g = self.gfns[n].clone();
                let args = self.rigid_params(n, &g.params, g.code.span())?;
                self.inst_fn(n, args, g.code.span())?;
            }
            Own::Type(n) => {
                let g = self.gtypes[n].clone();
                let at = match g.kind {
                    GenKind::Class(c) => c.span,
                    GenKind::Iface(d) => d.span,
                    GenKind::Alias(t) => t.span(),
                    GenKind::Res(_) => unreachable!("the host's types have no bodies"),
                };
                let args = self.rigid_params(n, &g.params, at)?;
                let made = self.inst_type(n, args, at)?;
                self.run_from(first, self.jobs.len());
                self.methods_for_every_type(&made);
                return Ok(());
            }
        }
        self.run_from(first, self.jobs.len());
        Ok(())
    }

    fn methods_for_every_type(&mut self, made: &Ty) {
        let Some(class) = self.t.class_of(made) else {
            return;
        };
        let own = Rc::clone(&self.t.classes[class]);
        for m in &own.generics {
            let r = self.for_every_type(Own::Fn(self.method_key(class, &m.name)));
            self.told(r);
        }
    }

    pub(crate) fn rigid_params(&mut self, n: &'s str, params: &Params<'s>, at: Span) -> C<Vec<Ty>> {
        let named = |p: &&str| Rigid::Named((*p).to_owned(), at.start);
        let own = params.names.iter().take(params.own()).map(named);
        let own: Vec<Ty> = own.map(|r| self.t.rigid(r, None)).collect();
        let args: Vec<Ty> = own
            .into_iter()
            .chain(params.around.iter().cloned())
            .collect();
        self.for_all = Some((n, args.clone()));
        self.asks_wait = true;
        let bound = self.rigid_bounds(params, &args);
        self.asks_wait = false;
        bound?;
        self.asked(0, Ok(args))
    }

    fn rigid_bounds(&mut self, params: &Params<'s>, args: &[Ty]) -> C<()> {
        let subst = params.names.iter().copied().zip(args.iter().cloned());
        let inside = GenCx {
            subst: subst.collect(),
            ..GenCx::default()
        };
        for (i, t) in args.iter().enumerate() {
            if let Some(needs) = params.needs(i) {
                let bound = self.in_gen(inside.clone(), |s| s.need_type(needs))?;
                if bound != Ty::Unknown {
                    self.t.bind(t, bound);
                }
            }
        }
        for i in 0..args.len() {
            if let (Some(needs), Some(other)) = (params.needs(i), params.otherwise(i)) {
                self.in_gen(inside.clone(), |s| {
                    let (need, t) = (s.resolve(needs)?, s.resolve(other)?);
                    s.meets_need(params.names[i], &t, &need, other.span())
                })?;
            }
        }
        Ok(())
    }
}

impl<'s> Check<'s> {
    pub(crate) fn apparent(&self, x: Expr) -> Expr {
        let ty = match self.rigid {
            true => unfolded(&self.t.bound(&x.ty)),
            false => unfolded(&x.ty),
        };
        Expr { ty, ..x }
    }

    pub(crate) fn testable(&self, x: Expr) -> Expr {
        match self.t.bound(&x.ty) {
            Ty::Null(..) => self.holding(x),
            _ => self.apparent(x),
        }
    }

    pub(crate) fn holding(&self, x: Expr) -> Expr {
        if is_unknown(&x.ty) {
            return self.apparent(x);
        }
        if x.ty.nil().is_some() || matches!(x.ty, Ty::NullLit | Ty::Never | Ty::Void) {
            return x;
        }
        match self.t.bound(&x.ty) {
            Ty::Null(t, n) => {
                let ty = self.t.part_of(&x.ty, *t).or(Some(n));
                Expr { ty, ..x }
            }
            Ty::Param(p) if self.t.is_made(p, "NonNullable") => x,
            Ty::Param(_) => {
                let ty = self.t.there(&x.ty).or_null();
                Expr { ty, ..x }
            }
            _ if self.in_instance() => {
                let known = x.known.clone();
                let want = x.ty.clone().or_null();
                self.convert(x, &want).with(known)
            }
            _ => x,
        }
    }

    pub(crate) fn nothing_of(&self, whole: &Ty) -> Ty {
        match whole.there() {
            t @ Ty::Param(_) if self.t.any_type(t) => t.clone(),
            Ty::Param(_) => Ty::NullLit,
            _ => Ty::Never,
        }
    }

    pub(crate) fn any_type<T>(&self, t: &Ty, lacks: &str, needs: &str, span: Span) -> C<T> {
        let name = self.name(t);
        fail(
            span,
            RULE,
            format!(
                "`{name}` may be any type, so it may be one that {lacks}: say what it needs, `<{name} extends {needs}>`"
            ),
        )
    }

    pub(crate) fn has_name(&self, t: &Ty, name: &str, span: Span) -> C<()> {
        if !matches!(t, Ty::Param(_)) {
            return Ok(());
        }
        let needs = format!("{{ {name}: ... }}");
        self.any_type(t, &format!("has no `{name}`"), &needs, span)
    }

    pub(crate) fn any_order(&self, l: &Ty, r: &Ty) -> bool {
        let kinds = matches!(self.t.bound(l), Ty::Param(_) | Ty::Mix(..));
        matches!(l, Ty::Param(_)) && l == r && kinds
    }

    pub(crate) fn asked_for(&self, t: &Ty, e: &'s Expression<'s>) -> C<()> {
        if !self.t.is_left(t) {
            return Ok(());
        }
        let part = self.t.bound(t);
        let (text, name) = (self.text(e.span()), self.name(part.there()));
        let words = self.t.words(part.there());
        let word = words.first().copied().unwrap_or("object");
        fail(
            e.span(),
            RULE,
            format!(
                "`{text}` is known to be {name} only because the other kinds are ruled out, which is not enough to calculate with it, as in TypeScript: ask for it, `typeof {text} === \"{word}\"`, or hold it first, `const n: {name} = {text};`"
            ),
        )
    }

    pub(crate) fn no_sum<T>(&self, t: &Ty, span: Span) -> C<T> {
        self.any_type(t, "is no number", "number", span)
    }

    pub(crate) fn one_compared(&self, b: &Pair<'s>, l: &Expr, r: &Expr) -> C<Ty> {
        let (x, y) = (self.t.bound(&l.ty), self.t.bound(&r.ty));
        let named = |t: &Ty| matches!(t, Ty::Param(_));
        if named(x.there()) && named(y.there()) && !self.t.alike(&l.ty, &r.ty) {
            return fail(
                b.span,
                "comparable-values",
                format!(
                    "cannot compare {} with {}",
                    self.name(&l.ty),
                    self.name(&r.ty)
                ),
            );
        }
        Ok(if named(x.there()) { y } else { x }.there().clone())
    }

    pub(crate) fn rigid_at(
        &mut self,
        on: &Ty,
        key: &'s Expression<'s>,
        span: Span,
    ) -> C<Option<Ty>> {
        let held = self.t.bound(on);
        let keyed =
            matches!(on, Ty::Param(_)) || self.has_keys(&held) || self.t.record(&held).is_some();
        if !self.rigid || !keyed || written_key(key).is_some() {
            return Ok(None);
        }
        let Some(key) = self.tried(|s| s.expr(key, None)) else {
            return Ok(None);
        };
        if let Some(value) = self.rigid_value(on, &key.ty) {
            return Ok(Some(value));
        }
        if key.num().is_some() && self.t.numbered_record(on) {
            return fail(
                key.span,
                super::operators::KEYS_RULE,
                format!(
                    "`{}` may not be a key of {}: read it with a key of the type that the record names",
                    self.text(key.span),
                    self.name(on)
                ),
            );
        }
        if !matches!(key.ty, Ty::Param(_)) {
            return Ok(None);
        }
        self.rigid_index(on, &key.ty, (key.span, span)).map(Some)
    }

    pub(crate) fn keys_only(&self, on: &Ty, name: &str, span: Span) -> C<()> {
        let Ty::Param(p) = on else { return Ok(()) };
        match self.t.param(*p).rigid {
            Rigid::Made(kind, args) if name != "keys" && kind == "Record" => fail(
                span,
                RULE,
                format!(
                    "TypeScript does not know what `Object.{name}` gives for {}: take the record as `Record<string, {}>`",
                    self.name(on),
                    self.name(&args[1])
                ),
            ),
            _ => Ok(()),
        }
    }

    fn is_utility(&self, want: &Ty, kind: &str) -> bool {
        let Ty::Param(p) = want.there() else {
            return false;
        };
        matches!(&self.t.param(*p).rigid, Rigid::Made(name, _) if name == kind)
    }

    pub(crate) fn any_record(&self, e: &Expression<'_>, want: &Ty) -> bool {
        let empty =
            matches!(unparen(e), Expression::ObjectExpression(o) if o.properties.is_empty());
        empty && self.is_utility(want, "Record")
    }

    fn rigid_value(&self, on: &Ty, key: &Ty) -> Option<Ty> {
        let Ty::Param(p) = on else { return None };
        match self.t.param(*p).rigid {
            Rigid::Made(name, args) if name == "Record" => {
                self.t.assignable(key, &args[0]).then(|| args[1].clone())
            }
            Rigid::Made(name, args) if name == "Readonly" => {
                Some(self.rigid_value(&args[0], key)?.deep())
            }
            Rigid::Made(name, args) if name == "Partial" => {
                let value = self.rigid_value(&args[0], key)?;
                Some(value.or(Some(Nil::Missing)))
            }
            _ => None,
        }
    }

    pub(crate) fn rigid_index(&mut self, on: &Ty, key: &Ty, at: (Span, Span)) -> C<Ty> {
        if let Some(value) = self.rigid_value(on, key) {
            return Ok(value);
        }
        let keys = self.t.rigid(Rigid::Keys(on.clone()), None);
        let named = self.t.assignable(key, &keys);
        let (whole, one) = (self.t.bound(on), self.t.bound(key));
        let known = !self.t.any_type(on) && !self.t.any_type(key);
        let bound = match known {
            true if named => self.tried(|s| s.type_at(&whole, &one, at)),
            true => Some(self.type_at(&whole, &one, at)?),
            false => None,
        };
        if bound.is_none() && !named {
            return self.no_key(on, key, at.0);
        }
        Ok(self.t.rigid(Rigid::At(on.clone(), key.clone()), bound))
    }

    pub(crate) fn rigid_object(
        &mut self,
        o: &'s ObjectExpression<'s>,
        want: Option<&Ty>,
    ) -> C<Option<Expr>> {
        if let Some(want) =
            want.filter(|t| o.properties.is_empty() && self.is_utility(t, "Partial"))
        {
            return Ok(Some(Expr::new(Kind::Null, want.clone(), o.span)));
        }
        let Some(ObjectPropertyKind::SpreadProperty(first)) = o.properties.first() else {
            return Ok(None);
        };
        if !self.rigid || matches!(unparen(&first.argument), Expression::ObjectExpression(_)) {
            return Ok(None);
        }
        let Some(x) = self.tried(|s| s.expr(&first.argument, None)) else {
            return Ok(None);
        };
        let whole = x.ty;
        if !matches!(whole, Ty::Param(_)) {
            return Ok(None);
        }
        for p in o.properties.iter().skip(1) {
            match p {
                ObjectPropertyKind::SpreadProperty(s) => self.rigid_spread(&whole, &s.argument)?,
                ObjectPropertyKind::ObjectProperty(p) => {
                    let want = match key_name(&p.key).filter(|_| !p.key.is_computed()) {
                        Some(name) => self.rigid_field(&whole, name, p.span)?,
                        None => {
                            let key = p.key.as_expression();
                            let want = key.map(|k| self.rigid_at(&whole, k, p.span));
                            match want.transpose()?.flatten() {
                                Some(want) => want,
                                None => return Ok(None),
                            }
                        }
                    };
                    self.expr_as(&p.value, &want)?;
                }
                ObjectPropertyKind::MethodProperty(_) => return Ok(None),
            }
        }
        Ok(Some(Expr::new(Kind::Null, whole, o.span)))
    }

    fn rigid_spread(&mut self, whole: &Ty, e: &'s Expression<'s>) -> C<()> {
        let mut x = self.spread_value(e, None)?;
        x.ty = x.ty.there().clone();
        let partial = Rigid::Made("Partial".to_owned(), vec![whole.clone()]);
        let partial = self.t.rigid(partial, None);
        if self.t.assignable(&x.ty, &partial) {
            return Ok(());
        }
        let own = self.t.bound(&x.ty);
        let Ty::Struct(st, _) = own else {
            return self.convertible(x, whole, e.span());
        };
        for (name, t) in self.t.fields(st).to_vec() {
            let want = self.rigid_field(whole, &name, e.span())?;
            let given = match self.t.field_named(st, &name) {
                Some(i) if self.t.left_out(st, i) => t.there().clone(),
                _ => t,
            };
            if !self.t.assignable(&given, &want) {
                return self.convertible(x, whole, e.span());
            }
        }
        Ok(())
    }

    fn convertible(&self, x: Expr, whole: &Ty, span: Span) -> C<()> {
        self.fit(x, whole, span).map(|_| ())
    }

    fn rigid_field(&self, whole: &Ty, name: &str, span: Span) -> C<Ty> {
        let bound = self.t.bound(whole);
        self.has_name(&bound, name, span)?;
        let named = match &bound {
            Ty::Struct(st, _) => self.t.type_of_field(*st, name).cloned(),
            _ => None,
        };
        match named {
            Some(t) => Ok(t),
            None => fail(
                span,
                RULE,
                format!(
                    "nothing says that `{}` has a field `{name}`: add it to what it extends, or write the fields of the result out",
                    self.name(whole)
                ),
            ),
        }
    }

    pub(crate) fn rigid_made(&self, name: &str, args: Vec<Ty>, bound: Option<Ty>) -> Ty {
        self.t.rigid(Rigid::Made(name.to_owned(), args), bound)
    }
}
