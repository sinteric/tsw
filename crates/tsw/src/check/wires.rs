use std::rc::Rc;

use oxc_span::Span;

use crate::crossed::Crossed;
use crate::ir::{Export, FuncId, Target};
use crate::library::PREFIX;
use crate::types::{Own, Ty};
use crate::typetab::Wire;

use super::{C, Check};

impl Check<'_> {
    pub(crate) fn wire_types(&mut self, exports: &[Export]) {
        if !self.diags.is_empty() {
            return;
        }
        let owns = Crossed::of(&self.t, &self.hosts, exports, &self.done).owns;
        for st in owns {
            let made = self.wire(st);
            if let Some(wire) = self.told(made) {
                self.t.wires.insert(st, Rc::new(wire));
            }
        }
        self.run_jobs();
    }

    fn wire(&mut self, st: usize) -> C<Wire> {
        let own = self.t.structs[st].own.clone();
        let own = own.expect("only a type of the library has a form of its own");
        let out = self.wire_fn(&own, "_out")?;
        let into = self.wire_fn(&own, "_in")?;
        let ty = self.sigs[out].ret.clone();
        let pairs = match (&self.t.tuple(&ty), own.family()) {
            (Some((t, _)), "Map" | "Record" | "Partial" | "Keyed") => match self.t.fields(*t) {
                [(_, Ty::Array(k, ..)), (_, Ty::Array(v, ..))] => {
                    Some(((**k).clone(), (**v).clone()))
                }
                _ => unreachable!("a map crosses as its keys and its values"),
            },
            _ => None,
        };
        let count = match &own.args[..] {
            [Ty::Lits(set), _] if own.kind == "Keyed" => Some(self.t.lits[*set].members.len()),
            _ => None,
        };
        Ok(Wire {
            ty,
            pairs,
            count,
            out,
            into,
        })
    }

    fn wire_fn(&mut self, own: &Own, way: &str) -> C<FuncId> {
        let family = match own.family() {
            "Partial" => "Record",
            kind => kind,
        };
        let name = format!("{PREFIX}{family}${way}");
        let (name, _) = self
            .gfns
            .get_key_value(name.as_str())
            .unwrap_or_else(|| unreachable!("the library has `{name}`"));
        let args = own.args.iter().map(Ty::plain).collect();
        match self.inst_fn(name, args, Span::default())? {
            Target::Func(f) => Ok(f),
            Target::Host(_) => unreachable!("the library is part of the program"),
        }
    }
}
