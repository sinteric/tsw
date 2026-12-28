use oxc_ast::ast::{
    Argument, Expression, FormalParameterRest, IdentifierReference, TSType, TSTypeName,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Kind, Piece};
use crate::types::{Seal, Ty};

use super::flow::Fact;

use super::infer::Code;
use super::lends::{Callee, Lent, Passed};
use super::sigs::enough;
use super::targs::Early;
use super::{C, Check, Defaults, Fill, fail, fail_fix};

const RULE: &str = "rest-parameters";

pub(crate) struct Args<'s> {
    pub(crate) plain: Vec<&'s Expression<'s>>,
    more: &'s [Argument<'s>],
}

impl<'s> Args<'s> {
    pub(crate) fn of(list: &'s [Argument<'s>]) -> Args<'s> {
        let plain: Vec<_> = list.iter().map_while(Argument::as_expression).collect();
        let more = &list[plain.len()..];
        Args { plain, more }
    }

    pub(crate) fn given(plain: Vec<&'s Expression<'s>>) -> Args<'s> {
        Args { plain, more: &[] }
    }

    pub(crate) fn counted(&self) -> C<&[&'s Expression<'s>]> {
        match self.more.first() {
            None => Ok(&self.plain),
            Some(a) => no_spread(a.span()),
        }
    }

    pub(crate) fn after(&self, fixed: usize) -> impl Iterator<Item = (&'s Expression<'s>, bool)> {
        let plain = self.plain.iter().skip(fixed).map(|e| (*e, false));
        plain.chain(self.more.iter().map(|a| match a {
            Argument::SpreadElement(s) => (&s.argument, true),
            a => (a.to_expression(), false),
        }))
    }
}

fn no_spread<T>(span: Span) -> C<T> {
    fail(
        span,
        RULE,
        "a list is spread only into a `...rest` parameter, since how many values it holds is known only when the program runs: pass each value, `f(xs[0]!, xs[1]!)`, or the list itself",
    )
}

pub(crate) fn element_type<'s>(t: &'s TSType<'s>) -> Option<&'s TSType<'s>> {
    match t {
        TSType::TSParenthesizedType(p) => element_type(&p.type_annotation),
        TSType::TSTypeOperatorType(o) => element_type(&o.type_annotation),
        TSType::TSArrayType(a) => Some(&a.element_type),
        TSType::TSTypeReference(r) => {
            let TSTypeName::IdentifierReference(id) = &r.type_name else {
                return None;
            };
            let of = r.type_arguments.as_ref()?.params.first()?;
            match id.name.as_str() {
                "ReadonlyArray" => Some(of),
                "Readonly" => element_type(of),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(crate) fn takes_rest(fills: Option<&Defaults<'_>>) -> bool {
    fills.is_some_and(|f| matches!(f.last(), Some(Fill::Rest)))
}

impl<'s> Check<'s> {
    pub(crate) fn rest_type(&mut self, r: &'s FormalParameterRest<'s>) -> C<Ty> {
        let Some(ta) = &r.type_annotation else {
            let shown = self.text(r.span);
            if !shown.starts_with("...") {
                let whole = format!("(...xs: number[]) => {shown}(...xs)");
                return fail_fix(
                    r.span,
                    "function-value-type",
                    format!(
                        "`{shown}` takes any number of values: write the type of this place, `(...xs: number[]) => number`, or `{whole}`"
                    ),
                    Some((r.span, whole)),
                );
            }
            return fail(
                r.span,
                "write-types",
                format!(
                    "parameter needs a type: `{}: T[]`",
                    self.text(r.rest.span())
                ),
            );
        };
        let t = self.resolve(&ta.type_annotation)?;
        if !matches!(t, Ty::Array(..)) {
            return fail(
                ta.type_annotation.span(),
                RULE,
                format!(
                    "a `...rest` parameter holds a list of what the call passes, and {} is not a list: write its type as `T[]`",
                    self.name(&t)
                ),
            );
        }
        Ok(t)
    }

    pub(crate) fn fills_in(&self, code: Code<'s>, (count, rest): (usize, bool)) -> Vec<Fill<'s>> {
        let mut out: Vec<Fill<'s>> = code.params().items.iter().map(Fill::of).collect();
        if rest {
            out.resize(count - 1, Fill::Must);
            out.push(Fill::Rest);
        }
        out
    }

    pub(crate) fn no_rest_value<T>(&self, name: &str, span: Span) -> C<T> {
        fail(
            span,
            RULE,
            format!(
                "`{name}` takes any number of values, and an array method gives its callback more than the element: call it inside an arrow function, `(x) => {name}(x)`",
            ),
        )
    }

    pub(crate) fn no_local_rest(&self, id: &'s IdentifierReference<'s>) -> C<()> {
        let fills = self.symbol(id).and_then(|s| self.fills.local.get(&s));
        if takes_rest(fills) {
            return self.no_rest_value(&id.name, id.span);
        }
        Ok(())
    }

    pub(crate) fn arguments(
        &mut self,
        to: &Callee<'_, 's>,
        args: &Args<'s>,
        early: Early,
        span: Span,
    ) -> C<Passed> {
        let Callee {
            shown,
            fills,
            ps,
            runs,
            ..
        } = *to;
        let rest = takes_rest(fills);
        let fixed = ps.len() - usize::from(rest);
        let given = args.plain.len();
        if !rest || given < fixed {
            args.counted()?;
        }
        if !enough(fills, given, ps.len()) {
            let least = if rest { "at least " } else { "" };
            return fail(
                span,
                "argument-count",
                format!("{shown} takes {least}{fixed} argument(s)"),
            );
        }
        let mut early = early.into_iter();
        let (mut out, mut lent) = (vec![], vec![]);
        for (param, (a, p)) in args.plain.iter().zip(&ps[..fixed]).enumerate() {
            let (x, lends) = self.argument(a, (p, runs), early.next().flatten())?;
            lent.extend(lends.then(|| Lent::new(param, a, p)));
            out.push(x);
        }
        for (d, p) in fills
            .into_iter()
            .flat_map(|ds| ds.iter())
            .zip(&ps[..fixed])
            .skip(out.len())
        {
            out.push(self.filled(*d, p, span)?);
        }
        if rest {
            out.push(self.rest_list((args, to), &mut lent, early, span)?);
        }
        Ok(Passed {
            gives: self.lend(to, &lent, span)?,
            values: out,
        })
    }

    fn rest_list(
        &mut self,
        (args, to): (&Args<'s>, &Callee<'_, 's>),
        lent: &mut Vec<Lent<'s>>,
        mut early: impl Iterator<Item = Option<Expr>>,
        span: Span,
    ) -> C<Expr> {
        let fixed = to.ps.len() - 1;
        let list = &to.ps[fixed];
        let el = Fact::element(list).ty;
        let whole = Ty::Array(Box::new(el.clone()), Seal::Read, None);
        let mut pieces = vec![];
        for (e, spread) in args.after(fixed) {
            let done = early.next().flatten();
            pieces.push(if spread {
                let xs = match done {
                    Some(xs) => xs,
                    None => self.expr(e, Some(&whole))?,
                };
                let xs = self.spread_list(xs)?;
                let (xs, lends) = self.argument(e, (&whole, to.runs), Some(xs))?;
                lent.extend(lends.then(|| Lent::new(fixed, e, &whole)));
                Piece::Spread(self.elements_as(xs, &el))
            } else {
                let (x, lends) = self.argument(e, (&el, to.runs), done)?;
                lent.extend(lends.then(|| Lent::new(fixed, e, &el)));
                Piece::One(x)
            });
        }
        Ok(Expr::new(Kind::Array(pieces), list.clone(), span))
    }
}
