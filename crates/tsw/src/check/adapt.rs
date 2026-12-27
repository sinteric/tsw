use std::rc::Rc;

use crate::ir::{
    Capture, Expr, Func, Kind, Lam, LamBody, Local, LocalId, Shape, Src, Stmt, StmtKind, Wait,
};
use crate::types::{FnSig, Ty};
use crate::waits::waits;

use super::Check;

impl Check<'_> {
    pub(crate) fn goes_through(&self, own: &FnSig, want: &FnSig) -> bool {
        let mut params = own.params.iter().zip(&want.params);
        own.params.len() <= want.params.len()
            && own.asy == want.asy
            && params.all(|(own, given)| self.t.taken_as(given, own))
            && self.t.taken_as(&own.ret, &want.ret)
    }

    pub(crate) fn passed_through(&mut self, f: Expr, k: usize) -> Expr {
        let Ty::Fn(own) = f.ty else {
            unreachable!("only a function is passed on")
        };
        let (own, want) = (Rc::clone(&self.t.fns[own]), Rc::clone(&self.t.fns[k]));
        let span = f.span;
        let func = self.reserve(Rc::clone(&want));
        let plain = |ty: &Ty| Local {
            ty: ty.clone(),
            cell: false,
        };
        let mut locals: Vec<Local> = want.params.iter().map(plain).collect();
        let me = locals.len();
        locals.push(plain(&f.ty));
        let value = |id: usize, ty: &Ty| Expr::new(Kind::Local(id), ty.clone(), span);
        let args = own.params.iter().enumerate();
        let args = args.map(|(i, t)| self.convert(value(i, &want.params[i]), t));
        let args: Vec<Expr> = args.collect();
        let callee = value(me, &f.ty);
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
            shape: Shape::Value { ty: k, caps },
            params: (0..want.params.len()).collect(),
            locals,
            lams: vec![],
            ret: want.ret.clone(),
            asy: want.asy,
            body,
        });
        self.passes.insert(func);
        Expr::new(Kind::Closure(func), Ty::Fn(k), span)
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
