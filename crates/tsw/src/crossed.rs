use crate::ir::{Export, Func, Host};
use crate::types::{Ro, Ty};
use crate::typetab::Types;

pub(crate) struct Crossed<'t> {
    t: &'t Types,
    pub(crate) fns: Vec<usize>,
    pub(crate) owns: Vec<usize>,
    pub(crate) seen: Vec<Ty>,
}

pub(crate) fn fns_among<'t>(t: &'t Types, ts: impl IntoIterator<Item = &'t Ty>) -> Vec<usize> {
    let mut found = Crossed::new(t);
    found.all(ts);
    found.fns
}

impl<'t> Crossed<'t> {
    fn new(t: &'t Types) -> Crossed<'t> {
        Crossed {
            t,
            fns: vec![],
            owns: vec![],
            seen: vec![],
        }
    }

    pub(crate) fn of(
        t: &'t Types,
        hosts: &[Host],
        exports: &[Export],
        funcs: &[Option<Func>],
    ) -> Crossed<'t> {
        let mut found = Crossed::new(t);
        for h in hosts {
            found.all(h.params.iter().chain([&h.ret]));
        }
        for e in exports {
            let f = funcs[e.func].as_ref();
            let f = f.expect("an exported function has a body");
            found.all(f.params.iter().map(|p| &f.locals[*p].ty).chain([&f.ret]));
        }
        found
    }

    fn all<'a>(&mut self, ts: impl IntoIterator<Item = &'a Ty>) {
        for t in ts {
            self.ty(t);
        }
    }

    fn first(&mut self, t: Ty) -> bool {
        let first = !self.seen.contains(&t);
        if first {
            self.seen.push(t);
        }
        first
    }

    fn ty(&mut self, t: &Ty) {
        let types = self.t;
        match t {
            Ty::Fn(k) => {
                if self.fns.contains(k) {
                    return;
                }
                self.fns.push(*k);
                let ft = &types.fns[*k];
                self.all(ft.params.iter().chain([&ft.ret]));
            }
            Ty::Array(x, ..) | Ty::Null(x, _) => self.ty(x),
            Ty::Struct(i, _) if self.first(Ty::Struct(*i, Ro::Mut)) => {
                if let Some(own) = &types.structs[*i].own {
                    self.owns.push(*i);
                    self.all(&own.args);
                    return;
                }
                self.all(types.fields(*i).iter().map(|(_, t)| t));
            }
            Ty::Mix(all) if self.first(t.plain()) => self.all(&**all),
            Ty::Union(u, _) | Ty::Cases(u, _, _) if self.first(Ty::Union(*u, Ro::Mut)) => {
                for v in &types.unions[*u].variants {
                    self.ty(&Ty::Struct(*v, Ro::Mut));
                }
            }
            _ => {}
        }
    }
}
