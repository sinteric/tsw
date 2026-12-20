use std::rc::Rc;

use wasm_encoder::{BlockType, Function as WFunction, Instruction as I, ValType};

use crate::cx::{Cx, Job};
use crate::layout::{F_ALLOC, N_HELPERS, ma};
use crate::types::{AsyncSig, FnSig, Import, Ro, StructDef, Ty};
use crate::wit::{Wit, call_export_name, call_host_name};

type Sig = (Vec<ValType>, Vec<ValType>);

pub(crate) const HOST_FN: i32 = crate::wit::HOST_FN.cast_signed();

const WRAP_SIZE: i32 = 24;
const WRAP_RESUME: u32 = 8;
const WRAP_SUB: u32 = 16;

impl<'s> Cx<'s> {
    pub(crate) fn crossing_fns(&self, more: &[Ty]) -> Vec<usize> {
        let mut out = vec![];
        let mut seen = vec![];
        let imported = self
            .wit_imports
            .iter()
            .flat_map(|(_, ps, r)| ps.iter().chain([r]));
        let exported = self
            .boundary
            .values()
            .flat_map(|(ps, r)| ps.iter().chain([r]));
        for t in imported.chain(exported).chain(more) {
            self.fns_in(t, &mut out, &mut seen);
        }
        out.sort_unstable();
        out
    }

    fn fns_in(&self, t: &Ty, out: &mut Vec<usize>, seen: &mut Vec<Ty>) {
        match t {
            Ty::Fn(k) => {
                if out.contains(k) {
                    return;
                }
                out.push(*k);
                let ft = &self.fn_types[*k];
                for p in ft.params.iter().chain([&ft.ret]) {
                    self.fns_in(p, out, seen);
                }
            }
            Ty::Array(x, _) | Ty::Null(x) => self.fns_in(x, out, seen),
            Ty::Struct(i, _) => {
                let key = Ty::Struct(*i, Ro::Mut);
                if seen.contains(&key) {
                    return;
                }
                seen.push(key);
                for (_, f) in &self.structs[*i].fields {
                    self.fns_in(f, out, seen);
                }
            }
            Ty::Union(u, _) | Ty::Variant(u, _, _) => {
                let key = Ty::Union(*u, Ro::Mut);
                if seen.contains(&key) {
                    return;
                }
                seen.push(key);
                for v in &self.unions[*u].variants {
                    for (_, f) in &v.fields {
                        self.fns_in(f, out, seen);
                    }
                }
            }
            _ => {}
        }
    }

    fn func_type(&self, k: usize) -> crate::wit::FuncType {
        match self.wit(&Ty::Fn(k)) {
            Some(Wit::Func(f)) => *f,
            _ => unreachable!(),
        }
    }

    pub(crate) fn call_export(&self, k: usize) -> String {
        call_export_name(&self.func_type(k))
    }

    pub(crate) fn host_fns_for(&mut self, ks: &[usize]) {
        if ks.is_empty() {
            return;
        }
        self.need_keep();
        for &k in ks {
            if self.call_hosts.contains_key(&k) {
                continue;
            }
            let name = call_host_name(&self.func_type(k));
            let ft = self.fn_types[k].clone();
            let mut params = vec![Ty::Fn(k)];
            params.extend(ft.params.iter().cloned());
            let sig = if ft.asy {
                self.async_import(&name, &params, &ft.ret)
            } else {
                let (pv, rv) = self.host_sig(&params, &ft.ret);
                self.wit_imports
                    .push((name.clone(), params.clone(), ft.ret.clone()));
                let idx = self.add_import(Import {
                    name,
                    params: pv,
                    results: rv,
                });
                FnSig {
                    idx,
                    params,
                    ret: ft.ret.clone(),
                    asy: None,
                }
            };
            self.call_hosts.insert(k, sig);
        }
    }

    pub(crate) fn need_keep(&mut self) {
        if self.keep_idx.is_some() {
            return;
        }
        let at = self.imports.iter().position(|i| i.name == "__keep");
        if let Some(at) = at {
            self.keep_idx = Some(at as u32);
            return;
        }
        let idx = self.add_import(Import {
            name: "__keep".into(),
            params: vec![ValType::I32],
            results: vec![],
        });
        if !self.fb_ready {
            self.keep_idx = Some(idx);
        }
    }

    pub(crate) fn late_crossing(&mut self) {
        let ks: Vec<usize> = self
            .crossing_fns(&[])
            .into_iter()
            .filter(|k| !self.call_hosts.contains_key(k))
            .collect();
        self.host_fns_for(&ks);
    }

    pub(crate) fn indirect(&mut self, env: u32, k: usize) {
        if self.call_hosts.contains_key(&k) && !self.fn_types[k].asy {
            let idx = self.call_fn_idx(k);
            self.e(I::Call(idx));
            return;
        }
        let mut pv = vec![ValType::I32];
        pv.extend(self.fn_types[k].params.iter().flat_map(Ty::vals));
        let rv = if self.fn_types[k].asy {
            vec![ValType::I32]
        } else {
            self.fn_types[k].ret.vals()
        };
        let ti = self.type_idx(pv, rv);
        self.e(I::LocalGet(env));
        self.e(I::I32Load(ma(0, 2)));
        self.e(I::CallIndirect {
            type_index: ti,
            table_index: 0,
        });
    }

    fn call_fn_idx(&mut self, k: usize) -> u32 {
        if let Some(i) = self.call_fns.get(&k) {
            return *i;
        }
        let idx = self.fb + N_HELPERS + self.jobs.len() as u32;
        self.jobs.push(Rc::new(Job::CallFn(k)));
        Rc::make_mut(&mut self.call_fns).insert(k, idx);
        idx
    }

    pub(crate) fn call_fn(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = self.fn_types[k].clone();
        let sig = self.call_hosts[&k].clone();
        self.begin_fn(&ft.ret, None);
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
        self.e(I::LocalGet(0));
        self.e(I::I32Const(HOST_FN));
        self.e(I::I32And);
        self.e(I::If(bt));
        push_all(self);
        self.call_import(sig.idx, &sig.params, &sig.ret);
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
        ((pv, rv), self.end_fn())
    }

    pub(crate) fn call_exports(&mut self) -> Vec<(String, Sig, WFunction)> {
        let mut out = vec![];
        for k in self.crossing_fns(&[]) {
            let name = self.call_export(k);
            if self.fn_types[k].asy {
                let (s, f) = self.call_start(k);
                out.push((name.clone(), s, f));
                let (s, f) = self.call_resume();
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

    pub(crate) fn crossing_jobs(&mut self) -> bool {
        let n = self.jobs.len();
        for k in self.crossing_fns(&[]) {
            if !self.call_hosts.contains_key(&k) {
                continue;
            }
            if self.fn_types[k].asy {
                self.start_fn_idx(k);
            } else {
                self.call_fn_idx(k);
            }
        }
        self.jobs.len() > n
    }

    pub(crate) fn call_items(&self) -> Vec<(String, Vec<Ty>, Ty)> {
        let mut out = vec![];
        for k in self.crossing_fns(&[]) {
            let name = self.call_export(k);
            let ft = &self.fn_types[k];
            let mut params = vec![Ty::Fn(k)];
            params.extend(ft.params.iter().cloned());
            if ft.asy {
                out.push((name.clone(), params, Ty::Void));
                out.push((format!("{name}$result"), vec![], ft.ret.clone()));
            } else {
                out.push((name, params, ft.ret.clone()));
            }
        }
        out
    }

    fn call_sync(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = self.fn_types[k].clone();
        let mut params = vec![Ty::Fn(k)];
        params.extend(ft.params.iter().cloned());
        let idx = self.call_fn_idx(k);
        let post = |cx: &mut Self| cx.e(I::Call(idx));
        self.entry(&[], &params, &ft.ret, &[], (&|_| {}, &post))
    }

    fn wrap_struct(&mut self, k: usize) -> usize {
        let ret = self.fn_types[k].ret.clone();
        let frame = self.value_frame(&ret);
        let name = format!("$call<{}>", self.ty_name(&Ty::Fn(k)));
        if let Some(i) = self.structs.iter().position(|s| s.name == name) {
            return i;
        }
        self.structs.push(Rc::new(StructDef {
            name,
            fields: vec![
                ("$state".into(), Ty::I64),
                ("$resume".into(), Ty::I64),
                (
                    "$sub".into(),
                    Ty::Null(Box::new(Ty::Struct(frame, Ro::Mut))),
                ),
            ],
            cls: None,
            ro: vec![],
        }));
        self.structs.len() - 1
    }

    fn call_start(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = self.fn_types[k].clone();
        let mut params = vec![Ty::Fn(k)];
        params.extend(ft.params.iter().cloned());
        let idx = self.start_fn_idx(k);
        let post = |cx: &mut Self| cx.e(I::Call(idx));
        self.entry(
            &[],
            &params,
            &Ty::Num(crate::types::Num::I32),
            &[],
            (&|_| {}, &post),
        )
    }

    fn start_fn_idx(&mut self, k: usize) -> u32 {
        if let Some(i) = self.start_fns.get(&k) {
            return *i;
        }
        let idx = self.fb + N_HELPERS + self.jobs.len() as u32;
        self.jobs.push(Rc::new(Job::StartFn(k)));
        Rc::make_mut(&mut self.start_fns).insert(k, idx);
        idx
    }

    pub(crate) fn start_fn(&mut self, k: usize) -> (Sig, WFunction) {
        let ft = self.fn_types[k].clone();
        self.begin_fn(&Ty::Num(crate::types::Num::I32), None);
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
            I::I64Load32U(ma(4, 2)),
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
        let ret = self.fn_types[k].ret.clone();
        let post = |cx: &mut Self| {
            if ret == Ty::Void {
                return;
            }
            cx.e(I::LocalGet(0));
            cx.e(I::I32Load(ma(WRAP_SUB, 2)));
            cx.load(&ret, 8);
        };
        self.entry(&[ValType::I32], &[], &ret, &[], (&|_| {}, &post))
    }

    fn call_resume(&mut self) -> (Sig, WFunction) {
        let ti = self.type_idx(vec![ValType::I32], vec![]);
        let mut f = WFunction::new([]);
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
            I::LocalGet(0),
            I::LocalGet(0),
            I::I32Load(ma(WRAP_SUB, 2)),
            I::I64Load(ma(0, 3)),
            I::I64Store(ma(0, 3)),
            I::End,
        ] {
            f.instruction(&i);
        }
        ((vec![ValType::I32], vec![]), f)
    }

    pub(crate) fn host_value(&self, k: usize) -> Option<FnSig> {
        self.call_hosts.get(&k).cloned()
    }
}

pub(crate) fn host_result(sig: &FnSig) -> Option<u32> {
    match sig.asy {
        Some(AsyncSig::Host { result }) => Some(result),
        _ => None,
    }
}
