use std::collections::HashMap;

use oxc_ast::ast::{ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Expression};
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::Cx;
use crate::fnvals::{Cap, Way};
use crate::layout::ma;
use crate::syntax::{always_returns, unparen};
use crate::types::{AsyncCx, FnSig, Local, Ty};
use crate::{R, err};

impl<'s> Cx<'s> {
    pub(crate) fn async_value_body(
        &mut self,
        f: &'s ArrowFunctionExpression<'s>,
        sig: &FnSig,
        caps: &[Cap],
        frame: usize,
        (way, class): (Way, Option<usize>),
    ) -> R<WFunction> {
        self.begin_fn(&sig.ret, class);
        self.body_span = Some(f.span);
        self.n_params = 1;
        let rs = self.tmp(ValType::I64);
        self.asy = Some(AsyncCx {
            frame,
            fp: 0,
            rs,
            next: 1,
            slots: HashMap::new(),
        });
        let mut plist = vec![];
        for c in caps {
            if c.cell {
                let ct = self.cell_ty(&c.ty);
                let idx = self.new_local(&ct);
                self.var_types.insert(idx, ct.clone());
                self.scopes.last_mut().unwrap().insert(
                    c.name.clone(),
                    Local {
                        ty: c.ty.clone(),
                        idx,
                        mutable: true,
                        lam: None,
                        cell: true,
                        lit: None,
                    },
                );
                plist.push((idx, ct));
                continue;
            }
            let idx = self.new_local(&c.ty);
            if way == Way::Shares {
                self.bind(&c.name, c.ty.clone(), idx, false);
            } else {
                self.bind(&c.name, c.ty.deep(), idx, false);
                self.frozen.push(idx);
            }
            plist.push((idx, c.ty.clone()));
        }
        for (j, t) in sig.params[caps.len()..].iter().enumerate() {
            let idx = self.new_local(t);
            if let Some(p) = f.params.items.get(j) {
                let BindingPattern::BindingIdentifier(b) = &p.pattern else {
                    return err(p.span, "destructuring is not supported");
                };
                self.bind(b.name.as_str(), t.clone(), idx, false);
            }
            plist.push((idx, t.clone()));
        }
        for (idx, t) in &plist {
            self.slot_for(*idx, t);
        }
        self.e(I::LocalGet(0));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::LocalSet(rs));
        self.rs_zero();
        self.e(I::If(BlockType::Empty));
        for (idx, t) in plist {
            let fi = self.slot_for(idx, &t);
            for (k, v) in t.vals().into_iter().enumerate() {
                self.e(I::LocalGet(0));
                self.load_vt(v, 8 * (fi + k as u32));
                self.e(I::LocalSet(idx + k as u32));
            }
        }
        self.e(I::End);
        let ret = sig.ret.clone();
        match &f.body {
            ArrowFunctionBody::FunctionBody(b) => {
                self.stmts(&b.statements)?;
                if ret != Ty::Void {
                    if !b.statements.iter().any(always_returns) {
                        return err(f.span, "not every path returns a value");
                    }
                    self.e(I::Unreachable);
                } else {
                    self.set_state(-1);
                }
            }
            e => {
                let e = e.as_expression().unwrap();
                if ret == Ty::Void {
                    self.expr_stmt(e)?;
                } else {
                    match unparen(e) {
                        Expression::AwaitExpression(a) => self.await_span = Some(a.span),
                        Expression::CallExpression(c) => self.await_slot = Some((c.span, false)),
                        _ => {}
                    }
                    self.e(I::LocalGet(0));
                    self.expr_as(e, &ret)?;
                    self.store(&ret, 8);
                }
                self.set_state(-1);
            }
        }
        Ok(self.end_fn())
    }
}
