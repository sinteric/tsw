use crate::check::Checked;
use crate::ir::ParamName;
use crate::types::Ty;
use crate::wit::{Field, FuncType, Interface, Item, Wit, param_name};

use super::Out;
use super::reach::Reach;

impl Out<'_> {
    fn signature(&self, names: &[ParamName], params: &[Ty], ret: &Ty, is_async: bool) -> FuncType {
        let named = names.iter().zip(params);
        FuncType {
            params: named
                .filter_map(|(n, t)| {
                    Some(match self.t.final_wit(t)? {
                        Wit::Option(w) if n.optional => Field::optional(&n.name, *w),
                        w => Field::new(&n.name, w),
                    })
                })
                .collect(),
            result: self.t.final_wit(ret),
            is_async,
        }
    }

    pub(crate) fn interface(&self, checked: &Checked) -> Interface {
        let reach = Reach::of(checked, self);
        let imports = self.wit_imports.iter().map(|h| Item {
            name: h.name.clone(),
            func: self.signature(&h.names, &h.params, &h.ret, h.asy),
            hosts: vec![],
        });
        let mut imports: Vec<Item> = imports.collect();
        imports.sort_by(|a, b| a.name.cmp(&b.name));
        imports.dedup_by(|a, b| a.name == b.name);
        let own = checked.exports.iter().map(|e| {
            let f = self.func(e.func);
            let params = f.params.iter().map(|p| f.locals[*p].ty.clone());
            let params: Vec<Ty> = params.collect();
            Item {
                name: e.name.clone(),
                func: self.signature(&e.names, &params, &f.ret, f.asy),
                hosts: reach.func(self, e.func),
            }
        });
        let calls = self.crossing.fns.iter().map(|&k| {
            let f = &self.t.fns[k];
            let mut params = vec![Ty::Fn(k)];
            params.extend(f.params.iter().cloned());
            let names = (0..params.len()).map(|i| ParamName::plain(param_name(i)));
            let names: Vec<ParamName> = names.collect();
            Item {
                name: self.call_export(k),
                func: self.signature(&names, &params, &f.ret, f.asy),
                hosts: reach.value(self, k),
            }
        });
        let mut exports: Vec<Item> = own.chain(calls).collect();
        exports.sort_by(|a, b| a.name.cmp(&b.name));
        Interface {
            imports,
            exports,
            types: checked.named.clone(),
        }
    }
}
