use oxc_ast::ast::{
    Function, MethodDefinition, ReturnStatement, Statement, TSType, TSTypeName, YieldExpression,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{Expr, Finally, Func, Kind, LocalId, Shape, Stmt, StmtKind, Target, Wait};
use crate::library::GENERATOR;
use crate::lower::{WALK, is_walk};
use crate::types::{FnSig, Num, Own, Ty};

use super::chosen::RULE;
use super::flow::Fact;
use super::infer::Code;
use super::{C, Check, Returns, fail, fail_fix};

const TYPE_RULE: &str = "generator-type";
pub(crate) const NAME_RULE: &str = "generator-has-a-name";
pub(crate) const LIKE: [&str; 5] = [
    GENERATOR,
    "Iterator",
    "IterableIterator",
    "IteratorObject",
    "Iterable",
];

pub(crate) fn no_function_here<T>(f: &Function<'_>, say: &'static str) -> C<T> {
    if f.generator {
        return fail(
            f.span,
            NAME_RULE,
            "a generator is a function or a method of a class: write it as `function* items() { ... }` and use `items` here",
        );
    }
    fail(f.span, "arrow-functions", say)
}

pub(crate) fn unknown_type<T>(name: &str, span: Span) -> C<T> {
    let mut say = format!("unknown type `{name}`");
    if LIKE.contains(&name) {
        say += ": take a list, `readonly T[]`, which `[...x]` makes of anything a loop goes over, or a `Generator<T>`";
    }
    fail(span, "known-name", say)
}

pub(crate) fn method_name(m: &MethodDefinition<'_>) -> &'static str {
    if is_walk(&m.key) {
        "what a loop over the object goes through is a generator without parameters: write `*[Symbol.iterator]() { ... }`, with a `yield` for each value"
    } else if m.value.generator {
        "method names must be plain identifiers: write a generator with a name, `*items()`, and loop over `x.items()`"
    } else {
        "method names must be plain identifiers"
    }
}

impl<'s> Check<'s> {
    pub(crate) fn generator_type(&mut self, t: &'s TSType<'s>) -> C<Ty> {
        let gives = match t {
            TSType::TSTypeReference(r) => match &r.type_name {
                TSTypeName::IdentifierReference(n) if LIKE.contains(&n.name.as_str()) => {
                    r.type_arguments.as_ref().map(|args| (n, args))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some((n, args)) = gives
            && (n.name != GENERATOR || args.params.len() > 1)
            && let Some(first) = args.params.first()
        {
            let say = format!("Generator<{}>", self.text(first.span()));
            return fail_fix(
                t.span(),
                TYPE_RULE,
                format!("a generator only gives values, one at a time, so its type is `{say}`"),
                Some((t.span(), say)),
            );
        }
        let made = self.resolve(t)?;
        if self.given_by(&made).is_some() {
            return Ok(made);
        }
        let say = format!("Generator<{}>", self.text(t.span()));
        fail_fix(
            t.span(),
            TYPE_RULE,
            format!(
                "calling a `function*` gives a `Generator`, not {}: if each `yield` gives one, write `{say}`",
                self.name(&made)
            ),
            Some((t.span(), say)),
        )
    }

    pub(crate) fn has_walk(&self, t: &Ty) -> bool {
        matches!(t, Ty::Struct(..)) && self.has_method(t, WALK)
    }

    pub(crate) fn own_walk(&mut self, x: Expr) -> C<Expr> {
        let x = self.match_texts(x);
        if self.t.tuple(&x.ty).is_some() {
            return self.tuple_as_list(x);
        }
        if !self.has_walk(&x.ty) {
            return Ok(x);
        }
        let class = self.t.class_of(&x.ty);
        let found = class.and_then(|ci| self.method_of(ci, WALK));
        let func = found.expect("the class has the method").1.func;
        let gives = self.result_of(Target::Func(func))?;
        let span = x.span;
        let read = self.read_method((func, "a loop over it"), &x.ty, span)?;
        let ty = self.lent_result(&read, gives.ty);
        Ok(Expr::new(Kind::Call(func, vec![x]), ty, span))
    }

    pub(crate) fn given_by(&self, t: &Ty) -> Option<Ty> {
        let own = match t {
            Ty::Struct(..) => self.t.own(t)?,
            _ => return None,
        };
        (own.kind == GENERATOR).then(|| own.args[0].clone())
    }

    fn generator_of(&mut self, gives: Ty, span: Span) -> C<Ty> {
        let name = self.library_alias(GENERATOR);
        self.inst_type(name, vec![gives], span)
    }

    pub(crate) fn steps_body(
        &mut self,
        code: Code<'s>,
        ss: &'s [Statement<'s>],
        want: Option<&Ty>,
    ) -> C<(Vec<Stmt>, Ty, Fact)> {
        let gives = want.and_then(|t| self.given_by(t));
        let returns = Returns {
            steps: true,
            ..self.returns(gives.as_ref(), false)
        };
        let (body, gives, _) = self.body_of(ss, returns, code.span())?;
        let ty = match want {
            Some(t) => t.clone(),
            None => self.generator_of(gives, code.named_at())?,
        };
        Ok((body, ty.clone(), Fact::bare(ty)))
    }

    pub(crate) fn yielded(&mut self, y: &'s YieldExpression<'s>) -> C<StmtKind> {
        let Some(x) = y.argument.as_ref().filter(|_| !y.delegate) else {
            return self.yields_alone(y);
        };
        if self.finally_at().is_some() {
            return fail(
                y.span,
                "finally-goes-on",
                "a loop that leaves early would stop this `finally` at the `yield`, and the rest of it would never run: end the `finally`, and give this after the `try`",
            );
        }
        let entry = self.fr().returns.last();
        let entry = entry.expect("a body is being checked");
        let (want, found) = (entry.want.clone(), entry.found.clone());
        let x = match want {
            Some(want) => self.initial(x, Some(&want))?,
            None => self.found_value(x, found)?,
        };
        Ok(StmtKind::Wait(None, Wait::Yield(x)))
    }

    pub(crate) fn not_unasked(&self, x: &Expr, span: Span) -> C<()> {
        if self.given_by(&x.ty).is_none() {
            return Ok(());
        }
        fail(
            span,
            RULE,
            "a generator runs only when it is asked for a value, so this does nothing: loop over it, `for (const x of ...)`",
        )
    }

    pub(crate) fn yields_alone<T>(&self, y: &YieldExpression<'_>) -> C<T> {
        let msg = match &y.argument {
            None => "`yield` gives a value to the loop that asked for one: write `yield x;`",
            Some(_) => {
                "`yield` is a statement of its own, since nothing comes back from it: write `yield x;`, and give the generator what it needs as an argument"
            }
        };
        fail(y.span, "yield-alone", msg)
    }

    pub(crate) fn nothing_returned(r: &ReturnStatement<'_>) -> C<Option<Expr>> {
        match &r.argument {
            None => Ok(None),
            Some(x) => fail(
                x.span(),
                "yield-alone",
                "a loop over a generator never sees what it returns: write `yield x;` before a plain `return;`",
            ),
        }
    }

    pub(crate) fn in_steps(&mut self, mut func: Func, given: usize) -> Func {
        let Ty::Struct(st, _) = func.ret else {
            unreachable!("calling a generator function gives a generator")
        };
        let body = func.body.split_off(given);
        let mut kept: Vec<LocalId> = match &func.shape {
            Shape::Value { caps, .. } => caps.iter().map(|c| c.inner).collect(),
            _ => vec![],
        };
        kept.extend(&func.params);
        kept.extend(func.body.iter().filter_map(|s| match s.kind {
            StmtKind::Let(id, _) => Some(id),
            _ => None,
        }));
        let steps = self.reserve(
            FnSig {
                params: vec![],
                ret: Ty::Void,
                asy: true,
            }
            .into(),
        );
        self.done[steps] = Some(Func {
            name: func.name.clone(),
            span: func.span,
            shape: Shape::Steps(st),
            locals: func.locals.clone(),
            lams: func.lams.clone(),
            params: kept.clone(),
            ret: Ty::Void,
            asy: true,
            body,
        });
        if func.body.is_empty() {
            func.lams.clear();
        }
        let made = Expr::new(Kind::Generator(steps, kept), func.ret.clone(), func.span);
        func.body.push(Stmt {
            kind: StmtKind::Return(Some(made)),
            span: func.span,
        });
        func
    }

    pub(crate) fn closed_after(&mut self, turns: Stmt, own: &Own, walk: Vec<Expr>) -> C<Stmt> {
        let span = turns.span;
        let how = self.new_local(Ty::Num(Num::I32));
        let err = self.new_local(Ty::Made);
        let close = self.part_of(own, "_close", walk, span)?;
        let last = vec![Stmt {
            kind: StmtKind::Close(how, close),
            span,
        }];
        let made = Finally {
            body: vec![turns],
            how,
            err,
            last,
        };
        Ok(Stmt {
            kind: StmtKind::Finally(Box::new(made)),
            span,
        })
    }
}
