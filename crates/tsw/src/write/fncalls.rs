use std::rc::Rc;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::ir::{Host, ParamName};
use crate::layout::{F_ALLOC, ma};
use crate::types::{Num, Ro, StructDef, Ty};
use crate::wit::{call_export_name, call_host_name, param_name};

use super::crossing::func_type;
use super::shape::Sig;
use super::{Import, Out};

pub(crate) const HOST_FN: i32 = crate::wit::HOST_FN.cast_signed();

const WRAP_SIZE: i32 = 24;
const WRAP_RESUME: u32 = 8;
const WRAP_SUB: u32 = 16;

impl Out<'_> {
    pub(crate) fn call_export(&self, k: usize) -> String {
        call_export_name(&func_type(&self.t, k))
    }

    pub(crate) fn value_import(&self, k: usize) -> String {
        call_host_name(&func_type(&self.t, k))
    }

    pub(crate) fn import_crossing(&mut self) {
        let crossing = Rc::clone(&self.crossing);
        for k in crossing.fns.iter().copied() {
            let ft = Rc::clone(&self.t.fns[k]);
            let mut params = vec![Ty::Fn(k)];
            params.extend(ft.params.iter().cloned());
            let at = self.import_fn(Host {
                name: self.value_import(k),
                names: (0..params.len())
                    .map(|i| ParamName::plain(param_name(i)))
                    .collect(),
                params,
                ret: ft.ret.clone(),
                asy: ft.asy,
            });
            self.call_hosts.insert(k, at);
        }
    }

    pub(crate) fn need_keep(&mut self) {
        let idx = self.add_import(Import {
            name: "__keep".into(),
            params: vec![ValType::I32],
            results: vec![],
        });
        self.keep_idx = Some(idx);
    }

    pub(crate) fn indirect(&mut self, env: u32, k: usize) {
        let crossing = self.crossing.one(&self.t, k);
        if let Some(one) = crossing.filter(|_| !self.t.fns[k].asy) {
            let idx = self.call_fns[&one];
            self.e(I::Call(idx));
            return;
        }
        let mut pv = vec![ValType::I32];
        pv.extend(self.t.fns[k].params.iter().flat_map(Ty::vals));
        let rv = if self.t.fns[k].asy {
            vec![ValType::I32]
        } else {
            self.t.fns[k].ret.vals()
        };
        let ti = self.type_idx(pv, rv);
        self.e(I::LocalGet(env));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::CallIndirect {
            type_index: ti,
            table_index: 0,
        });
    }

    pub(crate) fn call_fn(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = Rc::clone(&self.t.fns[k]);
        let at = self.call_hosts[&k];
        let mut params = vec![Ty::Fn(k)];
        params.extend(ft.params.iter().cloned());
        self.begin_fn(&ft.ret);
        let mut pv = vec![ValType::I32];
        pv.extend(ft.params.iter().flat_map(Ty::vals));
        self.n_params = pv.len() as u32;
        let rv = ft.ret.vals();
        let bt = match rv.as_slice() {
            [] => BlockType::Empty,
            [v] => BlockType::Result(*v),
            _ => BlockType::FunctionType(self.type_idx(vec![], rv.clone())),
        };
        let push_all = |s: &mut Self| {
            for j in 0..s.n_params {
                s.e(I::LocalGet(j));
            }
        };
        self.may_throw(true);
        self.e(I::LocalGet(0));
        self.e(I::I32Const(HOST_FN));
        self.e(I::I32And);
        self.e(I::If(bt));
        push_all(self);
        self.call_import(at.idx, &params, &ft.ret);
        self.e(I::Else);
        push_all(self);
        let ti = self.type_idx(pv.clone(), rv.clone());
        self.e(I::LocalGet(0));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::CallIndirect {
            type_index: ti,
            table_index: 0,
        });
        self.e(I::End);
        self.e(I::Return);
        self.end_throwing(&ft.ret);
        ((pv, rv), self.end_fn())
    }

    pub(crate) fn call_exports(&mut self) -> Vec<(String, Sig, WFunction)> {
        let mut out = vec![];
        let crossing = Rc::clone(&self.crossing);
        for k in crossing.fns.iter().copied() {
            let name = self.call_export(k);
            if self.t.fns[k].asy {
                let (s, f) = self.call_start(k);
                out.push((name.clone(), s, f));
                let (s, f) = self.call_resume(k);
                out.push((format!("{name}$resume"), s, f));
                let (s, f) = self.call_result(k);
                out.push((format!("{name}$result"), s, f));
            } else {
                let (s, f) = self.call_sync(k);
                out.push((name, s, f));
            }
        }
        out
    }

    fn call_sync(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = Rc::clone(&self.t.fns[k]);
        let mut params = vec![Ty::Fn(k)];
        params.extend(ft.params.iter().cloned());
        let (idx, throws) = (self.call_fns[&k], self.throws.value(k));
        let post = |cx: &mut Self| {
            cx.e(I::Call(idx));
            cx.handed_out(throws, &ft.ret);
        };
        self.entry(&[], &params, &ft.ret, &[], (&|_| {}, &post))
    }

    fn wrap_struct(&mut self, k: usize) -> usize {
        let ret = self.t.fns[k].ret.clone();
        let frame = self.value_frame(&ret);
        let name = format!("$call<{}>", self.t.name(&Ty::Fn(k)));
        if let Some(i) = self.t.structs.iter().position(|s| s.name == name) {
            return i;
        }
        let fields = vec![
            ("$state".into(), Ty::I64),
            ("$resume".into(), Ty::I64),
            ("$sub".into(), Ty::Struct(frame, Ro::Mut).or_null()),
        ];
        self.t.structs.push(Rc::new(StructDef::of(name, fields)));
        self.t.structs.len() - 1
    }

    fn call_start(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = Rc::clone(&self.t.fns[k]);
        let mut params = vec![Ty::Fn(k)];
        params.extend(ft.params.iter().cloned());
        let (idx, throws) = (self.call_fns[&k], self.throws.value(k));
        let post = |cx: &mut Self| {
            cx.e(I::Call(idx));
            cx.raised_out(throws);
        };
        self.entry(&[], &params, &Ty::Num(Num::I32), &[], (&|_| {}, &post))
    }

    pub(crate) fn start_fn(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = Rc::clone(&self.t.fns[k]);
        self.begin_fn(&Ty::Num(Num::I32));
        let mut pv = vec![ValType::I32];
        pv.extend(ft.params.iter().flat_map(Ty::vals));
        self.n_params = pv.len() as u32;
        let ti = self.type_idx(pv.clone(), vec![ValType::I32]);
        let wrap = self.wrap_struct(k);
        let tid = self.tid_of(&Ty::Struct(wrap, Ro::Mut));
        self.e(I::LocalGet(0));
        self.e(I::I32Const(HOST_FN));
        self.e(I::I32And);
        self.trap_if();
        for j in 0..self.n_params {
            self.e(I::LocalGet(j));
        }
        self.e(I::LocalGet(0));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::CallIndirect {
            type_index: ti,
            table_index: 0,
        });
        let sub = self.tmp(ValType::I32);
        self.e(I::LocalSet(sub));
        self.e(I::I32Const(WRAP_SIZE));
        self.e(I::I32Const(tid));
        self.e(I::Call(self.fb + F_ALLOC));
        let w = self.tmp(ValType::I32);
        for i in [
            I::LocalTee(w),
            I::LocalGet(sub),
            I::I64Load(ma(0, 3)),
            I::I64Store(ma(0, 3)),
            I::LocalGet(w),
            I::LocalGet(0),
            I::I64Load32U(ma(0, 2)),
            I::I64Const(1),
            I::I64Add,
            I::I64Store(ma(WRAP_RESUME, 3)),
            I::LocalGet(w),
            I::LocalGet(sub),
            I::I32Store(ma(WRAP_SUB, 2)),
            I::LocalGet(w),
        ] {
            self.e(i);
        }
        ((pv, vec![ValType::I32]), self.end_fn())
    }

    fn call_result(&mut self, k: usize) -> (Sig, WFunction) {
        let ret = self.t.fns[k].ret.clone();
        let post = |cx: &mut Self| {
            if ret == Ty::Void {
                return;
            }
            cx.e(I::LocalGet(0));
            cx.e(I::I32Load(ma(WRAP_SUB, 2)));
            cx.load(&ret, cx.result_off());
        };
        self.entry(&[ValType::I32], &[], &ret, &[], (&|_| {}, &post))
    }

    fn call_resume(&mut self, k: usize) -> (Sig, WFunction) {
        let ti = self.type_idx(vec![ValType::I32], vec![]);
        self.begin_fn(&Ty::Void);
        self.n_params = 1;
        for i in [
            I::LocalGet(0),
            I::I32Load(ma(WRAP_SUB, 2)),
            I::LocalGet(0),
            I::I64Load(ma(WRAP_RESUME, 3)),
            I::I32WrapI64,
            I::CallIndirect {
                type_index: ti,
                table_index: 0,
            },
        ] {
            self.e(i);
        }
        self.raised_out(self.throws.value(k));
        for i in [
            I::LocalGet(0),
            I::LocalGet(0),
            I::I32Load(ma(WRAP_SUB, 2)),
            I::I64Load(ma(0, 3)),
            I::I64Store(ma(0, 3)),
        ] {
            self.e(i);
        }
        ((vec![ValType::I32], vec![]), self.end_fn())
    }
}
