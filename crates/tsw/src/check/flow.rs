use std::collections::BTreeMap;

use crate::ir::LocalId;
use crate::types::Ty;

use super::Check;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Path<'s> {
    pub(crate) root: LocalId,
    pub(crate) names: Vec<&'s str>,
}

type Known = BTreeMap<LocalId, Vec<(Vec<String>, Ty)>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Flow {
    pub(crate) live: bool,
    known: Known,
    unset: Vec<String>,
}

impl Flow {
    pub(crate) fn start() -> Flow {
        Flow {
            live: true,
            ..Flow::default()
        }
    }

    pub(crate) fn dead() -> Flow {
        Flow::default()
    }

    pub(crate) fn get(&self, p: &Path<'_>) -> Option<&Ty> {
        self.known
            .get(&p.root)?
            .iter()
            .find(|(n, _)| same(n, &p.names))
            .map(|(_, t)| t)
    }

    pub(crate) fn learn(&mut self, p: &Path<'_>, t: Ty) {
        let at = self.known.entry(p.root).or_default();
        at.retain(|(n, _)| !starts(n, &p.names));
        at.push((p.names.iter().map(|n| (*n).to_owned()).collect(), t));
    }

    pub(crate) fn forget(&mut self, p: &Path<'_>) {
        if p.names.is_empty() {
            self.known.remove(&p.root);
            return;
        }
        if let Some(at) = self.known.get_mut(&p.root) {
            at.retain(|(n, _)| !starts(n, &p.names));
            if at.is_empty() {
                self.known.remove(&p.root);
            }
        }
    }

    pub(crate) fn forget_root(&mut self, root: LocalId) {
        self.known.remove(&root);
    }

    pub(crate) fn closed(&self, lets: &[LocalId]) -> Flow {
        let mut known = Known::new();
        for (root, at) in &self.known {
            if lets.contains(root) {
                continue;
            }
            if let Some(whole) = at.iter().find(|(n, _)| n.is_empty()) {
                known.insert(*root, vec![whole.clone()]);
            }
        }
        Flow {
            live: true,
            known,
            unset: self.unset.clone(),
        }
    }

    pub(crate) fn unset(&mut self, names: Vec<String>) {
        self.unset = names;
    }

    pub(crate) fn set_field(&mut self, name: &str) {
        self.unset.retain(|n| n != name);
    }

    pub(crate) fn first_unset(&self) -> Option<&str> {
        self.unset.first().map(String::as_str)
    }

    pub(crate) fn is_unset(&self, name: &str) -> bool {
        self.unset.iter().any(|n| n == name)
    }
}

fn same(a: &[String], b: &[&str]) -> bool {
    a.len() == b.len() && starts(a, b)
}

fn starts(a: &[String], b: &[&str]) -> bool {
    a.len() >= b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}

impl Check<'_> {
    pub(crate) fn join(&self, a: Flow, b: Flow) -> Flow {
        if !a.live {
            return b;
        }
        if !b.live || a == b {
            return a;
        }
        let mut known = Known::new();
        for (root, at) in &a.known {
            let Some(other) = b.known.get(root) else {
                continue;
            };
            let mut kept = vec![];
            for (n, t) in at {
                let Some((_, u)) = other.iter().find(|(m, _)| m == n) else {
                    continue;
                };
                if let Some(j) = self.wider(t, u) {
                    kept.push((n.clone(), j));
                }
            }
            if !kept.is_empty() {
                known.insert(*root, kept);
            }
        }
        let mut unset = a.unset;
        for n in b.unset {
            if !unset.contains(&n) {
                unset.push(n);
            }
        }
        Flow {
            live: true,
            known,
            unset,
        }
    }

    fn wider(&self, a: &Ty, b: &Ty) -> Option<Ty> {
        match (a, b) {
            (a, b) if a == b => Some(a.clone()),
            (
                Ty::Variant(u, _, r) | Ty::Cases(u, _, r),
                Ty::Variant(w, _, q) | Ty::Cases(w, _, q),
            ) if u == w && r == q => {
                let mut all = self.t.cases_of(a);
                all.extend(self.t.cases_of(b));
                all.sort_unstable();
                all.dedup();
                (all.len() < self.t.unions[*u].variants.len())
                    .then(|| self.t.of_cases(*u, &all, *r))
            }
            _ => None,
        }
    }

    pub(crate) fn live(&self) -> bool {
        self.fr().flow.live
    }

    pub(crate) fn stop_here(&mut self) {
        self.f().flow = Flow::dead();
    }

    pub(crate) fn take_flow(&mut self) -> Flow {
        std::mem::take(&mut self.f().flow)
    }

    pub(crate) fn join_flow(&mut self, other: Flow) {
        let mine = self.take_flow();
        let j = self.join(mine, other);
        self.f().flow = j;
    }
}
