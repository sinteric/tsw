use std::rc::Rc;

use oxc_span::Span;

use crate::ir::{
    Back, Capture, Expr, Func, FuncId, HostId, Kind, Lam, LamBody, Local, LocalId, Shape, Src,
    Stands, Stmt, StmtKind, Target, Wait,
};
use crate::types::{FnSig, Ty};
use crate::waits::waits;

use super::{C, Check, Defaults, Frame};

impl<'s> Check<'s> {
    pub(crate) fn goes_through(
        &self,
        own: &FnSig,
        want: &FnSig,
        fills: Option<&Defaults<'s>>,
    ) -> bool {
        if own.rest || want.rest {
            return own.asy == want.asy
                && self.takes_any(own, want, fills)
                && self.t.passed_as(&own.ret, &want.ret);
        }
        let mut params = own.params.iter().zip(&want.params);
        own.params.len() <= want.params.len()
            && own.asy == want.asy
            && params.all(|(own, given)| self.t.passed_as(given, own))
            && self.t.passed_as(&own.ret, &want.ret)
    }

    pub(crate) fn adapted(&mut self, f: Expr, want: &Ty, fills: Option<&Defaults<'s>>) -> C<Expr> {
        let (Ty::Fn(own), Ty::Fn(k)) = (&f.ty, want) else {
            return Ok(f);
        };
        let (own, k) = (*own, *k);
        let (sig, asked) = (Rc::clone(&self.t.fns[own]), Rc::clone(&self.t.fns[k]));
        if self.t.assignable(&f.ty, want) || !self.goes_through(&sig, &asked, fills) {
            return Ok(f);
        }
        self.passed_through(f, k, fills)
    }

    pub(crate) fn passed_through(
        &mut self,
        f: Expr,
        k: usize,
        fills: Option<&Defaults<'s>>,
    ) -> C<Expr> {
        let Ty::Fn(own) = f.ty else {
            unreachable!("only a function is passed on")
        };
        let (own, want) = (Rc::clone(&self.t.fns[own]), Rc::clone(&self.t.fns[k]));
        let span = f.span;
        let func = self.reserve(Rc::clone(&want));
        self.frames.push(Frame::new());
        let in_const = std::mem::replace(&mut self.in_const, false);
        for ty in &want.params {
            self.new_local(ty.clone());
        }
        let me = self.new_local(f.ty.clone());
        let args = self.passed_args((&own, &want), fills, span);
        self.in_const = in_const;
        let fr = self.frames.pop().expect("the frame pushed above");
        let args = args?;
        let callee = Expr::new(Kind::Local(me), f.ty.clone(), span);
        let stmt = |kind| Stmt { kind, span };
        let kind = match own.asy {
            true => Kind::Await(Box::new(Wait::Value(callee, args))),
            false => Kind::CallValue(Box::new(callee), args),
        };
        let x = Expr::new(kind, own.ret.clone(), span);
        let body = vec![stmt(if own.ret == Ty::Void {
            StmtKind::Expr(x)
        } else {
            StmtKind::Return(Some(self.convert(x, &want.ret)))
        })];
        let caps = vec![Capture {
            src: Src::Value(f),
            inner: me,
        }];
        self.done[func] = Some(Func {
            name: "function value".to_owned(),
            span,
            shape: Shape::Value {
                ty: k,
                caps,
                changes: false,
            },
            params: (0..want.params.len()).collect(),
            locals: fr.locals,
            lams: fr.lams,
            ret: want.ret.clone(),
            asy: want.asy,
            body,
        });
        self.passes.insert(func);
        self.stands.insert(func, Stands::Wraps);
        Ok(Expr::new(Kind::Closure(func), Ty::Fn(k), span))
    }

    fn passed_args(
        &mut self,
        (own, want): (&FnSig, &FnSig),
        fills: Option<&Defaults<'s>>,
        span: Span,
    ) -> C<Vec<Expr>> {
        if own.rest || want.rest {
            return self.any_count_args((own, want), fills, span);
        }
        let pairs = own.params.iter().zip(&want.params).enumerate();
        let args = pairs.map(|(i, (own, given))| {
            let given = Expr::new(Kind::Local(i), given.clone(), span);
            self.convert(given, own)
        });
        Ok(args.collect())
    }

    pub(crate) fn through_types(
        &mut self,
        back: Back,
        (own, ret): (&[Ty], &Ty),
        given: &[Ty],
        span: Span,
    ) -> C<Back> {
        let mut pairs = given.iter().zip(own);
        if pairs.all(|(given, own)| self.t.bare(given) == self.t.bare(own)) {
            return Ok(back);
        }
        if let Back::Value(f) = back {
            let k = self.t.fn_index(FnSig {
                params: given.to_vec(),
                rest: false,
                ret: ret.clone(),
                asy: false,
            });
            return Ok(Back::Value(self.passed_through(f, k, None)?));
        }
        let params: Vec<LocalId> = given.iter().map(|t| self.new_local(t.clone())).collect();
        let args = params.iter().zip(given).zip(own);
        let args = args.map(|((id, t), own)| {
            let x = Expr::new(Kind::Local(*id), t.clone(), span);
            self.convert(x, own)
        });
        let args: Vec<Expr> = args.collect();
        let kind = match back {
            Back::Named(Target::Func(f)) => Kind::Call(f, args),
            Back::Named(Target::Host(h)) => Kind::Host(h, args),
            Back::Inline(lam) => {
                let lams = &mut self.f().lams;
                lams.push(lam);
                Kind::Inline(lams.len() - 1, args)
            }
            Back::Value(_) => unreachable!("a value is passed through above"),
        };
        let x = Expr::new(kind, ret.clone(), span);
        let body = match ret {
            Ty::Void => LamBody::Block(vec![Stmt {
                kind: StmtKind::Expr(x),
                span,
            }]),
            _ => LamBody::Value(x),
        };
        Ok(Back::Inline(Rc::new(Lam {
            params,
            ret: ret.clone(),
            body,
        })))
    }

    pub(crate) fn asked_as(&mut self, n: &str, h: HostId, k: usize, span: Span) -> FuncId {
        let sig = Rc::clone(&self.t.fns[k]);
        let func = self.reserve(Rc::clone(&sig));
        let params = sig.params.iter().enumerate();
        let args = params.map(|(i, ty)| Expr::new(Kind::Local(i), ty.clone(), span));
        let wait = Wait::Host(h, args.collect());
        let x = Expr::new(Kind::Await(Box::new(wait)), sig.ret.clone(), span);
        let kind = match sig.ret {
            Ty::Void => StmtKind::Expr(x),
            _ => StmtKind::Return(Some(x)),
        };
        let plain = |ty: &Ty| Local {
            ty: ty.clone(),
            cell: false,
        };
        self.done[func] = Some(Func {
            name: n.to_owned(),
            span,
            shape: Shape::Value {
                ty: k,
                caps: vec![],
                changes: false,
            },
            params: (0..sig.params.len()).collect(),
            locals: sig.params.iter().map(plain).collect(),
            lams: vec![],
            ret: sig.ret.clone(),
            asy: true,
            body: vec![Stmt { kind, span }],
        });
        self.passes.insert(func);
        let stands = Stands::Named(Target::Host(h));
        self.stands.insert(func, stands);
        func
    }

    pub(crate) fn waited_first(&mut self, f: Expr) -> (Expr, Option<(LocalId, Expr)>) {
        if !waits(&f) {
            return (f, None);
        }
        let id = self.new_local(f.ty.clone());
        let now = Expr::new(Kind::Local(id), f.ty.clone(), f.span);
        (now, Some((id, f)))
    }

    pub(crate) fn after(&mut self, waited: Option<(LocalId, Expr)>, x: Expr) -> Expr {
        let Some((id, f)) = waited else {
            return x;
        };
        let (ty, span) = (x.ty.clone(), x.span);
        let lams = &mut self.f().lams;
        lams.push(Rc::new(Lam {
            params: vec![id],
            ret: ty.clone(),
            body: LamBody::Value(x),
        }));
        let lam = lams.len() - 1;
        Expr::new(Kind::Inline(lam, vec![f]), ty, span)
    }
}
