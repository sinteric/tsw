use std::collections::HashMap;
use std::rc::Rc;

use oxc_ast::ast::{ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Expression};
use oxc_span::{GetSpan, Span};
use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::asyncs::frame_head;
use crate::cx::{Cx, Job};
use crate::fnvals::{Cap, Way};
use crate::handlers::{KeptAsync, LiftBody, kept_in_env};
use crate::layout::{F_ALLOC, F_THAW, N_HELPERS, ma};
use crate::syntax::{Waits, always_returns, unparen};
use crate::types::{AsyncCx, AsyncSig, FnSig, Local, Ro, StructDef, Ty};
use crate::{R, err, err_rule, err_rule_fix};

type Sig = (Vec<ValType>, Vec<ValType>);

pub(crate) const ASYNC_RULE: &str = "async-matches-host";

const WRAP_SIZE: i32 = 24;
const WRAP_LIFT: u32 = 8;
const WRAP_SUB: u32 = 16;

impl<'s> Cx<'s> {
    pub(crate) fn kept_arrow_async(&self, f: &'s ArrowFunctionExpression<'s>, k: usize) -> R<()> {
        let want = self.ty_name(&Ty::Fn(k));
        match (f.r#async, self.fn_types[k].asy) {
            (true, false) => err_rule(
                f.span,
                ASYNC_RULE,
                format!(
                    "this function is async, but the host wants {want}, a function it runs to the end without waiting: drop `async` and `await` here, or hand it to a host function that takes a function returning `Promise`"
                ),
            ),
            (false, true) => err_rule_fix(
                f.span,
                ASYNC_RULE,
                format!("the host wants {want}: write `async` before the arrow"),
                Some((Span::new(f.span.start, f.span.start), "async ".to_owned())),
            ),
            _ => Ok(()),
        }
    }

    pub(crate) fn wrong_kind(&self, n: &str, k: usize, is_async: bool) -> String {
        let want = self.ty_name(&Ty::Fn(k));
        if is_async {
            format!(
                "`{n}` is async, but the host wants {want}, a function it runs to the end without waiting: hand over a function without `await`, or hand `{n}` to a host function that takes a function returning `Promise`"
            )
        } else if self.fns.contains_key(n) {
            format!(
                "`{n}` is not async, but the host wants {want}: declare it `async function {n}(...): Promise<...>`, or hand over `async () => {{ {n}(...); }}`"
            )
        } else {
            format!(
                "`{n}` is a local function, but the host wants {want}: write `async () => {{ ... }}` here, or hand over a top-level `async function`"
            )
        }
    }

    pub(crate) fn kept_async(
        &mut self,
        li: usize,
        body: LiftBody<'s>,
        k: usize,
        caps: &[Cap],
    ) -> KeptAsync {
        let ft = self.fn_types[k].clone();
        let (start, abody, frame) = match body {
            LiftBody::Top(name) => {
                let sig = self.fns[name].clone();
                let Some(AsyncSig::App { body, frame }) = sig.asy else {
                    unreachable!()
                };
                (sig.idx, body, frame)
            }
            LiftBody::Host(_) | LiftBody::Resume(_) => unreachable!(),
            LiftBody::Arrow(f) | LiftBody::Local(f) => {
                self.structs.push(Rc::new(StructDef {
                    name: format!("$kept{li}$frame"),
                    fields: frame_head(&ft.ret),
                    cls: None,
                    ro: vec![],
                }));
                let frame = self.structs.len() - 1;
                let body = self.fb + N_HELPERS + self.jobs.len() as u32;
                let mut params: Vec<Ty> = caps.iter().map(|c| c.ty.clone()).collect();
                params.extend(ft.params.iter().cloned());
                let sig = FnSig {
                    idx: body + 1,
                    params,
                    ret: ft.ret.clone(),
                    asy: Some(AsyncSig::App { body, frame }),
                };
                self.jobs.push(Rc::new(Job::KBody {
                    f,
                    sig: sig.clone(),
                    caps: caps.to_vec(),
                    frame,
                    gcx: self.gcx.clone(),
                    way: Way::Host,
                    class: None,
                }));
                self.jobs.push(Rc::new(Job::AStart {
                    sig,
                    frame,
                    this: None,
                }));
                (body + 1, body, frame)
            }
        };
        self.structs.push(Rc::new(StructDef {
            name: format!("$kept{li}"),
            fields: vec![
                ("$state".into(), Ty::I64),
                ("$lift".into(), Ty::I64),
                (
                    "$sub".into(),
                    Ty::Null(Box::new(Ty::Struct(frame, Ro::Mut))),
                ),
            ],
            cls: None,
            ro: vec![],
        }));
        KeptAsync {
            start,
            body: abody,
            wrap: self.structs.len() - 1,
        }
    }

    pub(crate) fn kept_start(&mut self, li: usize) -> (Sig, WFunction) {
        let l = Rc::clone(&self.lifts[li]);
        let ka = l.asy.unwrap();
        let ft = self.fn_types[l.ty].clone();
        self.begin_fn(&Ty::Void, None);
        let mut pv = vec![ValType::I32];
        pv.extend(ft.params.iter().flat_map(Ty::vals));
        self.n_params = pv.len() as u32;
        if l.caps.iter().any(|c| kept_in_env(&c.ty)) {
            self.e(I::LocalGet(0));
            self.e(I::Call(self.fb + F_THAW));
            self.e(I::LocalSet(0));
        }
        let mut off = 8u32;
        for c in &l.caps {
            for v in c.vals() {
                self.e(I::LocalGet(0));
                self.load_vt(v, off);
                off += 8;
            }
        }
        for j in 1..self.n_params {
            self.e(I::LocalGet(j));
        }
        self.e(I::Call(ka.start));
        let sub = self.tmp(ValType::I32);
        self.e(I::LocalSet(sub));
        let tid = self.tid_of(&Ty::Struct(ka.wrap, Ro::Mut));
        self.e(I::I32Const(WRAP_SIZE));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let w = self.tmp(ValType::I32);
        self.e(I::LocalTee(w));
        self.e(I::LocalGet(sub));
        self.e(I::I64Load(ma(0, 3)));
        self.e(I::I64Store(ma(0, 3)));
        self.e(I::LocalGet(w));
        self.e(I::I64Const(li as i64));
        self.e(I::I64Store(ma(WRAP_LIFT, 3)));
        self.e(I::LocalGet(w));
        self.e(I::LocalGet(sub));
        self.e(I::I32Store(ma(WRAP_SUB, 2)));
        self.e(I::LocalGet(w));
        ((pv, vec![ValType::I32]), self.end_fn())
    }

    pub(crate) fn kept_body(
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
            waits: Rc::new(arrow_waits(f)),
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

    pub(crate) fn kept_resume(&self, k: usize) -> (Sig, WFunction) {
        let arms: Vec<(usize, u32)> = self
            .lifts
            .iter()
            .enumerate()
            .filter(|(_, l)| l.ty == k)
            .filter_map(|(i, l)| l.asy.map(|a| (i, a.body)))
            .collect();
        let mut code = vec![
            I::LocalGet(0),
            I::I32Load(ma(WRAP_SUB, 2)),
            I::LocalSet(1),
            I::LocalGet(0),
            I::I64Load(ma(WRAP_LIFT, 3)),
            I::I32WrapI64,
            I::LocalSet(2),
            I::Block(BlockType::Empty),
        ];
        for (li, body) in arms {
            code.extend([
                I::LocalGet(2),
                I::I32Const(li as i32),
                I::I32Eq,
                I::If(BlockType::Empty),
                I::LocalGet(1),
                I::Call(body),
                I::Br(1),
                I::End,
            ]);
        }
        code.extend([
            I::Unreachable,
            I::End,
            I::LocalGet(0),
            I::LocalGet(1),
            I::I64Load(ma(0, 3)),
            I::I64Store(ma(0, 3)),
            I::End,
        ]);
        let mut f = WFunction::new([(2u32, ValType::I32)]);
        for i in &code {
            f.instruction(i);
        }
        ((vec![ValType::I32], vec![]), f)
    }

    pub(crate) fn kept_result(&mut self, k: usize) -> (Sig, WFunction) {
        let ret = self.fn_types[k].ret.clone();
        let post = |cx: &mut Self| {
            cx.e(I::LocalGet(0));
            cx.e(I::I32Load(ma(WRAP_SUB, 2)));
            if ret == Ty::Void {
                cx.e(I::Drop);
            } else {
                cx.load(&ret, 8);
            }
        };
        self.entry(&[ValType::I32], &[], &ret, &[], (&|_| {}, &post))
    }
}

fn arrow_waits(f: &ArrowFunctionExpression<'_>) -> Waits {
    match &f.body {
        ArrowFunctionBody::FunctionBody(b) => Waits::of(&b.statements),
        e => match e.as_expression() {
            Some(e) if matches!(unparen(e), Expression::AwaitExpression(_)) => {
                Waits::single_await(e.span())
            }
            _ => Waits::empty(),
        },
    }
}
