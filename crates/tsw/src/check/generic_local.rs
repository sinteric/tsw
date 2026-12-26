use oxc_ast::ast::{BindingIdentifier, CallExpression, IdentifierReference};
use oxc_span::Span;

use crate::ir::{Expr, FuncId, Kind};
use crate::library::WITHIN;
use crate::syntax::unparen;
use crate::types::Ty;

use super::awaits::Waited;
use super::flow::Flow;
use super::generic::GenFn;
use super::infer::Code;
use super::params::Params;
use super::rest::Args;
use super::targs::{Around, Early};
use super::{C, Check, Name, fail};

#[derive(Clone)]
pub(crate) struct LocalGen<'s> {
    key: &'s str,
    name: &'s BindingIdentifier<'s>,
    pub(crate) code: Code<'s>,
    params: Params<'s>,
    form: Form,
    flow: Flow,
    bare: bool,
    frame: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Lifted,
    Inline,
    Value,
}

#[derive(Clone)]
enum Made {
    Inline(usize),
    Value(FuncId, usize),
}

pub(crate) struct MadeLocal {
    generic: usize,
    args: Vec<Ty>,
    made: Made,
}

impl MadeLocal {
    pub(crate) fn before(&self, locals: usize, funcs: usize) -> bool {
        match &self.made {
            Made::Inline(k) => *k < locals,
            Made::Value(f, _) => *f < funcs,
        }
    }
}

pub(crate) fn generic_value<T>(name: &str, span: Span) -> C<T> {
    fail(
        span,
        "generic-needs-arguments",
        format!("`{name}` is generic: pass an arrow function that calls it, `(x) => {name}(x)`"),
    )
}

impl<'s> Check<'s> {
    pub(crate) fn define_generic(&mut self, b: &'s BindingIdentifier<'s>, code: Code<'s>) -> C<()> {
        code.plain()?;
        let (name, start) = (b.name.as_str(), code.span().start);
        let params = self.type_params(code.generics())?.within(&self.gcx);
        let arrow = matches!(code, Code::Arrow(..));
        let knows = arrow && !self.fr().flow.of_constants().knows_nothing();
        let form = if !knows && !self.sharing.reaches_out.contains(&start) {
            Form::Lifted
        } else if code.asy() || code.generator() || self.sharing.recursive.contains(&start) {
            Form::Value
        } else {
            Form::Inline
        };
        let key = self.alloc.alloc_str(&format!("{start}{WITHIN}{name}"));
        let made = LocalGen {
            key,
            name: b,
            code,
            params: params.clone(),
            form,
            flow: self.fr().flow.clone(),
            bare: self.fr().bare,
            frame: self.frames.len(),
        };
        let before = self.local_gens.iter().position(|g| g.key == key);
        let k = before.unwrap_or(self.local_gens.len());
        self.f().made.retain(|m| m.generic != k);
        self.name_generic(k, b);
        match before {
            Some(k) => self.local_gens[k] = made,
            None => self.local_gens.push(made),
        }
        if form == Form::Lifted {
            self.gfns.insert(key, GenFn::plain(code, params));
        }
        if self.rigid && self.gcx.label.is_none() {
            return self.local_for_every_type(k);
        }
        Ok(())
    }

    fn name_generic(&mut self, k: usize, b: &'s BindingIdentifier<'s>) {
        let sym = b.symbol_id.get().expect("a binding has a symbol");
        self.f().names.insert(sym, Name::Gen(k));
    }

    fn local_for_every_type(&mut self, k: usize) -> C<()> {
        let g = self.local_gens[k].clone();
        let (outer, span) = (self.for_all.take(), g.code.span());
        let args = self.rigid_params(g.key, &g.params, span);
        let made = args.and_then(|args| {
            if g.form == Form::Lifted {
                return self.inst_fn(g.key, args, span).map(|_| ());
            }
            self.made_local(k, args, span).map(|_| ())
        });
        self.for_all = outer;
        made
    }

    pub(crate) fn lifted(&self, k: usize) -> Option<&'s str> {
        let g = &self.local_gens[k];
        (g.form == Form::Lifted).then_some(g.key)
    }

    pub(crate) fn within_itself(&mut self, code: Code<'s>) {
        let start = code.span().start;
        let own = |g: &LocalGen<'s>| g.form == Form::Lifted && g.code.span().start == start;
        if let Some(k) = self.local_gens.iter().position(own) {
            self.name_generic(k, self.local_gens[k].name);
        }
    }

    pub(crate) fn call_generic(
        &mut self,
        k: usize,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Expr> {
        if let Some(key) = self.lifted(k) {
            return self.top_call(c, key, args, exp);
        }
        let (targs, early) = self.generic_types(k, c, args, exp)?;
        match self.made_local(k, targs, c.span)? {
            Made::Inline(local) => {
                let name = self.local_gens[k].name.name.as_str();
                self.call_local(local, name, args, early, c.span)
            }
            Made::Value(f, ty) => {
                let f = Expr::new(Kind::Closure(f), Ty::Fn(ty), c.span);
                self.call_value(f, unparen(&c.callee), args, early, c.span)
            }
        }
    }

    pub(crate) fn wait_generic(
        &mut self,
        k: usize,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
    ) -> C<Option<Waited>> {
        if !self.local_gens[k].code.asy() {
            return Ok(None);
        }
        let (targs, early) = self.generic_types(k, c, args, None)?;
        let Made::Value(f, ty) = self.made_local(k, targs, c.span)? else {
            unreachable!("an async one is lifted or a value")
        };
        let f = Expr::new(Kind::Closure(f), Ty::Fn(ty), c.span);
        self.wait_value(f, unparen(&c.callee), c, args, early)
            .map(Some)
    }

    pub(crate) fn called_itself(
        &mut self,
        id: &'s IdentifierReference<'s>,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<Option<Early>> {
        let sym = self.symbol(id);
        let mut inside = self.calling_itself.iter().rev();
        let own = inside.find(|(k, _)| self.local_gens[*k].name.symbol_id.get() == sym);
        let Some((k, own)) = own.cloned() else {
            return Ok(None);
        };
        let (targs, early) = self.generic_types(k, c, args, exp)?;
        if targs == own {
            return Ok(Some(early));
        }
        let n = id.name.as_str();
        let count = self.local_gens[k].params.own();
        fail(
            c.span,
            "generic-local",
            format!(
                "`{n}` uses variables of the function around it, so in its own body it calls itself only as `{}`, and this is `{}`: pass it those variables as parameters",
                self.inst_name(n, &own[..count]),
                self.inst_name(n, &targs[..count]),
            ),
        )
    }

    fn generic_types(
        &mut self,
        k: usize,
        c: &'s CallExpression<'s>,
        args: &Args<'s>,
        exp: Option<&Ty>,
    ) -> C<(Vec<Ty>, Early)> {
        let g = &self.local_gens[k];
        let (key, code, params) = (g.key, g.code, g.params.clone());
        let around = Around { on: None, exp };
        let written = c.type_arguments.as_deref();
        self.called_with(key, (code, &params), written, args, around, c.span)
    }

    fn made_local(&mut self, k: usize, args: Vec<Ty>, span: Span) -> C<Made> {
        let made = self.fr().made.iter();
        let mut made = made.filter(|m| m.generic == k && m.args == args);
        if let Some(m) = made.next() {
            return Ok(m.made.clone());
        }
        let g = self.local_gens[k].clone();
        let key = (g.key, args);
        let name = self.inst_name(g.key, &key.1[..g.params.own()]);
        let inside = self.child_gen(&key, &name, &g.params.names, "called", span)?;
        let from = self.asks.len();
        self.ask(&g.params, &key, &inside, span);
        self.asked(from, Ok(()))?;
        let here = g.frame == self.frames.len();
        let fr = self.f();
        let (flow, bare) = if here {
            (g.flow, g.bare)
        } else {
            (g.flow.of_constants(), fr.bare)
        };
        let flow = std::mem::replace(&mut fr.flow, flow);
        let bare = std::mem::replace(&mut fr.bare, bare);
        let made = self.in_gen(inside, |s| {
            if g.form == Form::Inline {
                return s.local_fn(g.code, None).map(Made::Inline);
            }
            s.calling_itself.push((k, key.1.clone()));
            let f = s.untyped_value(g.code, Some(g.name));
            s.calling_itself.pop();
            let f = f?;
            let (Kind::Closure(func), Ty::Fn(ty)) = (f.kind, f.ty) else {
                unreachable!("a function value is a closure")
            };
            Ok(Made::Value(func, ty))
        });
        let fr = self.f();
        fr.flow = flow;
        fr.bare = bare;
        let made = made?;
        fr.made.push(MadeLocal {
            generic: k,
            args: key.1,
            made: made.clone(),
        });
        Ok(made)
    }
}
