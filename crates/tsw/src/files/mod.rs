use std::collections::{HashMap, HashSet};

use oxc_span::Span;

use crate::sites::TrapSite;
use crate::sitetable::{line_starts, place};
use crate::{CompileError, Fix, in_prelude, line_col};

mod scan;

pub(crate) use scan::EXPORT_FORM;
use scan::{File, Sort, Top, Use, What, dir, places_of, scan};

const SEAL: char = '\u{E000}';

pub(crate) fn unsealed(name: &str) -> String {
    name.replace(SEAL, "")
}

#[derive(Default)]
pub(crate) struct Spelling {
    pub(crate) at: HashMap<u32, (u32, String)>,
    pub(crate) main: HashSet<String>,
}

pub(crate) struct Unit {
    pub(crate) path: String,
    pub(crate) start: usize,
    pub(crate) len: usize,
}

pub(crate) struct Bundle {
    pub(crate) text: String,
    pub(crate) units: Vec<Unit>,
    pub(crate) prelude: usize,
    pub(crate) spelling: Spelling,
}

fn fail(
    path: &str,
    src: &str,
    span: Span,
    rule: Option<&'static str>,
    msg: String,
) -> CompileError {
    let (line, col) = line_col(src, span);
    CompileError {
        msg,
        line,
        col,
        file: Some(path.to_owned()),
        rule,
        ..CompileError::default()
    }
}

fn with_fix(mut e: CompileError, src: &str, at: Span, text: String) -> CompileError {
    let (line, col) = line_col(src, at);
    e.fix = Some(Box::new(Fix {
        start: at.start as usize,
        end: at.end as usize,
        line,
        col,
        text,
    }));
    e
}

fn relative(from: &str, to: &str) -> String {
    let a = dir(from);
    let b: Vec<&str> = to.split('/').collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let ups = a.len() - common;
    let rest = b[common..].join("/");
    if ups == 0 {
        format!("./{rest}")
    } else {
        format!("{}{rest}", "../".repeat(ups))
    }
}

fn load(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<(Vec<File>, Vec<usize>), CompileError> {
    let entry = entry.trim_start_matches("./").to_owned();
    let Some(src) = read(&entry) else {
        return Err(CompileError {
            msg: format!("no file `{entry}`"),
            file: Some(entry),
            rule: Some("import-from-files"),
            ..CompileError::default()
        });
    };
    let mut files = vec![scan(&entry, src)?];
    let mut by_path = HashMap::from([(entry, 0usize)]);
    let mut done = vec![false];
    let mut order = vec![];
    let mut stack = vec![(0usize, 0usize)];
    while let Some(&(fi, k)) = stack.last() {
        if k == files[fi].links.len() {
            stack.pop();
            done[fi] = true;
            order.push(fi);
            continue;
        }
        if let Some(top) = stack.last_mut() {
            top.1 += 1;
        }
        let imp = &files[fi].links[k];
        let at = |rule: &'static str, msg: String| {
            fail(&files[fi].path, &files[fi].src, imp.spec, Some(rule), msg)
        };
        match by_path.get(&imp.from) {
            Some(&ti) if done[ti] => {}
            Some(&ti) => {
                let from = stack.iter().position(|&(f, _)| f == ti).unwrap_or(0);
                let mut ring: Vec<&str> = stack[from..]
                    .iter()
                    .map(|&(f, _)| files[f].path.as_str())
                    .collect();
                ring.push(&files[ti].path);
                return Err(at(
                    "no-import-cycles",
                    format!(
                        "imports go in a circle: {}. Move what both files need into a file that neither imports",
                        ring.join(" -> ")
                    ),
                ));
            }
            None => {
                let path = imp.from.clone();
                let Some(src) = read(&path) else {
                    return Err(at("import-from-files", format!("no file `{path}`")));
                };
                let f = scan(&path, src)?;
                by_path.insert(path, files.len());
                files.push(f);
                done.push(false);
                stack.push((files.len() - 1, 0));
            }
        }
    }
    Ok((files, order))
}

fn check(files: &[File], order: &[usize]) -> Result<(), CompileError> {
    let mut owner: HashMap<&str, usize> = HashMap::new();
    for &fi in order {
        for t in &files[fi].tops {
            match owner.get(t.name.as_str()) {
                Some(&o) if o != fi => {
                    return Err(fail(
                        &files[fi].path,
                        &files[fi].src,
                        t.span,
                        Some("one-name-per-program"),
                        format!(
                            "`{}` is declared in {} too: every top-level name in a program is different, so give one of them another name",
                            t.name, files[o].path
                        ),
                    ));
                }
                _ => {
                    owner.insert(&t.name, fi);
                }
            }
        }
    }
    let links = Links::of(files);
    for &fi in order {
        let f = &files[fi];
        for link in &f.links {
            let ti = links.by_path[link.from.as_str()];
            if let What::Names(names) | What::Again(names) = &link.what {
                for u in names {
                    let found = links.found(f, ti, u)?;
                    typed(f, u, found)?;
                }
            }
        }
        once(f)?;
        for u in &f.free {
            let Some(&o) = owner.get(u.name.as_str()) else {
                continue;
            };
            if o == fi {
                continue;
            }
            let from = relative(&f.path, &files[o].path);
            let e = fail(
                &f.path,
                &f.src,
                u.span,
                Some("import-what-you-use"),
                format!(
                    "`{}` is declared in {}: import it with `import {{ {} }} from \"{from}\"`",
                    u.name, files[o].path, u.name
                ),
            );
            return Err(with_fix(
                e,
                &f.src,
                Span::new(0, 0),
                format!("import {{ {} }} from \"{from}\";\n", u.name),
            ));
        }
    }
    Ok(())
}

fn once(f: &File) -> Result<(), CompileError> {
    let mut seen = HashSet::new();
    let again = f.links.iter().filter_map(|l| match &l.what {
        What::Again(names) => Some(names),
        What::Names(_) | What::File | What::All => None,
    });
    let twice = again.flatten().find(|u| !seen.insert(&u.name));
    twice.map_or(Ok(()), |u| {
        Err(fail(
            &f.path,
            &f.src,
            u.span,
            Some("one-name-per-program"),
            format!("`{}` is exported again twice: keep one of the two", u.name),
        ))
    })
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

struct Links<'f> {
    files: &'f [File],
    by_path: HashMap<&'f str, usize>,
}

impl<'f> Links<'f> {
    fn of(files: &'f [File]) -> Links<'f> {
        let by_path = files.iter().enumerate();
        Links {
            files,
            by_path: by_path.map(|(i, f)| (f.path.as_str(), i)).collect(),
        }
    }

    fn top(&self, file: usize, name: &str, seen: &mut HashSet<usize>) -> Option<(usize, &'f Top)> {
        if !seen.insert(file) {
            return None;
        }
        let f = &self.files[file];
        if let Some(t) = f.tops.iter().find(|t| t.name == name) {
            return Some((file, t));
        }
        f.links.iter().find_map(|l| {
            let gives = match &l.what {
                What::Again(names) => names.iter().any(|u| u.name == name),
                What::All => true,
                What::Names(_) | What::File => false,
            };
            let from = self.by_path[l.from.as_str()];
            let found = gives.then(|| self.top(from, name, seen))??;
            (found.1.exported || matches!(l.what, What::Again(_))).then_some(found)
        })
    }

    fn found(&self, f: &File, from: usize, u: &Use) -> Result<&'f Top, CompileError> {
        let t = &self.files[from];
        let Some((at, x)) = self.top(from, &u.name, &mut HashSet::new()) else {
            return Err(fail(
                &f.path,
                &f.src,
                u.span,
                Some("known-export"),
                format!("{} has no `{}`", t.path, u.name),
            ));
        };
        if x.exported {
            return Ok(x);
        }
        let t = &self.files[at];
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

    fn given(&self, file: usize) -> Result<HashSet<String>, CompileError> {
        let f = &self.files[file];
        let mut out: HashSet<String> = HashSet::new();
        for l in &f.links {
            let from = self.by_path[l.from.as_str()];
            let given = match &l.what {
                What::Again(names) => {
                    let names = names.iter();
                    names
                        .map(|u| self.found(f, from, u).map(|t| (u.span, t)))
                        .collect::<Result<Vec<_>, _>>()?
                }
                What::All => {
                    let mut tops = vec![];
                    self.all(from, &mut HashSet::new(), &mut tops);
                    tops.into_iter().map(|t| (l.spec, t)).collect()
                }
                What::Names(_) | What::File => continue,
            };
            for (at, t) in given {
                if t.sort == Sort::Generic {
                    return Err(fail(
                        &f.path,
                        &f.src,
                        at,
                        Some("no-generic-export"),
                        format!(
                            "`{0}` is generic, and what the main file exports the host calls with fixed types: export a function that calls `{0}<...>` with the types it needs",
                            t.name
                        ),
                    ));
                }
                out.insert(t.name.clone());
            }
        }
        Ok(out)
    }

    fn all(&self, file: usize, seen: &mut HashSet<usize>, out: &mut Vec<&'f Top>) {
        if !seen.insert(file) {
            return;
        }
        let f = &self.files[file];
        out.extend(f.tops.iter().filter(|t| t.exported));
        for l in &f.links {
            let from = self.by_path[l.from.as_str()];
            match &l.what {
                What::Again(names) => out.extend(
                    names
                        .iter()
                        .filter_map(|u| Some(self.top(from, &u.name, &mut HashSet::new())?.1)),
                ),
                What::All => self.all(from, seen, out),
                What::Names(_) | What::File => {}
            }
        }
    }

    fn spelling(&self, units: &[(usize, usize)]) -> Result<Spelling, CompileError> {
        let mut out = Spelling::default();
        let mut sealed = HashSet::new();
        for f in self.files {
            for t in &f.through {
                let from = self.by_path[f.links[t.link].from.as_str()];
                self.found(f, from, &t.name)?;
                if t.hidden {
                    sealed.insert(t.name.name.clone());
                }
            }
        }
        let spell = |name: &str| match sealed.contains(name) {
            true => format!("{name}{SEAL}"),
            false => name.to_owned(),
        };
        for &(fi, start) in units {
            let f = &self.files[fi];
            let mut put = |at: Span, name: &str| {
                let [from, to] = [at.start, at.end].map(|p| p + start as u32);
                out.at.insert(from, (to, spell(name)));
            };
            for t in &f.through {
                put(t.at, &t.name.name);
            }
            if sealed.iter().any(|n| f.src.contains(n.as_str())) {
                for (at, name) in places_of(&f.src, &sealed) {
                    put(at, &name);
                }
            }
        }
        if let Some((main, _)) = units.last() {
            out.main = self.given(*main)?.iter().map(|n| spell(n)).collect();
        }
        Ok(out)
    }
}

pub(crate) fn bundle(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prelude: &str,
) -> Result<Bundle, CompileError> {
    let (files, order) = load(entry, read)?;
    check(&files, &order)?;
    let mut text = prelude.to_owned();
    let mut units = vec![];
    for &fi in &order {
        let f = &files[fi];
        let mut bytes = f.src.clone().into_bytes();
        for b in &f.blanks {
            for c in &mut bytes[b.start as usize..b.end as usize] {
                if *c != b'\n' {
                    *c = b' ';
                }
            }
        }
        let start = text.len();
        text.push_str(&String::from_utf8_lossy(&bytes));
        text.push('\n');
        units.push(Unit {
            path: f.path.clone(),
            start,
            len: f.src.len(),
        });
    }
    let starts: Vec<(usize, usize)> = order
        .iter()
        .copied()
        .zip(units.iter().map(|u: &Unit| u.start))
        .collect();
    let spelling = Links::of(&files).spelling(&starts)?;
    Ok(Bundle {
        spelling,
        text,
        units,
        prelude: prelude.len(),
    })
}

impl Bundle {
    pub(crate) fn unit_at(&self, off: usize) -> &Unit {
        let i = self.units.partition_point(|u| u.start <= off);
        &self.units[i.saturating_sub(1)]
    }

    pub(crate) fn relocate(&self, mut e: CompileError) -> CompileError {
        if e.line == 0 {
            return e;
        }
        let off = offset(&self.text, e.line, e.col);
        if off < self.prelude {
            return in_prelude(e);
        }
        let u = self.unit_at(off);
        let src = &self.text[u.start..u.start + u.len];
        let rel = (off - u.start).min(src.len()) as u32;
        let (line, col) = line_col(src, Span::new(rel, rel));
        e.line = line;
        e.col = col;
        e.file = Some(u.path.clone());
        if let Some(f) = &mut e.fix {
            f.start = f.start.saturating_sub(u.start).min(src.len());
            f.end = f.end.saturating_sub(u.start).min(src.len());
            let (line, col) = line_col(src, Span::new(f.start as u32, f.end as u32));
            f.line = line;
            f.col = col;
        }
        e
    }
}

impl Bundle {
    pub(crate) fn relocate_sites(&self, sites: &mut [TrapSite]) {
        let mut starts: Vec<Vec<usize>> = vec![vec![]; self.units.len()];
        for s in sites {
            let i = self
                .units
                .partition_point(|u| u.start <= s.start)
                .saturating_sub(1);
            let u = &self.units[i];
            if starts[i].is_empty() {
                starts[i] = line_starts(&self.text[u.start..u.start + u.len]);
            }
            s.start = s.start.saturating_sub(u.start).min(u.len);
            s.end = s.end.saturating_sub(u.start).min(u.len);
            (s.line, s.col) = place(&starts[i], s.start);
            (s.end_line, s.end_col) = place(&starts[i], s.end);
            s.file = Some(u.path.clone());
        }
    }
}

fn offset(text: &str, line: usize, col: usize) -> usize {
    let mut start = 0;
    for _ in 1..line {
        match text[start..].find('\n') {
            Some(p) => start += p + 1,
            None => break,
        }
    }
    (start + col.saturating_sub(1)).min(text.len())
}
