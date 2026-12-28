use std::rc::Rc;

use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, AwaitExpression, CallExpression, Expression,
    StaticMemberExpression,
};
use oxc_span::{GetSpan, Span};

use crate::ir::{
    Catch, Expr, Func, FuncId, HostId, Kind, Local, LocalId, Part, Shape, Stmt, StmtKind, Target,
    Together as Begun, Wait,
};
use crate::library::ALL;
use crate::syntax::unparen;
use crate::types::{FnSig, Ro, Ty};
use crate::waits::waits;

use super::awaits::WaitedBy;
use super::flow::Fact;
use super::library::Called;
use super::rest::Args;
use super::{C, Check, fail, fail_fix};

const RULE: &str = "promise-all";
const PROMISE: &str = "Promise";
const FORMS: &str = "write the calls in it, `await Promise.all([load(1), load(2)])`, or make one for each value of a list, `await Promise.all(ids.map((id) => load(id)))`";
const NOWHERE: Span = Span::new(u32::MAX, u32::MAX);

#[derive(Clone, Copy)]
pub(crate) struct Together {
    pub(crate) call: usize,
    pub(crate) asks: FuncId,
    pub(crate) asked: FuncId,
    pub(crate) called: FuncId,
    pub(crate) waits: FuncId,
    pub(crate) again: FuncId,
}

impl Together {
    pub(crate) fn written(&self) -> [FuncId; 5] {
        [self.asks, self.asked, self.called, self.waits, self.again]
    }

    pub(crate) fn made_before(&self, func: FuncId) -> bool {
        self.written().iter().all(|f| *f < func)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Begins {
    Host(HostId),
    Value(usize),
}

pub(crate) fn adds_no_wait(a: &AwaitExpression<'_>) -> bool {
    a.span == a.argument.span()
}

fn stmt(kind: StmtKind, span: Span) -> Stmt {
    Stmt { kind, span }
}

impl<'s> Check<'s> {
    pub(crate) fn is_promise(&mut self, e: &'s Expression<'s>) -> C<bool> {
        let Expression::Identifier(id) = unparen(e) else {
            return Ok(false);
        };
        Ok(id.name == PROMISE && self.class_named(PROMISE).is_none() && !self.hidden(id)?)
    }

    pub(crate) fn promise_call<T>(
        &self,
        c: &'s CallExpression<'s>,
        m: &'s StaticMemberExpression<'s>,
    ) -> C<T> {
        let say = match m.property.name.as_str() {
            "all" => return self.unawaited(c.span, "Promise.all", false),
            "allSettled" => {
                "`Promise.all` waits for every call here, and then throws the first error: to go on after one that fails, catch it in the function you call, `async (id) => { try { ... } catch (e) { ... } }`"
            }
            "resolve" => {
                "an async function gives its value with `return`, so nothing makes a promise by hand"
            }
            "reject" => {
                "an async function fails with `throw new Error(...)`, so nothing makes a promise by hand"
            }
            _ => {
                "a call that is not waited for would go on unseen: `Promise.all` waits for every one, and to stop early is the host's part"
            }
        };
        fail(
            m.span,
            RULE,
            format!("tsw has no `Promise.{}`: {say}", m.property.name),
        )
    }

    pub(crate) fn all_awaited(&mut self, c: &'s CallExpression<'s>) -> C<Option<Expr>> {
        let Expression::StaticMemberExpression(m) = unparen(&c.callee) else {
            return Ok(None);
        };
        if !self.is_promise(&m.object)? {
            return Ok(None);
        }
        if m.property.name != "all" {
            return self.promise_call(c, m);
        }
        if let Some(t) = &c.type_arguments {
            return fail(
                t.span,
                RULE,
                "`Promise.all` takes no type arguments: the calls in it say what it gives",
            );
        }
        let args = Args::of(&c.arguments);
        let [list] = args.counted()? else {
            return fail(
                c.span,
                RULE,
                format!("`Promise.all` takes one list: {FORMS}"),
            );
        };
        self.uses_together(c.span)?;
        let (begun, ty) = match unparen(list) {
            Expression::ArrayExpression(l) => {
                let named = self.places.take().filter(|(at, _)| *at == c.span);
                self.each_written(l, named.map(|(_, places)| places), c.span)?
            }
            Expression::CallExpression(each) => self.each_mapped(each)?,
            x => return fail(x.span(), RULE, format!("no list holds a promise: {FORMS}")),
        };
        let wait = Wait::All(Box::new(begun));
        Ok(Some(Expr::new(Kind::Await(Box::new(wait)), ty, c.span)))
    }

    pub(crate) fn note_places(&mut self, a: &AwaitExpression<'_>, places: Vec<bool>) {
        self.places = Some((a.argument.without_parentheses().span(), places));
    }

    fn uses_together(&mut self, span: Span) -> C<()> {
        if self.together.is_some() {
            return Ok(());
        }
        let Ty::Struct(call, _) = self.library_object("Call", span)? else {
            unreachable!("a call is held as an object")
        };
        let [asks, asked, called, waits, again] = [
            "tsw$asks",
            "tsw$asked",
            "tsw$called",
            "tsw$waits",
            "tsw$again",
        ]
        .map(|n| self.library_part(n, span));
        self.together = Some(Together {
            call,
            asks: asks?,
            asked: asked?,
            called: called?,
            waits: waits?,
            again: again?,
        });
        Ok(())
    }

    pub(crate) fn library_object(&mut self, name: &str, span: Span) -> C<Ty> {
        let name = self
            .alloc
            .alloc_str(&format!("{}{name}", crate::library::PREFIX));
        self.named_type(name, None, span)
    }

    fn library_part(&mut self, name: &'s str, span: Span) -> C<FuncId> {
        match self.inst_fn(name, vec![], span)? {
            Target::Func(f) => Ok(f),
            Target::Host(_) => unreachable!("the library is part of the program"),
        }
    }

    fn part_called(&mut self, name: &'s str, args: Vec<Expr>, span: Span) -> C<Expr> {
        let f = self.library_part(name, span)?;
        let ret = self.sigs[f].ret.clone();
        Ok(Expr::new(Kind::Call(f, args), ret, span))
    }

    fn group(&mut self, span: Span) -> C<LocalId> {
        let ty = self.library_object("Together", span)?;
        Ok(self.new_local(ty))
    }

    fn in_local(&self, id: LocalId, span: Span) -> Expr {
        Expr::new(Kind::Local(id), self.fr().locals[id].ty.clone(), span)
    }

    fn each_written(
        &mut self,
        l: &'s ArrayExpression<'s>,
        named: Option<Vec<bool>>,
        span: Span,
    ) -> C<(Begun, Ty)> {
        let g = self.group(span)?;
        let mut body = vec![];
        let mut gives = vec![];
        for el in &l.elements {
            let x = match el {
                ArrayExpressionElement::SpreadElement(s) => {
                    return fail(
                        s.span,
                        RULE,
                        format!("a spread holds no calls that begin here: {FORMS}"),
                    );
                }
                ArrayExpressionElement::Elision(e) => {
                    return fail(e.span, RULE, "`Promise.all` takes a call in each place");
                }
                x => x.to_expression(),
            };
            let (call, ret) = self.begun(x)?;
            let at = x.span();
            let begin = self.part_called("tsw$begun", vec![self.in_local(g, at), call], at)?;
            body.push(stmt(StmtKind::Expr(begin), at));
            gives.push((ret, at));
        }
        let e = self.new_local(Ty::Struct(self.t.classes[self.t.error].st, Ro::Mut));
        let broke = vec![self.in_local(g, span), self.in_local(e, span)];
        let broke = self.part_called("tsw$broke", broke, span)?;
        let opened = self.part_called("tsw$opened", vec![], span)?;
        let begin = vec![
            stmt(StmtKind::Let(g, opened), span),
            stmt(
                StmtKind::Catch(Box::new(Catch {
                    body,
                    err: Some(e),
                    handler: vec![stmt(StmtKind::Expr(broke), span)],
                })),
                span,
            ),
        ];
        let value = self.each_given(g, gives, named, span)?;
        let ty = value.ty.clone();
        Ok((self.begun_all(begin, g, value, span)?, ty))
    }

    fn begun_all(&mut self, begin: Vec<Stmt>, g: LocalId, gives: Expr, span: Span) -> C<Begun> {
        let ended = self.part_called("tsw$ended", vec![self.in_local(g, span)], span)?;
        Ok(Begun {
            begin,
            group: self.in_local(g, span),
            ended,
            gives,
        })
    }

    fn each_given(
        &mut self,
        g: LocalId,
        gives: Vec<(Ty, Span)>,
        named: Option<Vec<bool>>,
        span: Span,
    ) -> C<Expr> {
        let unused = named.as_ref().is_some_and(|n| !n.contains(&true));
        if unused || gives.iter().all(|(t, _)| *t == Ty::Void) {
            return Ok(Expr::new(Kind::Null, Ty::Void, span));
        }
        let read = |i: usize| match &named {
            Some(n) => n.get(i).copied().unwrap_or(false),
            None => true,
        };
        let empty = |(i, (t, _)): (usize, &(Ty, Span))| *t == Ty::Void && read(i);
        if let Some(i) = gives.iter().enumerate().position(empty) {
            return fail(
                gives[i].1,
                RULE,
                "this call gives nothing, so no name stands for it: take the values apart and leave its place empty, `const [a, , c] = await Promise.all([...])`",
            );
        }
        let held = |t: &Ty| match t {
            Ty::Void => Ty::Bool,
            t => t.clone(),
        };
        let st = self.tuple_of(gives.iter().map(|(t, _)| held(t)));
        let mut parts = vec![];
        for (i, (ty, at)) in gives.into_iter().enumerate() {
            if ty == Ty::Void {
                let none = Expr::new(Kind::Bool(false), Ty::Bool, at);
                parts.push(Part::Field(i, none));
                continue;
            }
            let place = Expr::new(Kind::Int(i as i128), Ty::I64, at);
            let call = self.part_called("tsw$begunAt", vec![self.in_local(g, at), place], at)?;
            parts.push(Part::Field(i, given(call, ty)));
        }
        let ty = Ty::Struct(st, Ro::Mut);
        Ok(Expr::new(Kind::Object(parts), ty, span))
    }

    fn each_mapped(&mut self, c: &'s CallExpression<'s>) -> C<(Begun, Ty)> {
        let args = Args::of(&c.arguments);
        let given = args.counted()?;
        let from = self.makes_from(c)?;
        let (over, back) = match (unparen(&c.callee), given) {
            (Expression::StaticMemberExpression(_), [over, back]) if from => (*over, *back),
            (Expression::StaticMemberExpression(m), [back]) if m.property.name == "map" => {
                (&m.object, *back)
            }
            (Expression::StaticMemberExpression(m), _) if m.property.name == "map" => {
                return fail(c.span, "argument-count", "`map` takes one function");
            }
            _ => {
                return fail(
                    c.span,
                    RULE,
                    format!("a call gives no list of promises: {FORMS}"),
                );
            }
        };
        if let Expression::ArrowFunctionExpression(f) = unparen(back)
            && !f.r#async
        {
            return fail(
                f.span,
                RULE,
                "this function begins no call that `Promise.all` could wait for: write one call, `(x) => load(x)`, or an async function, `async (x) => { ... }`, with `await` inside",
            );
        }
        let on = if from {
            self.listed_from(over, back, c.span)?
        } else {
            let on = self.expr(over, None)?;
            self.listed(on)?
        };
        if !matches!(on.ty, Ty::Array(..)) {
            return fail(
                over.span(),
                RULE,
                format!(
                    "{} is no list to begin calls for: {FORMS}",
                    self.name(&on.ty)
                ),
            );
        }
        let begins = Args::given(vec![back]);
        let called = Called {
            name: ALL,
            types: None,
            args: &begins,
            on: Some((on, over)),
            span: c.span,
        };
        let begins = self.library_function(called, None)?;
        let Kind::Call(func, _) = begins.kind else {
            unreachable!("the library begins the calls")
        };
        let Some(Ty::Fn(k)) = self.sigs[func].params.get(1) else {
            unreachable!("a function begins each call")
        };
        let ret = self.t.fns[*k].ret.clone();
        let g = self.group(c.span)?;
        let begin = vec![stmt(StmtKind::Let(g, begins), c.span)];
        let value = if ret == Ty::Void {
            Expr::new(Kind::Null, Ty::Void, c.span)
        } else {
            let Target::Func(f) = self.inst_fn("tsw$Promise$_given", vec![ret.clone()], c.span)?
            else {
                unreachable!("the library is part of the program")
            };
            let held = self.in_local(g, c.span);
            Expr::new(Kind::Call(f, vec![held]), Ty::arr(ret), c.span)
        };
        let ty = value.ty.clone();
        Ok((self.begun_all(begin, g, value, c.span)?, ty))
    }

    pub(crate) fn begun(&mut self, x: &'s Expression<'s>) -> C<(Expr, Ty)> {
        let Expression::CallExpression(c) = unparen(x) else {
            if let Expression::AwaitExpression(a) = unparen(x) {
                return fail_fix(
                    x.span(),
                    RULE,
                    "this waits before the others begin: leave out `await`, `Promise.all` waits for the call",
                    Some((
                        Span::new(a.span.start, a.argument.span().start),
                        String::new(),
                    )),
                );
            }
            return fail(
                x.span(),
                RULE,
                "`Promise.all` takes calls of async functions, `[load(1), load(2)]`",
            );
        };
        if let Expression::StaticMemberExpression(m) = unparen(&c.callee)
            && self.is_promise(&m.object)?
        {
            return fail(
                c.span,
                RULE,
                "a `Promise.all` goes in another one through an async function: write `async` around it, or put all the calls in one list",
            );
        }
        let args = Args::of(&c.arguments);
        let (wait, Fact { ty, .. }) = self.waited(WaitedBy::All, c, &args)?;
        let call = self.begins(wait, c.span)?;
        if let Kind::Begin(_, args) = &call.kind
            && let Some(early) = args.iter().find(|a| waits(a))
        {
            return fail(
                early.span,
                RULE,
                "an `await` here would hold up the calls after it: wait for this value first, in a `const` before the `Promise.all`",
            );
        }
        Ok((call, ty))
    }

    fn begins(&mut self, wait: Wait, span: Span) -> C<Expr> {
        let (f, args) = match wait {
            Wait::Call(f, args) => (f, args),
            Wait::Host(h, args) => (self.beginner(Begins::Host(h)), args),
            Wait::Value(f, args) => {
                let Ty::Fn(k) = f.ty else {
                    unreachable!("only a function is called")
                };
                let args = std::iter::once(f).chain(args).collect();
                (self.beginner(Begins::Value(k)), args)
            }
            Wait::Yield(_) | Wait::All(_) | Wait::Group(_) => {
                unreachable!("a call is waited for")
            }
        };
        let ty = self.library_object("Call", span)?;
        Ok(Expr::new(Kind::Begin(f, args), ty, span))
    }

    fn beginner(&mut self, what: Begins) -> FuncId {
        if let Some(f) = self.beginners.get(&what) {
            return *f;
        }
        let sig = match what {
            Begins::Host(h) => {
                let host = &self.hosts[h];
                FnSig {
                    params: host.params.clone(),
                    rest: false,
                    ret: host.ret.clone(),
                    asy: true,
                }
            }
            Begins::Value(k) => {
                let own = &self.t.fns[k];
                let params = std::iter::once(Ty::Fn(k)).chain(own.params.iter().cloned());
                FnSig {
                    params: params.collect(),
                    rest: own.rest,
                    ret: own.ret.clone(),
                    asy: true,
                }
            }
        };
        let func = self.reserve(Rc::new(sig.clone()));
        let given = |(i, ty): (usize, &Ty)| Expr::new(Kind::Local(i), ty.clone(), NOWHERE);
        let mut args: Vec<Expr> = sig.params.iter().enumerate().map(given).collect();
        let wait = match what {
            Begins::Host(h) => Wait::Host(h, args),
            Begins::Value(_) => Wait::Value(args.remove(0), args),
        };
        let x = Expr::new(Kind::Await(Box::new(wait)), sig.ret.clone(), NOWHERE);
        let body = match sig.ret {
            Ty::Void => StmtKind::Expr(x),
            _ => StmtKind::Return(Some(x)),
        };
        let plain = |ty: &Ty| Local {
            ty: ty.clone(),
            cell: false,
        };
        self.done[func] = Some(Func {
            name: "call".to_owned(),
            span: NOWHERE,
            shape: Shape::Through,
            locals: sig.params.iter().map(plain).collect(),
            lams: vec![],
            params: (0..sig.params.len()).collect(),
            ret: sig.ret,
            asy: true,
            body: vec![stmt(body, NOWHERE)],
        });
        self.beginners.insert(what, func);
        self.passes.insert(func);
        func
    }

    pub(crate) fn not_begun<T>(&self, c: &'s CallExpression<'s>, name: &str) -> C<T> {
        fail(
            c.span,
            RULE,
            format!(
                "`{name}` is not async, so there is nothing to wait for: call it on its own, before or after the `Promise.all`"
            ),
        )
    }
}

pub(crate) fn given(call: Expr, ty: Ty) -> Expr {
    let span = call.span;
    Expr::new(Kind::Lib(crate::ir::Lib::Given, vec![call]), ty, span)
}
