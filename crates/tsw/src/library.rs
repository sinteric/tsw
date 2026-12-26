use std::collections::HashMap;
use std::sync::OnceLock;

const FILES: [&str; 3] = [
    include_str!("../lib/array.ts"),
    include_str!("../lib/number.ts"),
    include_str!("../lib/string.ts"),
];
pub(crate) const CHARACTERS: &str = "tsw$Array$from$text";

pub(crate) const PREFIX: &str = "tsw$";
const BEFORE: &str = "\n;\n";
const STARTS: [&str; 4] = ["function tsw$", "class tsw$", "const tsw$", "type tsw$"];

struct Part {
    text: &'static str,
    uses: Vec<usize>,
}

struct Library {
    parts: Vec<Part>,
    by_word: HashMap<&'static str, Vec<usize>>,
    by_name: HashMap<&'static str, usize>,
}

#[derive(Clone, Copy)]
struct Word<'a> {
    text: &'a str,
    member: bool,
}

fn name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$') || !b.is_ascii()
}

fn words(text: &str) -> impl Iterator<Item = Word<'_>> {
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut member = false;
    std::iter::from_fn(move || {
        while at < bytes.len() && !name_byte(bytes[at]) {
            if !bytes[at].is_ascii_whitespace() {
                member = bytes[at] == b'.';
            }
            at += 1;
        }
        let from = at;
        while at < bytes.len() && name_byte(bytes[at]) {
            at += 1;
        }
        let text = &text[from..at];
        (from < at).then(|| Word {
            text,
            member: std::mem::take(&mut member),
        })
    })
}

fn split(file: &'static str) -> Vec<&'static str> {
    let starts = std::iter::once(0).chain(file.match_indices('\n').map(|(i, _)| i + 1));
    let starts: Vec<usize> = starts
        .filter(|i| STARTS.iter().any(|s| file[*i..].starts_with(s)))
        .collect();
    let ends = starts.iter().skip(1).copied().chain([file.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(from, to)| &file[*from..to])
        .collect()
}

fn declared(text: &'static str) -> &'static str {
    words(text).nth(1).map_or("", |w| w.text)
}

pub(crate) fn shown(name: &str) -> &str {
    match name.strip_prefix(PREFIX) {
        Some(own) => own.split('$').nth(1).unwrap_or(own),
        None => name,
    }
}

impl Library {
    fn read() -> Library {
        let texts: Vec<&'static str> = FILES.into_iter().flat_map(split).collect();
        let mut out = Library {
            parts: vec![],
            by_word: HashMap::new(),
            by_name: HashMap::new(),
        };
        for (i, text) in texts.iter().enumerate() {
            let name = declared(text);
            out.by_name.insert(name, i);
            if name.matches('$').count() > 1 {
                out.by_word.entry(shown(name)).or_default().push(i);
            }
        }
        for text in texts {
            let uses = words(text).flat_map(|w| out.named(w)).collect();
            out.parts.push(Part { text, uses });
        }
        out
    }

    fn named(&self, w: Word<'_>) -> Vec<usize> {
        if w.text.starts_with(PREFIX) {
            return self.by_name.get(w.text).copied().into_iter().collect();
        }
        if !w.member {
            return vec![];
        }
        self.by_word.get(w.text).cloned().unwrap_or_default()
    }
}

fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(Library::read)
}

pub(crate) fn used_by(src: &str) -> String {
    let lib = library();
    let mut used = vec![false; lib.parts.len()];
    let mut todo: Vec<usize> = words(src).flat_map(|w| lib.named(w)).collect();
    if src.contains("...") {
        todo.push(lib.by_name[CHARACTERS]);
    }
    while let Some(i) = todo.pop() {
        if !std::mem::replace(&mut used[i], true) {
            todo.extend(&lib.parts[i].uses);
        }
    }
    let mut out = String::new();
    for (p, _) in lib.parts.iter().zip(used).filter(|(_, u)| *u) {
        if out.is_empty() {
            out.push_str(BEFORE);
        }
        out.push_str(p.text);
    }
    out
}
