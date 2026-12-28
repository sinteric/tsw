use std::collections::HashMap;

use oxc_span::Span;

use crate::sites::TrapSite;
use crate::sitetable::{line_starts, place};
use crate::world::World;
use crate::{CompileError, Fix, in_prelude, line_col};

mod links;
mod scan;
mod seal;

use links::Links;
pub(crate) use scan::{EXPORT_FORM, decl_names};
use scan::{File, dir, scan};
pub(crate) use seal::{file_mark, unsealed};

pub(crate) type Given = HashMap<String, Vec<String>>;

#[derive(Default)]
pub(crate) struct Spelling {
    pub(crate) at: HashMap<u32, (u32, String)>,
    pub(crate) main: Given,
    pub(crate) starts: Vec<(u32, String)>,
}

impl Spelling {
    pub(crate) fn file_at(&self, at: u32) -> Option<&(u32, String)> {
        let next = self.starts.partition_point(|(start, _)| *start <= at);
        self.starts.get(next.checked_sub(1)?)
    }
}

pub(crate) struct Texts<'s> {
    pub(crate) src: &'s str,
    pub(crate) entry_from: u32,
    pub(crate) spelling: &'s Spelling,
}

impl Texts<'_> {
    fn place(&self, at: Span, from: u32) -> (Option<&str>, usize, usize) {
        let file = self.spelling.file_at(at.start);
        let own = if at.start < self.entry_from {
            0
        } else {
            self.entry_from
        };
        let start = file.map_or(own, |(start, _)| *start);
        let (l, c) = crate::line_col(&self.src[start as usize..], at.move_left(start));
        let path = file.filter(|_| self.spelling.file_at(from) != file);
        (path.map(|(_, p)| p.as_str()), l, c)
    }

    pub(crate) fn at(&self, at: Span, from: u32) -> String {
        match self.place(at, from) {
            (Some(file), l, c) => format!("{file}:{l}:{c}"),
            (None, l, c) => format!("{l}:{c}"),
        }
    }

    pub(crate) fn line(&self, at: Span, from: u32) -> String {
        match self.place(at, from) {
            (Some(file), l, _) => format!("line {l} of {file}"),
            (None, l, _) => format!("line {l}"),
        }
    }
}

pub(crate) struct Unit {
    file: usize,
    pub(crate) path: String,
    pub(crate) start: usize,
    pub(crate) len: usize,
}

pub(crate) struct Bundle {
    pub(crate) text: String,
    pub(crate) units: Vec<Unit>,
    pub(crate) prelude: usize,
    pub(crate) spelling: Spelling,
    links: Links,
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

pub(crate) fn bundle(
    entry: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prelude: &str,
    world: Option<&World>,
) -> Result<Bundle, CompileError> {
    let (files, order) = load(entry, read)?;
    let links = Links::of(files, &order, world)?;
    let mut text = prelude.to_owned();
    let mut units = vec![];
    for &fi in &order {
        let f = &links.files[fi];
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
            file: fi,
            path: f.path.clone(),
            start,
            len: f.src.len(),
        });
    }
    let spelling = links.spelling(&units)?;
    Ok(Bundle {
        links,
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
        let off = offset(&self.text, e.line, e.col);
        if e.line == 0 || off < self.prelude {
            e.msg = unsealed(&e.msg);
            return if e.line == 0 { e } else { in_prelude(e) };
        }
        let u = self.unit_at(off);
        e.msg = self.links.shown(u.file, &e.msg).0;
        let src = &self.text[u.start..u.start + u.len];
        let rel = (off - u.start).min(src.len()) as u32;
        let (line, col) = line_col(src, Span::new(rel, rel));
        e.line = line;
        e.col = col;
        e.file = Some(u.path.clone());
        e.fix = e.fix.and_then(|mut f| {
            let (text, clear) = self.links.shown(u.file, &f.text);
            f.text = text;
            clear.then_some(f)
        });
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
