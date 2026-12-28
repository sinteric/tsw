use std::collections::HashMap;
use std::rc::Rc;

use wasm_encoder::{Function as WFunction, Instruction as I, ValType};

use crate::check::kept_in_env;
use crate::crossed::Crossed;
use crate::ir::{Capture, Export, Func, FuncId, Host, Shape, Src};
use crate::layout::N_HELPERS;
use crate::types::{Ro, StructDef, Ty};

use super::Out;
use super::across::Trees;
use super::shape::{MAX_FLAT_PARAMS, Sig, is_compound};

#[derive(Clone)]
pub(crate) struct Import {
    pub(crate) name: String,
    pub(crate) params: Vec<ValType>,
    pub(crate) results: Vec<ValType>,
}

#[derive(Clone, Copy)]
pub(crate) struct HostAt {
    pub(crate) idx: u32,
    pub(crate) result: Option<u32>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct FnAt {
    pub(crate) idx: u32,
    pub(crate) resume: u32,
    pub(crate) frame: usize,
    pub(crate) slot: Option<u32>,
}

#[derive(Clone, Copy)]
pub(crate) enum Job {
    Body(FuncId),
    AsyncBody(FuncId),
    AsyncStart(FuncId),
    AsyncResult(FuncId),
    CallFn(usize),
    StartFn(usize),
}

impl<'c> Out<'c> {
    pub(crate) fn add_import(&mut self, i: Import) -> u32 {
        self.imports.push(i);
        self.imports.len() as u32 - 1
    }

    pub(crate) fn import_fn(&mut self, h: Host) -> HostAt {
        let now = if h.asy { &Ty::Void } else { &h.ret };
        let (pv, rv) = self.host_sig(&h.params, now);
        let idx = self.add_import(Import {
            name: h.name.clone(),
            params: pv,
            results: if h.asy { vec![ValType::I32] } else { rv },
        });
        let result = h.asy.then(|| {
            let (params, results) = self.host_sig(&[], &h.ret);
            self.add_import(Import {
                name: format!("[result]{}", h.name),
                params,
                results,
            })
        });
        self.wit_imports.push(h);
        HostAt { idx, result }
    }

    pub(crate) fn plan(&mut self, exports: &[Export]) -> Vec<(String, u32)> {
        let mut named: HashMap<&str, HostAt> = HashMap::new();
        for h in self.hosts {
            let at = match named.get(h.name.as_str()) {
                Some(at) => *at,
                None => self.import_fn(h.clone()),
            };
            named.insert(&h.name, at);
            self.host_at.push(at);
        }
        for ex in exports {
            let f = self.func(ex.func);
            let params: Vec<Ty> = f.params.iter().map(|p| f.locals[*p].ty.clone()).collect();
            if f.asy {
                let result = format!("{}$result", ex.name);
                self.boundary.insert(ex.name.clone(), (params, Ty::Void));
                self.boundary.insert(result, (vec![], f.ret.clone()));
            } else {
                self.boundary
                    .insert(ex.name.clone(), (params, f.ret.clone()));
            }
        }
        if !self.t.resources.is_empty() || !self.crossing.fns.is_empty() {
            self.need_keep();
        }
        self.import_crossing();
        self.fb = self.imports.len() as u32;
        self.place_fns();
        self.origins = self.origins();
        self.fix_constants();
        let jobs = self.jobs(exports);
        if self.together.is_some() {
            let waits = jobs.iter().filter_map(|job| match job {
                Job::AsyncBody(f) => Some(*f),
                _ => None,
            });
            let steps = |f: &FuncId| matches!(self.func(*f).shape, Shape::Steps(_));
            self.woken = waits.filter(|f| !steps(f)).collect();
        }
        let first = self.fb + N_HELPERS + jobs.len() as u32 + self.n_lifts;
        self.trees = Trees::new(self.trees_across(exports), first);
        for (next, job) in (self.fb + N_HELPERS..).zip(jobs) {
            match job {
                Job::Body(f) | Job::AsyncStart(f) => self.fn_at[f].idx = next,
                Job::AsyncBody(f) => self.fn_at[f].resume = next,
                Job::AsyncResult(_) => {}
                Job::CallFn(k) | Job::StartFn(k) => {
                    self.call_fns.insert(k, next);
                }
            }
        }
        let mut out = vec![];
        for ex in exports {
            let at = self.fn_at[ex.func];
            out.push((ex.name.clone(), at.idx));
            if self.func(ex.func).asy {
                out.push((format!("{}$resume", ex.name), at.resume));
                out.push((format!("{}$result", ex.name), at.idx + 1));
            }
        }
        out
    }

    fn trees_across(&self, exports: &[Export]) -> Vec<Ty> {
        let mut all = Crossed::of(&self.t, &self.wit_imports, exports, self.funcs).seen;
        all.retain(|t| self.t.is_tree(t));
        all
    }

    fn place_fns(&mut self) {
        for (k, f) in self.funcs.iter().enumerate() {
            let mut at = FnAt::default();
            let Some(f) = f else {
                self.fn_at.push(at);
                continue;
            };
            if f.asy && !matches!(f.shape, Shape::Named { .. }) {
                at.frame = match f.shape {
                    Shape::Steps(st) => self.steps_frame(k, st),
                    _ => self.new_frame(&f.name, &f.ret),
                };
            }
            if let Shape::Value { .. } | Shape::Named { .. } = f.shape {
                at.slot = Some(self.n_lifts);
                self.n_lifts += 1 + u32::from(f.asy);
                let caps: &[Capture] = match &f.shape {
                    Shape::Value { caps, .. } => caps,
                    _ => &[],
                };
                let ptrs = self.env_fields(f, caps);
                self.env_ptrs.push(ptrs);
                if f.asy {
                    self.env_ptrs.push(vec![]);
                }
            }
            self.fn_at.push(at);
        }
    }

    fn new_frame(&mut self, name: &str, ret: &Ty) -> usize {
        let def = StructDef::of(format!("{name}$frame"), self.frame_head(ret));
        self.t.structs.push(Rc::new(def));
        self.t.structs.len() - 1
    }

    fn env_fields(&mut self, f: &Func, caps: &[Capture]) -> Vec<(u32, Ty)> {
        let mut out = vec![];
        let mut at = 8;
        for c in caps {
            let l = &f.locals[c.inner];
            if let Src::Me = c.src {
                continue;
            }
            if let Src::Cell(_) = c.src {
                out.push((at, self.cell_ty(&l.ty)));
                at += 8;
                continue;
            }
            if kept_in_env(&l.ty) {
                out.push((at, l.ty.clone()));
            }
            at += 8 * l.ty.slots();
        }
        out
    }

    pub(crate) fn jobs(&self, exports: &[Export]) -> Vec<Job> {
        let mut out = vec![];
        let made = self.funcs.iter().enumerate();
        for (k, f) in made.filter_map(|(k, f)| Some((k, f.as_ref()?))) {
            match &f.shape {
                Shape::Named { .. } => {}
                Shape::Constant if !self.constants.contains(&k) || self.fixed.contains_key(&k) => {}
                Shape::Value { .. } if !f.asy => {}
                _ if f.span.start >= self.library && !self.library_used.contains(&k) => {}
                _ if f.asy => {
                    out.extend([Job::AsyncBody(k), Job::AsyncStart(k)]);
                    if exports.iter().any(|e| e.func == k) {
                        out.push(Job::AsyncResult(k));
                    }
                }
                _ => out.push(Job::Body(k)),
            }
        }
        for k in self.crossing.fns.iter().copied() {
            out.push(if self.t.fns[k].asy {
                Job::StartFn(k)
            } else {
                Job::CallFn(k)
            });
        }
        out
    }

    pub(crate) fn raising(&self, exports: &[Export]) -> Vec<u32> {
        let mut out = vec![];
        for ex in exports {
            if self.throws.func(ex.func) {
                let at = self.fn_at[ex.func];
                out.push(at.idx);
                if self.func(ex.func).asy {
                    out.push(at.resume);
                }
            }
        }
        out
    }

    pub(crate) fn resume_wrapper(&mut self, inner: u32) -> (Sig, WFunction) {
        self.begin_fn(&Ty::Void);
        self.n_params = 1;
        self.e(I::LocalGet(0));
        self.e(I::Call(inner));
        self.raised_out(true);
        ((vec![ValType::I32], vec![]), self.end_fn())
    }

    pub(crate) fn needs_wrapper(&self, params: &[Ty], ret: &Ty) -> bool {
        let flat: usize = params.iter().map(|t| self.cflat(t).len()).sum();
        flat > MAX_FLAT_PARAMS
            || self.any_changes && matches!(ret, Ty::Fn(_))
            || params
                .iter()
                .chain([ret])
                .any(|t| *t == Ty::Str || is_compound(t))
            || params
                .iter()
                .any(|t| matches!(t, Ty::Lits(_) | Ty::Nums(..) | Ty::Bool | Ty::Places))
    }

    pub(crate) fn export_wrapper(
        &mut self,
        (inner, throws): (u32, bool),
        params: &[Ty],
        ret: &Ty,
        (inner_params, inner_results): Sig,
    ) -> (Sig, WFunction) {
        let taken: usize = params.iter().map(|t| t.vals().len()).sum();
        let extra: Vec<ValType> = inner_params.into_iter().skip(taken).collect();
        let post = |cx: &mut Self| {
            cx.e(I::Call(inner));
            cx.raised_out(throws);
        };
        let ((p, r), body) = self.entry(&[], params, ret, &extra, (&|_| {}, &post));
        if *ret == Ty::Void {
            return ((p, inner_results), body);
        }
        ((p, r), body)
    }

    pub(crate) fn cell_ty(&mut self, t: &Ty) -> Ty {
        let fields = vec![("value".into(), t.clone())];
        let name = format!("$cell<{}>", self.t.name(t));
        Ty::Struct(self.own_struct(name, fields), Ro::Mut)
    }

    pub(crate) fn value_frame(&mut self, ret: &Ty) -> usize {
        let name = format!("$frame<{}>", self.t.name(ret));
        self.own_struct(name, self.frame_head(ret))
    }

    pub(crate) fn own_struct(&mut self, name: String, fields: Vec<(String, Ty)>) -> usize {
        let known = self.t.structs.iter().position(|s| s.name == name);
        known.unwrap_or_else(|| {
            self.t.structs.push(Rc::new(StructDef::of(name, fields)));
            self.t.structs.len() - 1
        })
    }
}
