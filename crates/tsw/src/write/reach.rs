use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use crate::check::Checked;
use crate::crossed::fns_among;
use crate::ir::{Back, Expr, FuncId, HostId, Kind, Lib, Shape, Stmt, StmtKind, Target, Wait};
use crate::types::Ty;
use crate::visit::{Visit, walk_expr, walk_func, walk_stmt};

use super::Out;
use super::groups::groups;
use super::throws::value_sig;

#[derive(Default)]
struct Uses {
    funcs: Vec<FuncId>,
    hosts: Vec<HostId>,
}

struct Walk<'a> {
    checked: &'a Checked,
    uses: Uses,
}

impl Walk<'_> {
    fn target(&mut self, t: Target) {
        match t {
            Target::Func(f) => self.uses.funcs.push(f),
            Target::Host(h) => self.uses.hosts.push(h),
        }
    }

    fn back(&mut self, back: &Back) {
        if let Back::Named(t) = back {
            self.target(*t);
        }
    }
}

impl<'a> Visit<'a> for Walk<'a> {
    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Wait(_, Wait::Call(f, _)) => self.uses.funcs.push(*f),
            StmtKind::Wait(_, Wait::Host(h, _)) => self.uses.hosts.push(*h),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn expr(&mut self, x: &'a Expr) {
        match &x.kind {
            Kind::Call(f, _) | Kind::Begin(f, _) | Kind::Closure(f) | Kind::Generator(f, _) => {
                self.uses.funcs.push(*f)
            }
            Kind::Host(h, _) => self.uses.hosts.push(*h),
            Kind::Each(e) => self.back(&e.back),
            Kind::Walk(w) => self.back(&w.back),
            Kind::Lib(Lib::Drop, on) => {
                let resources = &self.checked.types.resources;
                let dropped = on.iter().filter_map(|x| match x.ty.there() {
                    Ty::Res(i) => Some(resources[*i].drop),
                    _ => None,
                });
                self.uses.hosts.extend(dropped);
            }
            _ => {}
        }
        walk_expr(self, x);
    }
}

fn uses(checked: &Checked) -> Vec<Uses> {
    let of = |f: &Option<crate::ir::Func>| {
        let mut w = Walk {
            checked,
            uses: Uses::default(),
        };
        if let Some(f) = f {
            if let Shape::Named { target, .. } = f.shape {
                w.target(target);
            }
            walk_func(&mut w, f);
        }
        w.uses
    };
    checked.funcs.iter().map(of).collect()
}

pub(crate) fn calls(checked: &Checked) -> Vec<Vec<FuncId>> {
    uses(checked).into_iter().map(|u| u.funcs).collect()
}

pub(crate) fn reached(calls: &[Vec<FuncId>], from: Vec<FuncId>) -> HashSet<FuncId> {
    let mut left = from;
    let mut used: HashSet<FuncId> = left.iter().copied().collect();
    while let Some(f) = left.pop() {
        left.extend(calls[f].iter().filter(|g| used.insert(**g)));
    }
    used
}

pub(crate) fn drop_unused(checked: &mut Checked) {
    let doubtful = std::mem::take(&mut checked.doubtful);
    if doubtful.is_empty() {
        return;
    }
    let calls = calls(checked);
    let from = (0..calls.len()).filter(|f| !doubtful.contains(f)).collect();
    let used = reached(&calls, from);
    for f in doubtful.difference(&used) {
        checked.funcs[*f] = None;
    }
}

fn value_type(checked: &Checked, f: FuncId) -> Option<usize> {
    match checked.funcs[f].as_ref()?.shape {
        Shape::Value { ty, .. } | Shape::Named { ty, .. } => Some(ty),
        _ => None,
    }
}

type Hosts = Rc<BTreeSet<usize>>;

pub(crate) struct Reach<'a> {
    checked: &'a Checked,
    hosts: Vec<Hosts>,
}

fn edges(checked: &Checked, out: &Out<'_>, uses: Vec<Uses>) -> Vec<(Vec<usize>, Vec<HostId>)> {
    let types = &checked.types;
    let first_type = uses.len();
    let crossing = out.call_hosts.keys().map(|k| value_sig(types, *k));
    let crossing: HashSet<_> = crossing.collect();
    let mut values: HashMap<_, Vec<FuncId>> = HashMap::new();
    let mut all = vec![];
    for (f, u) in uses.into_iter().enumerate() {
        let mut to = u.funcs;
        let mut given = vec![];
        if let Some(k) = value_type(checked, f) {
            values.entry(value_sig(types, k)).or_default().push(f);
            if crossing.contains(&value_sig(types, k)) {
                given = fns_among(types, &types.fns[k].params);
            }
        }
        for h in &u.hosts {
            given.extend(fns_among(types, [&checked.hosts[*h].ret]));
        }
        to.extend(given.iter().map(|k| first_type + k));
        all.push((to, u.hosts));
    }
    for k in 0..types.fns.len() {
        let of = values.get(&value_sig(types, k));
        all.push((
            of.cloned().unwrap_or_default(),
            vec![checked.hosts.len() + k],
        ));
    }
    all
}

impl<'a> Reach<'a> {
    pub(crate) fn of(checked: &'a Checked, out: &Out<'_>) -> Reach<'a> {
        let (to, own): (Vec<_>, Vec<_>) = edges(checked, out, uses(checked)).into_iter().unzip();
        let mut hosts = vec![Hosts::default(); to.len()];
        for group in groups(&to) {
            let mut found = BTreeSet::new();
            for v in &group {
                found.extend(own[*v].iter().copied());
                for w in &to[*v] {
                    found.extend(hosts[*w].iter().copied());
                }
            }
            let found = Rc::new(found);
            for v in group {
                hosts[v] = Rc::clone(&found);
            }
        }
        Reach { checked, hosts }
    }

    fn names<'h>(&self, out: &Out<'_>, sets: impl IntoIterator<Item = &'h Hosts>) -> Vec<String> {
        let own = &self.checked.hosts;
        let all: BTreeSet<usize> = sets.into_iter().flat_map(|s| s.iter().copied()).collect();
        let mut names = vec![];
        for h in all {
            match own.get(h) {
                Some(h) => names.push(h.name.clone()),
                None => {
                    let like = out.crossing.like(&out.t, h - own.len());
                    names.extend(like.map(|k| out.value_import(k)));
                }
            }
        }
        names.sort_unstable();
        names.dedup();
        names
    }

    fn value_set(&self, k: usize) -> &Hosts {
        &self.hosts[self.checked.funcs.len() + k]
    }

    pub(crate) fn func(&self, out: &Out<'_>, f: FuncId) -> Vec<String> {
        let func = self.checked.funcs[f].as_ref();
        let params = func.map(|func| func.params.iter().map(|p| &func.locals[*p].ty));
        let given = fns_among(&self.checked.types, params.into_iter().flatten());
        let given = given.into_iter().map(|k| self.value_set(k));
        self.names(out, given.chain([&self.hosts[f]]))
    }

    pub(crate) fn value(&self, out: &Out<'_>, k: usize) -> Vec<String> {
        self.names(out, [self.value_set(k)])
    }
}
