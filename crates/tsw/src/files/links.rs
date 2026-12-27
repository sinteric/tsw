use std::collections::{BTreeMap, HashMap, HashSet};

use oxc_span::Span;

use crate::CompileError;
use crate::syntax::named_by_language;
use crate::world::World;

use super::scan::{File, Sort, Top, Use, What};
use super::seal::{Sealed, sealed, seals};
use super::{Given, Spelling, Unit, fail, relative, with_fix};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Id {
    file: usize,
    top: usize,
}

pub(super) struct Links {
    pub(super) files: Vec<File>,
    by_path: HashMap<String, usize>,
    names: Vec<HashMap<String, Id>>,
    gives: Vec<BTreeMap<String, Id>>,
}

fn typed(f: &File, u: &Use, found: &Top) -> Result<(), CompileError> {
    let Some(word) = u.as_type.filter(|_| found.sort != Sort::Type) else {
        return Ok(());
    };
    let e = fail(
        &f.path,
        &f.src,
        u.span,
        Some("export-on-declarations"),
        format!(
            "`{}` is a value, not only a type: export it again without `type`",
            u.name
        ),
    );
    Err(with_fix(e, &f.src, word, String::new()))
}

impl Links {
    pub(super) fn of(
        files: Vec<File>,
        order: &[usize],
        world: Option<&World>,
    ) -> Result<Links, CompileError> {
        let paths = files.iter().enumerate();
        let mut links = Links {
            by_path: paths.map(|(i, f)| (f.path.clone(), i)).collect(),
            names: vec![HashMap::new(); files.len()],
            gives: vec![BTreeMap::new(); files.len()],
            files,
        };
        let mut classes = HashMap::new();
        for &fi in order {
            links.names[fi] = links.names_in(fi)?;
            links.gives[fi] = links.given_by(fi)?;
            links.one_host_class(fi, &mut classes)?;
        }
        for &fi in order {
            links.imported(fi, order, world)?;
        }
        Ok(links)
    }

    fn top(&self, id: Id) -> &Top {
        &self.files[id.file].tops[id.top]
    }

    fn own(&self, file: usize, name: &str) -> Option<Id> {
        let mut tops = self.files[file].tops.iter();
        let top = tops.position(|t| t.name == name)?;
        Some(Id { file, top })
    }

    fn names_in(&self, file: usize) -> Result<HashMap<String, Id>, CompileError> {
        let f = &self.files[file];
        let mut out = HashMap::new();
        for (top, t) in f.tops.iter().enumerate() {
            out.entry(t.name.clone()).or_insert(Id { file, top });
        }
        for l in &f.links {
            let What::Names(names) = &l.what else {
                continue;
            };
            for u in names {
                out.insert(u.here.clone(), self.found(f, self.by_path[&l.from], u)?);
            }
        }
        Ok(out)
    }

    fn given_by(&self, file: usize) -> Result<BTreeMap<String, Id>, CompileError> {
        let f = &self.files[file];
        let own = f.tops.iter().filter(|t| t.exported);
        let mut out: BTreeMap<String, Id> = own
            .map(|t| (t.name.clone(), self.names[file][&t.name]))
            .collect();
        for l in &f.links {
            let What::Again(names) = &l.what else {
                continue;
            };
            for u in names {
                let id = self.found(f, self.by_path[&l.from], u)?;
                typed(f, u, self.top(id))?;
                if out.insert(u.here.clone(), id).is_some() {
                    return Err(fail(
                        &f.path,
                        &f.src,
                        u.span,
                        Some("one-export-per-name"),
                        format!(
                            "`{0}` is exported twice: keep one of the two, or give this one another name, `{1} as other`",
                            u.here, u.name
                        ),
                    ));
                }
            }
        }
        let chosen: HashSet<String> = out.keys().cloned().collect();
        for l in f.links.iter().filter(|l| matches!(l.what, What::All)) {
            for (name, id) in &self.gives[self.by_path[&l.from]] {
                if chosen.contains(name) {
                    continue;
                }
                let before = *out.entry(name.clone()).or_insert(*id);
                if before != *id {
                    let (a, b) = (&self.files[before.file].path, &self.files[id.file].path);
                    let from = relative(&f.path, a);
                    return Err(fail(
                        &f.path,
                        &f.src,
                        l.spec,
                        Some("one-export-per-name"),
                        format!(
                            "`{name}` comes from {a} and from {b}, and a file gives one thing by a name: say which one with `export {{ {name} }} from \"{from}\"`"
                        ),
                    ));
                }
            }
        }
        Ok(out)
    }

    fn found(&self, f: &File, from: usize, u: &Use) -> Result<Id, CompileError> {
        if let Some(id) = self.gives[from].get(&u.name) {
            return Ok(*id);
        }
        let t = &self.files[from];
        let Some(id) = self.own(from, &u.name) else {
            return Err(fail(
                &f.path,
                &f.src,
                u.span,
                Some("known-export"),
                format!("{} has no `{}`", t.path, u.name),
            ));
        };
        let x = self.top(id);
        let e = fail(
            &t.path,
            &t.src,
            x.span,
            Some("known-export"),
            format!(
                "`{}` is imported by {} but not exported: write `export` before it",
                u.name, f.path
            ),
        );
        let at = Span::new(x.stmt, x.stmt);
        Err(with_fix(e, &t.src, at, "export ".into()))
    }

    fn one_host_class(
        &self,
        file: usize,
        seen: &mut HashMap<String, usize>,
    ) -> Result<(), CompileError> {
        let f = &self.files[file];
        for t in f.tops.iter().filter(|t| t.host_class) {
            let first = *seen.entry(t.name.clone()).or_insert(file);
            if first != file {
                let there = &self.files[first].path;
                return Err(fail(
                    &f.path,
                    &f.src,
                    t.span,
                    Some("one-host-name"),
                    format!(
                        "the host's class `{0}` is declared in {there} too, and the host has one class by that name: export it there and import it here, `import {{ {0} }} from \"{1}\"`",
                        t.name,
                        relative(&f.path, there)
                    ),
                ));
            }
        }
        Ok(())
    }

    fn imported(
        &self,
        file: usize,
        order: &[usize],
        world: Option<&World>,
    ) -> Result<(), CompileError> {
        let f = &self.files[file];
        for u in &f.free {
            let known = self.names[file].contains_key(&u.name)
                || named_by_language(&u.name)
                || world.is_some_and(|w| w.declares(&u.name));
            if known {
                continue;
            }
            let owners = order.iter().filter_map(|fi| self.own(*fi, &u.name));
            let owners: Vec<Id> = owners.collect();
            let exported = owners.iter().find(|id| self.top(**id).exported);
            let Some(owner) = exported.or(owners.first()) else {
                continue;
            };
            let there = &self.files[owner.file].path;
            let from = relative(&f.path, there);
            let e = fail(
                &f.path,
                &f.src,
                u.span,
                Some("import-what-you-use"),
                format!(
                    "`{0}` is declared in {there}: import it with `import {{ {0} }} from \"{from}\"`",
                    u.name
                ),
            );
            return Err(with_fix(
                e,
                &f.src,
                Span::new(0, 0),
                format!("import {{ {} }} from \"{from}\";\n", u.name),
            ));
        }
        Ok(())
    }

    fn spelled(&self, id: Id) -> String {
        sealed(&self.top(id).name, id.file)
    }

    pub(super) fn spelling(&self, units: &[Unit]) -> Result<Spelling, CompileError> {
        let mut out = Spelling::default();
        for unit in units {
            let f = &self.files[unit.file];
            out.starts.push((unit.start as u32, f.path.clone()));
            let mut put = |at: Span, id: Id| {
                let [from, to] = [at.start, at.end].map(|p| p + unit.start as u32);
                out.at.insert(from, (to, self.spelled(id)));
            };
            let tops = f.tops.iter().map(|t| (t.span, &t.name));
            let free = f.free.iter().map(|u| (u.span, &u.name));
            let places = f.places.iter().map(|(at, name)| (*at, name));
            for (at, name) in tops.chain(free).chain(places) {
                let Some(id) = self.names[unit.file].get(name) else {
                    continue;
                };
                if self.top(*id).sort.is_type() || !f.in_types.contains(&at.start) {
                    put(at, *id);
                }
            }
            for t in &f.through {
                let from = self.by_path[&f.links[t.link].from];
                put(t.at, self.found(f, from, &t.name)?);
            }
        }
        if let Some(main) = units.last() {
            out.main = self.given(main.file)?;
        }
        Ok(out)
    }

    fn given(&self, main: usize) -> Result<Given, CompileError> {
        let f = &self.files[main];
        for l in &f.links {
            let from = self.by_path[&l.from];
            let given: Vec<(Span, Id)> = match &l.what {
                What::Again(names) => {
                    let found = names.iter().map(|u| Ok((u.span, self.found(f, from, u)?)));
                    found.collect::<Result<_, CompileError>>()?
                }
                What::All => self.gives[from].values().map(|id| (l.spec, *id)).collect(),
                What::Names(_) | What::File(_) => continue,
            };
            let mut given = given.into_iter();
            if let Some((at, id)) = given.find(|(_, id)| self.top(*id).sort == Sort::Generic) {
                return Err(fail(
                    &f.path,
                    &f.src,
                    at,
                    Some("no-generic-export"),
                    format!(
                        "`{0}` is generic, and what the main file exports the host calls with fixed types: export a function that calls `{0}<...>` with the types it needs",
                        self.top(id).name
                    ),
                ));
            }
        }
        let mut out = Given::new();
        for (name, id) in self.gives[main].iter().filter(|(_, id)| id.file != main) {
            out.entry(self.spelled(*id)).or_default().push(name.clone());
        }
        Ok(out)
    }

    fn reached(&self, file: usize, id: Id) -> Option<String> {
        let own = &self.top(id).name;
        let names = &self.names[file];
        if names.get(own) == Some(&id) {
            return Some(own.clone());
        }
        let here = names.iter().filter(|(_, x)| **x == id).map(|(n, _)| n);
        let through = self.files[file].links.iter().filter_map(|l| {
            let What::File(space) = &l.what else {
                return None;
            };
            let mut gives = self.gives[self.by_path[&l.from]].iter();
            let (name, _) = gives.find(|(_, x)| **x == id)?;
            Some(format!("{space}.{name}"))
        });
        here.min().cloned().or_else(|| through.min())
    }

    pub(super) fn shown(&self, file: usize, text: &str) -> (String, bool) {
        let all: Vec<_> = seals(text)
            .into_iter()
            .map(|s| {
                let id = self.own(s.file, &s.name);
                (id.and_then(|id| self.reached(file, id)), s)
            })
            .collect();
        let mut out = String::new();
        let mut clear = true;
        let mut from = 0;
        for (here, s) in &all {
            out.push_str(&text[from..s.at.start]);
            from = s.at.end;
            if let Some(here) = here {
                out.push_str(here);
                continue;
            }
            if s.name.is_empty() {
                out.push_str(&self.files[s.file].path);
                continue;
            }
            out.push_str(&s.name);
            let two = |(_, o): &(Option<String>, Sealed)| o.name == s.name && o.file != s.file;
            if self.names[file].contains_key(&s.name) || all.iter().any(two) {
                clear = false;
                out.push_str(" (in ");
                out.push_str(&self.files[s.file].path);
                out.push(')');
            }
        }
        out.push_str(&text[from..]);
        (out, clear)
    }
}
