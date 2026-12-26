use std::rc::Rc;

use crate::ir::{Capture, Expr, Func, Kind, Local, Shape, Src, Stmt, StmtKind, Wait};
use crate::types::{FnSig, Ty};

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
        let body = if own.asy {
            let got = locals.len();
            let gives = own.ret != Ty::Void;
            if gives {
                locals.push(plain(&own.ret));
            }
            let wait = StmtKind::Wait(gives.then_some(got), Wait::Value(callee, args));
            let back = gives.then(|| {
                let x = self.convert(value(got, &own.ret), &want.ret);
                stmt(StmtKind::Return(Some(x)))
            });
            std::iter::once(stmt(wait)).chain(back).collect()
        } else {
            let kind = Kind::CallValue(Box::new(callee), args);
            let x = Expr::new(kind, own.ret.clone(), span);
            vec![stmt(if own.ret == Ty::Void {
                StmtKind::Expr(x)
            } else {
                StmtKind::Return(Some(self.convert(x, &want.ret)))
            })]
        };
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
        Expr::new(Kind::Closure(func), Ty::Fn(k), span)
    }
}
