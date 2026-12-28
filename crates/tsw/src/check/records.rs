use oxc_ast::ast::{
    CallExpression, Expression, ObjectExpression, ObjectProperty, ObjectPropertyKind, PropertyKey,
    StaticMemberExpression, TSIndexSignature, TSSignature, TSType, TSTypeName, UnaryExpression,
    UnaryOperator,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Lib, Piece, Place, Stmt, StmtKind, Target};
use crate::known::Value;
use crate::syntax::{ident_of, unparen};
use crate::types::{Nil, Num, Own, Ro, Ty};

use super::assign::{Gives, Spot, To};
use super::calls::plain_call;
use super::consts::not_constant;
use super::flow::{Fact, Path};
use super::json::number_made;
use super::library::Called;
use super::numbers::int_literal;
use super::objlit::key_name;
use super::rest::Args;
use super::targs::bare;
use super::widen::Origin;
use super::{C, Check, fail, fail_fix};

const KEYS_RULE: &str = "record-keys";
const FORM_RULE: &str = "known-type-form";
pub(crate) const RECORD: &str = "Record";
pub(crate) const TABLE: &str = "Map";
const PARTIAL: &str = "Partial";
const KEYED: &str = "Keyed";
pub(crate) const RECORDS: [&str; 3] = [RECORD, PARTIAL, KEYED];

pub(crate) fn sole_index<'s>(members: &'s [TSSignature<'s>]) -> Option<&'s TSIndexSignature<'s>> {
    match members {
        [TSSignature::TSIndexSignature(one)] => Some(one),
        _ => None,
    }
}

pub(crate) fn number_key(k: &PropertyKey<'_>) -> Option<f64> {
    match k {
        PropertyKey::StaticNumericLiteral(n) | PropertyKey::NumericLiteral(n) => Some(n.value),
        PropertyKey::UnaryExpression(u) if u.operator == UnaryOperator::UnaryNegation => {
            int_literal(&u.argument).map(|v| -v)
        }
        _ => None,
    }
}

fn list_of(t: &Ty, all: Vec<Expr>, span: Span) -> Expr {
    let kind = Kind::Array(all.into_iter().map(Piece::One).collect());
    Expr::new(kind, Ty::arr(t.clone()), span)
}

#[derive(Default)]
struct Run {
    keys: Vec<Expr>,
    values: Vec<Expr>,
}

struct Making {
    own: Own,
    made: Option<Expr>,
    run: Run,
    names: Vec<String>,
    whole: bool,
    span: Span,
}

fn making(own: &Own, part: &'static str) -> (&'static str, &'static str) {
    match (own.kind == KEYED, part) {
        (true, "set") => (KEYED, "_set"),
        (true, "with") => (KEYED, "_with"),
        (true, "over") => (KEYED, "_over"),
        (true, "some") => (KEYED, "_some"),
        (true, _) => (KEYED, "_copy"),
        (_, "set") => ("Map", "set"),
        (_, "with") => (RECORD, "_with"),
        (_, "all") => (RECORD, "_all"),
        (_, "over") => (RECORD, "_over"),
        (_, "new") => ("Map", "_new"),
        _ => ("Map", "_copy"),
    }
}

impl<'s> Check<'s> {
    pub(crate) fn record_ref(
        &mut self,
        n: &str,
        args: &'s [TSType<'s>],
        span: Span,
    ) -> C<Option<Ty>> {
        if !self.free_name(n) {
            return Ok(None);
        }
        match (n, args) {
            (RECORD, [k, v]) => {
                let (key, value) = (self.resolve(k)?, self.resolve(v)?);
                self.record_type(key, value, k.span()).map(Some)
            }
            (RECORD, _) => fail(
                span,
                "type-argument-count",
                "write `Record<string, i64>`, with the type of the keys and of the values",
            ),
            _ => Ok(None),
        }
    }

    pub(crate) fn part_of_record(&mut self, whole: &'s TSType<'s>) -> C<Option<Ty>> {
        let TSType::TSTypeReference(r) = bare(whole) else {
            return Ok(None);
        };
        let named = matches!(&r.type_name, TSTypeName::IdentifierReference(id)
            if id.name == RECORD && self.free_name(RECORD));
        let args = r.type_arguments.as_ref().filter(|_| named);
        let Some([key, value]) = args.map(|a| &a.params[..]) else {
            return Ok(None);
        };
        match self.resolve(key)? {
            key @ Ty::Forms(_) => {
                let value = self.resolve(value)?;
                self.partial_of(vec![key, value], r.span).map(Some)
            }
            _ => Ok(None),
        }
    }

    pub(crate) fn partial_record(&mut self, whole: &Ty, span: Span) -> C<Ty> {
        let own = self.t.record(whole.there()).expect("a record");
        let made = self.partial_of(own.args, span)?;
        let made = if whole.readonly() { made.deep() } else { made };
        Ok(made.or(whole.nil()))
    }

    fn partial_of(&mut self, args: Vec<Ty>, span: Span) -> C<Ty> {
        if args[1].nil().is_some() {
            return fail(
                span,
                "one-missing-value",
                format!(
                    "a key may be left out of {}, and its value may be `null` too: keep one of them, `Record<K, V | null>` or `Partial<Record<K, V>>`",
                    Self::note_record(PARTIAL, [&args[0], &args[1]].map(|t| self.name(t)))
                        .expect("a record")
                ),
            );
        }
        self.record_kind(PARTIAL, args, span)
    }

    pub(crate) fn index_type(&mut self, ix: &'s TSIndexSignature<'s>) -> C<Ty> {
        let (key, value) = (&ix.parameter, &ix.type_annotation);
        let key = self.resolve(&key.type_annotation.type_annotation)?;
        let value = self.resolve(&value.type_annotation)?;
        if !self.gtypes.contains_key("tsw$Record") {
            let (key, value) = (self.name(&key), self.name(&value));
            return fail(
                ix.span,
                FORM_RULE,
                format!("write it as `Record<{key}, {value}>`"),
            );
        }
        let made = self.record_type(key, value, ix.parameter.span)?;
        Ok(if ix.readonly { made.deep() } else { made })
    }

    pub(crate) fn record_type(&mut self, key: Ty, value: Ty, span: Span) -> C<Ty> {
        super::resolve::array_of(value.clone(), span)?;
        let kind = match &key {
            Ty::Str => RECORD,
            Ty::Forms(all) if all.all_open() => RECORD,
            Ty::Lits(_) => KEYED,
            Ty::Nums(n, _) if !n.is_float() => KEYED,
            Ty::Param(_) if self.t.keys_of_records(&key) => {
                let bound = self.record_type(Ty::Str, value.clone(), span)?;
                return Ok(self.rigid_made(RECORD, vec![key, value], Some(bound)));
            }
            t => {
                let shown = self.name(t);
                let instead = match t {
                    Ty::Num(_) | Ty::Nums(..) => {
                        format!(": use `Map<{shown}, {}>`", self.name(&value))
                    }
                    Ty::Forms(_) => format!(
                        ", since a text named in it would always be there and one of a form not: write `Partial<Record<{shown}, {}>>`",
                        self.name(&value)
                    ),
                    _ => String::new(),
                };
                return fail(
                    span,
                    KEYS_RULE,
                    format!(
                        "the keys of a `Record` are strings, a string union, a text type or a union of whole numbers, not {shown}{instead}"
                    ),
                );
            }
        };
        self.record_kind(kind, vec![key, value], span)
    }

    pub(crate) fn record_kind(&mut self, kind: &str, args: Vec<Ty>, span: Span) -> C<Ty> {
        let name = self.own_name(kind);
        self.inst_type(name, args, span)
    }

    fn own_name(&self, kind: &str) -> &'s str {
        let name = format!("{}{kind}", crate::library::PREFIX);
        let found = self.gtypes.get_key_value(name.as_str());
        found.map(|(n, _)| *n).expect("a use of `Record` brings it")
    }

    pub(crate) fn note_record(kind: &str, args: [String; 2]) -> Option<String> {
        let [k, v] = args;
        let whole = format!("Record<{k}, {v}>");
        match kind {
            RECORD | KEYED => Some(whole),
            PARTIAL => Some(format!("Partial<{whole}>")),
            _ => None,
        }
    }

    pub(crate) fn record_here(&self, t: &Ty, span: Span) -> Option<Own> {
        self.t.record(t).filter(|_| !self.in_library(span))
    }

    fn record_call(
        &mut self,
        name: (&str, &str),
        own: &Own,
        args: Vec<Expr>,
        span: Span,
    ) -> C<Expr> {
        let making = name.1.starts_with('_') || name.1 == "set";
        let found = self.library_fn(name.0, name.1);
        let Some(found) = found.filter(|_| making || !self.in_const) else {
            return not_constant(span);
        };
        let target = self.inst_fn(found, own.args.clone(), span)?;
        let sig = self.target_sig(target);
        let gives = self.result_of(target)?;
        let Target::Func(func) = target else {
            unreachable!("the library is part of the program")
        };
        let args = args.into_iter().zip(&sig.params);
        let args = args.map(|(x, p)| match self.t.record(&x.ty) {
            Some(_) => Expr { ty: p.clone(), ..x },
            None => self.convert(x, p),
        });
        let args = args.collect();
        Ok(Expr::new(Kind::Call(func, args), gives.ty, span))
    }

    fn held_list(&self, on: Expr, span: Span) -> Expr {
        let Ty::Struct(st, ro) = on.ty else {
            unreachable!("a record is a struct")
        };
        let at = self
            .t
            .field_named(st, "held")
            .expect("a record holds values");
        let ty = self.t.field(st, at).1.clone();
        let ty = if ro == Ro::Mut { ty } else { ty.deep() };
        Expr::new(Kind::Field(Box::new(on), at), ty, span)
    }

    fn rank(own: &Own, key: Expr) -> Expr {
        let span = key.span;
        let key = key.for_key(&own.args[0]);
        Expr::new(Kind::Lib(Lib::Rank, vec![key]), Ty::I64, span)
    }

    pub(crate) fn record_at(&mut self, own: &Own, on: Expr, key: Expr, span: Span) -> C<Expr> {
        let value = own.args[1].clone();
        if own.kind == KEYED {
            let args = vec![self.held_list(on, span), Self::rank(own, key)];
            return Ok(Expr::new(Kind::Lib(Lib::At, args), value, span));
        }
        let nil = if own.kind == PARTIAL {
            Nil::Missing
        } else {
            if value.nil().is_none() {
                self.assumed_there.insert(span);
            }
            Nil::Null
        };
        let x = self.record_call(("Map", "get"), own, vec![on, key], span)?;
        Ok(Expr {
            ty: value.or(Some(nil)),
            ..x
        })
    }

    pub(crate) fn record_key(&mut self, own: &Own, e: &'s Expression<'s>) -> C<Expr> {
        let key = &own.args[0];
        let x = self.expr(e, Some(key))?;
        if let (Ty::Str, Ty::Num(_)) = (key, &x.ty) {
            let text = format!("`${{{}}}`", self.text(e.span()));
            return fail_fix(
                e.span(),
                KEYS_RULE,
                format!(
                    "the keys of this record are strings: write {text}, or use a `Map` with keys of {}",
                    self.name(&x.ty)
                ),
                Some((e.span(), text)),
            );
        }
        self.fit(x, key, e.span())
    }

    pub(crate) fn record_name(&self, on: &Ty, own: &Own, name: &str, span: Span) -> C<Expr> {
        match &own.args[0] {
            t if !self.t.takes_key(t, name) => fail(
                span,
                "known-field",
                format!("{} has no `{name}`", self.name(on)),
            ),
            Ty::Lits(set) => self.lit_const(*set, name, span),
            Ty::Nums(n, _) => {
                let one = name.parse().map(Value::num).expect("one of its numbers");
                Ok(number_made(*n, &one, span))
            }
            _ => Ok(Expr::new(Kind::Str(name.to_owned()), Ty::Str, span)),
        }
    }

    pub(crate) fn entry_asked(&self, own: &Own, name: &str, span: Span) -> C<Ty> {
        match &own.args[0] {
            t if !self.t.takes_key(t, name) => fail(
                span,
                "known-field",
                format!("{} has no `{name}`", self.record_shown(own)),
            ),
            _ => Ok(own.args[1].clone()),
        }
    }

    pub(crate) fn keys_missing(&self, own: &Own, given: &dyn Fn(&str) -> bool) -> Option<String> {
        let mut all = self.t.key_names(&own.args[0])?.into_iter();
        all.find(|n| own.kind == KEYED && !given(n))
    }

    pub(crate) fn record_member(&mut self, own: &Own, on: Expr, name: &str, span: Span) -> C<Expr> {
        let key = self.record_name(&on.ty, own, name, span)?;
        self.record_at(own, on, key, span)
    }

    pub(crate) fn record_spot(
        &self,
        own: &Own,
        (on, key): (Expr, Expr),
        from: Origin<'s>,
        path: Option<Path<'s>>,
    ) -> Spot<'s> {
        let span = on.span;
        let place = if own.kind == KEYED {
            Place::Index(self.held_list(on, span), Self::rank(own, key))
        } else {
            Place::Index(on, key)
        };
        Spot {
            place: To::Place(place),
            to: Fact::bare(own.args[1].clone()),
            from: Some(from),
            path,
            of_this: None,
            element: true,
            touches: vec![],
        }
    }

    pub(crate) fn record_set(&mut self, (on, key): (Expr, Expr), x: Expr) -> C<StmtKind> {
        let own = self.t.record(&on.ty).expect("a record");
        let span = on.span;
        let set = self.record_call(("Map", "set"), &own, vec![on, key, x], span)?;
        Ok(StmtKind::Expr(set))
    }

    pub(crate) fn no_bump<T>(
        &self,
        spot: &Spot<'s>,
        (op, by): (&str, &str),
        gives: Gives,
        span: Span,
    ) -> C<T> {
        let To::Place(Place::Index(on, key)) = &spot.place else {
            unreachable!("a record is changed by its key")
        };
        let place = if key.span.start == on.span.start {
            self.text(key.span).to_owned()
        } else {
            format!("{}]", self.text(Span::new(on.span.start, key.span.end)))
        };
        let start = match spot.to.ty.there() {
            Ty::Str => "\"\"",
            _ => "0",
        };
        if gives == Gives::Old {
            return fail(
                span,
                "index-is-nullable",
                format!(
                    "`{place}` may not be there yet: read it first, `const now = {place} ?? {start};`, and then set it"
                ),
            );
        }
        let whole = format!("{place} = ({place} ?? {start}) {op} {by}");
        let whole = match self.src[..span.start as usize].ends_with('(') || gives == Gives::Nothing
        {
            true => whole,
            false => format!("({whole})"),
        };
        fail_fix(
            span,
            "index-is-nullable",
            format!("`{place}` may not be there yet: say what it starts from, `{whole}`"),
            Some((span, whole)),
        )
    }

    pub(crate) fn record_delete(
        &mut self,
        u: &'s UnaryExpression<'s>,
        out: &mut Vec<Stmt>,
    ) -> C<bool> {
        let object = match unparen(&u.argument) {
            Expression::StaticMemberExpression(m) => &m.object,
            Expression::ComputedMemberExpression(c) => &c.object,
            _ => return Ok(false),
        };
        let on = self.expr(object, None)?;
        let Some(own) = self.t.record(&on.ty) else {
            return Ok(false);
        };
        self.change_ok(object)?;
        self.writable(object, &on.ty)?;
        if own.kind == KEYED {
            return fail(
                u.span,
                "known-operator",
                format!(
                    "{0} has a value for every key, so none is taken out: `Partial<{0}>` may leave keys out",
                    self.name(&on.ty)
                ),
            );
        }
        let (key, path) = match unparen(&u.argument) {
            Expression::StaticMemberExpression(m) => (
                self.record_name(&on.ty, &own, &m.property.name, m.span)?,
                self.path_of_member(m)?,
            ),
            Expression::ComputedMemberExpression(c) => (
                self.record_key(&own, &c.expression)?,
                self.path_of_index(c)?,
            ),
            _ => unreachable!("matched above"),
        };
        let gone = self.record_call(("Map", "delete"), &own, vec![on, key], u.span)?;
        out.push(Stmt {
            kind: StmtKind::Expr(gone),
            span: u.span,
        });
        if let Some(p) = path {
            self.f().flow.forget(&p);
        }
        Ok(true)
    }

    pub(crate) fn spread_record(&mut self, o: &'s ObjectExpression<'s>) -> C<Option<Ty>> {
        let own = o.properties.iter().find_map(|p| {
            let ObjectPropertyKind::SpreadProperty(s) = p else {
                return None;
            };
            let ty = self.tried(|c| c.expr(&s.argument, None).map(|x| x.ty))?;
            self.record_here(&ty, o.span)
        });
        own.map(|own| self.record_kind(own.kind, own.args, o.span))
            .transpose()
    }

    pub(crate) fn numbered(&self, t: &Ty) -> bool {
        let own = self.t.record(t.there());
        own.is_some_and(|own| matches!(own.args[0], Ty::Nums(..)))
    }

    pub(crate) fn not_number_keys(&self, o: &ObjectExpression<'_>) -> C<()> {
        let key = |p: &ObjectPropertyKind<'_>| match p {
            ObjectPropertyKind::ObjectProperty(p) => number_key(&p.key),
            _ => None,
        };
        let Some(keys) = o.properties.iter().map(key).collect::<Option<Vec<f64>>>() else {
            return Ok(());
        };
        let keys: Vec<String> = keys.iter().map(ToString::to_string).collect();
        fail(
            o.span,
            KEYS_RULE,
            format!(
                "the keys of this object are numbers: give it the type `Record<{}, V>`, with the type of its values as `V`",
                keys.join(" | ")
            ),
        )
    }

    pub(crate) fn record_literal(&mut self, o: &'s ObjectExpression<'s>, want: &Ty) -> C<Expr> {
        let mut m = Making {
            own: self.t.record(want).expect("a record"),
            made: None,
            run: Run::default(),
            names: vec![],
            whole: false,
            span: o.span,
        };
        for p in &o.properties {
            match p {
                ObjectPropertyKind::MethodProperty(p) => {
                    return fail(p.span, "known-syntax", "only `name: value` properties");
                }
                ObjectPropertyKind::SpreadProperty(s) => self.record_spread(&mut m, &s.argument)?,
                ObjectPropertyKind::ObjectProperty(p) => self.record_entry(&mut m, p, want)?,
            }
        }
        if m.own.kind == KEYED && !m.whole {
            return self.record_whole(m, want);
        }
        self.record_run(&mut m)?;
        let made = self.record_so_far(&mut m)?;
        Ok(Expr {
            ty: want.clone(),
            ..made
        })
    }

    fn record_entry(&mut self, m: &mut Making, p: &'s ObjectProperty<'s>, want: &Ty) -> C<()> {
        let el = Fact::bare(m.own.args[1].clone());
        let numbered = matches!(m.own.args[0], Ty::Nums(..));
        let name = match key_name(&p.key) {
            Some(name) => Some(name.to_owned()),
            None => number_key(&p.key)
                .filter(|_| numbered)
                .map(|v| v.to_string()),
        };
        if let Some(name) = name {
            if m.names.contains(&name) {
                return fail(p.span, "one-definition", format!("`{name}` given twice"));
            }
            let key = self.record_name(want, &m.own, &name, p.key.span())?;
            m.names.push(name);
            let x = self.elem_as(&p.value, &el)?;
            m.run.keys.push(key);
            m.run.values.push(x);
            return Ok(());
        }
        let Some(key) = p.key.as_expression() else {
            let text = format!("\"{}\"", self.text(p.key.span()));
            return fail_fix(
                p.key.span(),
                KEYS_RULE,
                format!("the keys of a `Record` are strings: `{text}`"),
                Some((p.key.span(), text)),
            );
        };
        if m.own.kind == KEYED && !m.whole {
            return fail(
                p.span,
                "every-field",
                format!(
                    "{} has a value for every key, and which one this gives is known only when the program runs: start from one that has them all, `{{ ...all, [key]: value }}`",
                    self.name(want)
                ),
            );
        }
        self.record_run(m)?;
        let key = self.record_key(&m.own, key)?;
        let x = self.elem_as(&p.value, &el)?;
        let on = self.record_so_far(m)?;
        let kind = making(&m.own, "set");
        m.made = Some(self.record_call(kind, &m.own, vec![on, key, x], m.span)?);
        Ok(())
    }

    fn record_so_far(&mut self, m: &mut Making) -> C<Expr> {
        match m.made.take() {
            Some(x) => Ok(x),
            None => {
                let kind = making(&m.own, "new");
                self.record_call(kind, &m.own, vec![], m.span)
            }
        }
    }

    fn record_run(&mut self, m: &mut Making) -> C<()> {
        let Run { keys, values } = std::mem::take(&mut m.run);
        if keys.is_empty() {
            return Ok(());
        }
        let on = self.record_so_far(m)?;
        let kind = making(&m.own, "with");
        let args = vec![
            on,
            list_of(&m.own.args[0], keys, m.span),
            list_of(&m.own.args[1], values, m.span),
        ];
        m.made = Some(self.record_call(kind, &m.own, args, m.span)?);
        Ok(())
    }

    fn record_spread(&mut self, m: &mut Making, e: &'s Expression<'s>) -> C<()> {
        let x = self.expr(e, None)?;
        let from = self.t.record(&x.ty);
        let keyed = m.own.kind == KEYED;
        let (x, from) = match from {
            Some(from) if self.value_changes(&from, &m.own) => {
                self.record_changed(x, &from, &m.own)?
            }
            from => (x, from),
        };
        let fits = from.as_ref().is_some_and(|from| {
            (0..2).all(|i| {
                let (from, to) = (&from.args[i], &m.own.args[i]);
                self.t.assignable(from, to) && self.t.stored_alike(from, to)
            })
        });
        let Some(from) = from.filter(|_| fits) else {
            return fail(
                e.span(),
                "object-spread",
                format!(
                    "a spread here copies another {}, not {}",
                    self.record_shown(&m.own),
                    self.name(&x.ty)
                ),
            );
        };
        let all = from.kind == KEYED;
        if keyed && !m.whole && !all {
            return fail(
                e.span(),
                "every-field",
                format!(
                    "{} has a value for every key: begin with a spread of one that has them all",
                    self.record_shown(&m.own)
                ),
            );
        }
        if all && let Some(name) = m.names.first() {
            return fail(
                e.span(),
                "object-spread",
                format!(
                    "{} has a value for every key, so it puts one over `{name}`: write `{name}` after the spread, or leave it out",
                    self.name(&x.ty)
                ),
            );
        }
        self.record_run(m)?;
        let first = m.made.is_none();
        let part = match (keyed, all) {
            (false, true) => "all",
            _ if first => "copy",
            (true, false) => "some",
            _ => "over",
        };
        let kind = making(&m.own, part);
        let args = match part {
            "copy" => vec![x],
            _ => vec![self.record_so_far(m)?, x],
        };
        m.made = Some(self.record_call(kind, &m.own, args, e.span())?);
        m.whole = true;
        Ok(())
    }

    fn value_changes(&self, from: &Own, to: &Own) -> bool {
        let same = |i: usize| self.t.stored_alike(&from.args[i], &to.args[i]);
        to.kind == RECORD
            && !self.in_const
            && self.t.assignable(&from.args[0], &to.args[0])
            && self.t.assignable(&from.args[1], &to.args[1])
            && !(same(0) && same(1))
    }

    fn record_changed(&mut self, x: Expr, from: &Own, to: &Own) -> C<(Expr, Option<Own>)> {
        let span = x.span;
        let family = if from.kind == KEYED { KEYED } else { RECORD };
        let entries = self.record_call((family, "entries"), from, vec![x], span)?;
        let pair = Ty::Struct(self.tuple_of(to.args.iter().cloned()), Ro::Mut);
        let entries = self.each_element(entries, &pair, |s, one| {
            let Ty::Struct(st, _) = one.ty else {
                unreachable!("an entry is a tuple")
            };
            let Kind::Local(id) = one.kind else {
                unreachable!("an entry has a place of its own")
            };
            let part = |i: usize| {
                let on = Expr::new(Kind::Local(id), one.ty.clone(), span);
                let ty = s.t.field(st, i).1.clone();
                s.convert(
                    Expr::new(Kind::Field(Box::new(on), i), ty, span),
                    &to.args[i],
                )
            };
            let parts = vec![part(0), part(1)];
            s.made_tuple(parts, span)
        });
        let made = self.record_call((TABLE, "_from"), to, vec![entries], span)?;
        let ty = self.record_kind(RECORD, to.args.clone(), span)?;
        let own = self.t.record(&ty);
        Ok((Expr { ty, ..made }, own))
    }

    fn record_shown(&self, own: &Own) -> String {
        let [k, v] = [&own.args[0], &own.args[1]].map(|t| self.name(t));
        Self::note_record(own.kind, [k, v]).expect("a record")
    }

    fn record_whole(&mut self, m: Making, want: &Ty) -> C<Expr> {
        let all = self.t.key_names(&m.own.args[0]);
        let all = all.expect("its keys are a union");
        if let Some(n) = all.iter().find(|n| !m.names.contains(n)) {
            return fail(m.span, "every-field", format!("missing field `{n}`"));
        }
        let args = vec![
            list_of(&m.own.args[0], m.run.keys, m.span),
            list_of(&m.own.args[1], m.run.values, m.span),
        ];
        let made = self.record_call((KEYED, "_from"), &m.own, args, m.span)?;
        Ok(Expr {
            ty: want.clone(),
            ..made
        })
    }

    pub(crate) fn whole_record(
        &mut self,
        e: &'s Expression<'s>,
        want: &Ty,
        span: Span,
    ) -> C<Option<Expr>> {
        let Expression::CallExpression(c) = unparen(e) else {
            return Ok(None);
        };
        let made = matches!(&c.callee, Expression::StaticMemberExpression(m)
            if ident_of(&m.object) == Some("Object")
                && matches!(m.property.name.as_str(), "fromEntries" | "groupBy"));
        let own = self.record_here(want, span);
        let Some(own) = own.filter(|own| made && own.kind == KEYED) else {
            return Ok(None);
        };
        let some = self.record_kind(PARTIAL, own.args.clone(), span)?;
        let x = self.expr_as(e, &some)?;
        let count = self.t.key_names(&own.args[0]).map_or(0, |all| all.len());
        let count = Expr::new(Kind::Int(count as i128), Ty::I64, span);
        let made = self.record_call((KEYED, "_whole"), &own, vec![x, count], span)?;
        let ty = want.clone();
        Ok(Some(Expr { ty, ..made }))
    }

    pub(crate) fn object_static(
        &mut self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let name = m.property.name.as_str();
        let given = match args.counted() {
            Ok(given) => given,
            Err(_) => &[],
        };
        match (name, given) {
            ("keys" | "values" | "entries", [on]) => {
                plain_call(c, name)?;
                let x = self.expr(on, None)?;
                self.keys_only(&x.ty, name, c.span)?;
                let x = self.apparent(x);
                if let Some(all) = self.constant_listed((name, &x.ty), on, c, exp)? {
                    return Ok(all);
                }
                let Some(own) = self.t.record(&x.ty) else {
                    return self.not_a_record(&x.ty, name, on, c.span);
                };
                let family = if own.kind == KEYED { KEYED } else { RECORD };
                let name = match (&own.args[0], name) {
                    (Ty::Nums(..), "keys") => "keys$text",
                    (Ty::Nums(..), "entries") => "entries$text",
                    _ => name,
                };
                self.record_call((family, name), &own, vec![x], c.span)
            }
            ("hasOwn", [on, key]) => {
                plain_call(c, name)?;
                let x = self.expr(on, None)?;
                let x = self.apparent(x);
                let Some(own) = self.t.record(&x.ty) else {
                    return self.not_a_record(&x.ty, name, on, c.span);
                };
                if own.kind == KEYED {
                    return fail(
                        c.span,
                        "never-null",
                        format!(
                            "{} has a value for every key: compare the key with each one",
                            self.name(&x.ty)
                        ),
                    );
                }
                let key = self.record_key(&own, key)?;
                self.record_call(("Map", "has"), &own, vec![x, key], c.span)
            }
            ("fromEntries", [_]) => self.record_from("_from", PARTIAL, (c, args), exp),
            ("groupBy", _) => self.record_from("groupBy", PARTIAL, (c, args), exp),
            ("keys" | "values" | "entries" | "hasOwn" | "fromEntries", _) => {
                let n = if name == "hasOwn" { 2 } else { 1 };
                super::calls::takes(c.span, &format!("`Object.{name}`"), n)
            }
            ("assign", _) => fail(
                c.span,
                "known-name",
                "`Object.assign` is a spread: `{ ...a, ...b }` makes a new one, and `a.name = value` changes one",
            ),
            ("freeze", _) => fail(
                c.span,
                "known-name",
                "`Object.freeze` is a type: `Readonly<T>`, or `as const` for a constant, and nothing can change it then",
            ),
            ("is", _) => self.no_object_is(c, args),
            _ => self.no_static("Object", name, m.span),
        }
    }

    fn no_object_is<T>(&mut self, c: &'s CallExpression<'s>, args: &Args<'s>) -> C<T> {
        let text = "compare with `===`, and test for `NaN` with `Number.isNaN(x)`";
        let two = args.counted().ok().filter(|a| a.len() == 2);
        let plain = |s: &mut Self, e| {
            let ty = s.tried(|s| Ok(s.expr(e, None)?.ty));
            ty.is_some_and(|t| {
                !s.t.parts(t.there())
                    .iter()
                    .any(|t| t.num().is_some_and(Num::is_float))
            })
        };
        let fix = two.filter(|two| two.iter().all(|e| plain(self, e)));
        let fix = fix.map(|two| {
            let [a, b] = [0, 1].map(|i| self.side_text(two[i]));
            let before = self.src[..c.span.start as usize].ends_with('(');
            let alone = before && self.src[c.span.end as usize..].starts_with(')');
            let text = format!("{a} === {b}");
            (c.span, if alone { text } else { format!("({text})") })
        });
        fail_fix(c.span, "known-name", text, fix)
    }

    fn side_text(&self, e: &Expression<'s>) -> String {
        let text = self.text(e.span());
        match e {
            Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::CallExpression(_)
            | Expression::ThisExpression(_)
            | Expression::ParenthesizedExpression(_) => text.to_owned(),
            e if e.is_literal() => text.to_owned(),
            _ => format!("({text})"),
        }
    }

    fn not_a_record<T>(&self, t: &Ty, name: &str, on: &'s Expression<'s>, span: Span) -> C<T> {
        let text = self.text(on.span());
        let table = self
            .t
            .own(t)
            .filter(|own| own.family() == "Map" || own.family() == "Set");
        if table.is_some() {
            let new = match name {
                "hasOwn" => format!("{text}.has(key)"),
                _ => format!("[...{text}.{name}()]"),
            };
            let fix = (name != "hasOwn").then(|| (span, new.clone()));
            return fail_fix(
                span,
                KEYS_RULE,
                format!("{} has methods of its own: `{new}`", self.name(t)),
                fix,
            );
        }
        let constant = if name == "hasOwn" {
            ""
        } else {
            " or a module constant"
        };
        fail(
            span,
            KEYS_RULE,
            format!(
                "`Object.{name}` takes a `Record`{constant}, and this is {}: an object may hold more than its type says, so name the fields, or write it as a `Record`",
                self.name(t)
            ),
        )
    }

    fn record_from(
        &mut self,
        part: &str,
        some: &str,
        (c, args): (&'s CallExpression<'s>, &Args<'s>),
        exp: Option<&Ty>,
    ) -> C<Expr> {
        let Some(name) = self.library_fn("Map", part) else {
            return not_constant(c.span);
        };
        let exp = exp.and_then(|t| self.t.record(t));
        let exp = match exp {
            Some(own) => Some(self.inst_type(self.own_name("Map"), own.args, c.span)?),
            None => None,
        };
        let called = Called {
            name,
            types: None,
            args,
            on: None,
            span: c.span,
        };
        let made = self.library_function(called, exp.as_ref())?;
        let own = self.t.own(&made.ty).expect("a `Map`");
        let kind = match &own.args[0] {
            Ty::Str if part == "_from" => RECORD,
            Ty::Forms(all) if part == "_from" && all.all_open() => RECORD,
            Ty::Str | Ty::Lits(_) | Ty::Forms(_) => some,
            Ty::Nums(n, _) if !n.is_float() => some,
            t => {
                return fail(
                    c.span,
                    KEYS_RULE,
                    format!(
                        "the keys of a `Record` are strings, a string union, a text type or a union of whole numbers, not {}: make a `Map` of it",
                        self.name(t)
                    ),
                );
            }
        };
        let ty = self.record_kind(kind, own.args, c.span)?;
        Ok(Expr { ty, ..made })
    }

    pub(crate) fn is_entry(&self, place: &To<'s>) -> bool {
        matches!(place, To::Place(Place::Index(on, _)) if self.t.record(&on.ty).is_some())
    }
}
