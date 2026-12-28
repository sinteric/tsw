use std::collections::HashMap;
use std::sync::OnceLock;

use crate::limits::blank;

const FILES: [&str; 20] = [
    include_str!("../lib/address.ts"),
    include_str!("../lib/array.ts"),
    include_str!("../lib/bytes.ts"),
    include_str!("../lib/calendar.ts"),
    include_str!("../lib/collections.ts"),
    include_str!("../lib/console.ts"),
    include_str!("../lib/errors.ts"),
    include_str!("../lib/float.ts"),
    include_str!("../lib/json.ts"),
    include_str!("../lib/math.ts"),
    include_str!("../lib/moments.ts"),
    include_str!("../lib/number.ts"),
    include_str!("../lib/order.ts"),
    include_str!("../lib/patterns.ts"),
    include_str!("../lib/records.ts"),
    include_str!("../lib/regex.ts"),
    include_str!("../lib/string.ts"),
    include_str!("../lib/temporal.ts"),
    include_str!("../lib/together.ts"),
    include_str!("../lib/unknown.ts"),
];
pub(crate) const CHARACTERS: &str = "tsw$Array$from$text";

pub(crate) const PREFIX: &str = "tsw$";
const READER: &str = "$of";
const POWER: &str = "tsw$Math$pow";
pub(crate) const SHOWN: &str = "tsw$console$shown";
const BEFORE: &str = "\n;\n";
const TYPES: [(&str, &[&str]); 5] = [
    (GENERATOR, &[]),
    ("Map", &["tsw$Map$entries"]),
    ("ReadonlyMap", &["tsw$Map"]),
    ("Set", &["tsw$Set$values", CHARACTERS]),
    ("ReadonlySet", &["tsw$Set"]),
];
pub(crate) const DATES: [&str; 6] = [
    "PlainDate",
    "PlainTime",
    "PlainDateTime",
    "Instant",
    "ZonedDateTime",
    "Duration",
];
pub(crate) const ERRORS: [&str; 3] = ["RangeError", "TypeError", "URIError"];
const PROMISE: &str = "tsw$Promise$";
pub(crate) const ALL: &str = "tsw$Promise$all";
const TOGETHER: [&str; 9] = [
    "tsw$asks",
    "tsw$asked",
    "tsw$called",
    "tsw$waits",
    "tsw$again",
    "tsw$ended",
    "tsw$broke",
    "tsw$begunAt",
    "tsw$Promise$_given",
];
pub(crate) const YIELD: &str = "yield";
pub(crate) const GENERATOR: &str = "Generator";
pub(crate) const PLAIN_TEXT: &str = "toJSON";
const RECORD: &str = "tsw$Record";
const RECORDS: [&str; 9] = [
    "tsw$Record$entries",
    "tsw$Keyed$entries",
    "tsw$Partial",
    "tsw$Keyed",
    "tsw$Map",
    "tsw$Map$get",
    "tsw$Map$has",
    "tsw$Map$set",
    "tsw$Map$delete",
];
pub(crate) const LIST_TEXT: &str = "tsw$listText";
pub(crate) const LIST_TOLD: &str = "tsw$listTold";
pub(crate) const LIST_SURE: &str = "tsw$listSure";
const OF_UNKNOWN: [&str; 3] = [LIST_TEXT, LIST_TOLD, LIST_SURE];
pub(crate) const NEW_LIST: [&str; 2] = ["tsw$Array$fill$new", "tsw$Array$fill$count"];
const PATTERN: &str = "tsw$RegExp";
const PARSE: &str = "parseRegExp";
const PARSE_JSON: &str = "parseJson";
const JSON: &str = "JSON";
const READ_JSON: [&str; 4] = ["tsw$parseJson", "tsw$lacking", "tsw$twice", "tsw$unlike"];
const WRITE_JSON: [&str; 2] = ["tsw$JSON$stringify$static", "tsw$indentOf"];
pub(crate) const PARSE_F64: &str = "parseF64";
pub(crate) const READ_F64: &str = "tsw$parseF64";
const PARSE_I64: &str = "parseI64";
pub(crate) const READ_I64: &str = "tsw$parseI64";
pub(crate) const PLAIN: [&str; 6] = [
    "toUtf8",
    "parseUtf8",
    "toBase64",
    "parseBase64",
    "encodeURIComponent",
    "decodeURIComponent",
];
const PARSE_PARTS: [&str; 3] = [PATTERN, "tsw$parseRegExp", "tsw$foundAny"];
const PATTERN_WORDS: [&str; 3] = ["RegExp", "RegExpExecArray", "RegExpMatchArray"];
const BEFORE_PATTERN: [&str; 5] = ["return", "case", "of", "in", "typeof"];
const RECORD_WORDS: [&str; 4] = ["Record", "Partial", "Object", "unknown"];
const STARTS: [&str; 4] = ["function tsw$", "class tsw$", "const tsw$", "type tsw$"];

struct Part {
    text: &'static str,
    uses: Vec<Use>,
    of: Option<usize>,
}

#[derive(Clone, Copy)]
struct Use {
    part: usize,
    named: bool,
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

fn name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$') || !c.is_ascii() && !blank(c)
}

fn words(text: &str) -> impl Iterator<Item = Word<'_>> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let from = rest.find(name_char)?;
        let (gap, word) = rest.split_at(from);
        let end = word.find(|c| !name_char(c)).unwrap_or(word.len());
        let (text, after) = word.split_at(end);
        rest = after;
        let gap = gap.trim_end_matches(blank);
        let member = gap.ends_with('.') && !gap.ends_with("...");
        Some(Word { text, member })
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

pub(crate) const WITHIN: &str = "::";

pub(crate) fn shown(name: &str) -> &str {
    match name.strip_prefix(PREFIX) {
        Some(own) => own.split('$').nth(1).unwrap_or(own),
        None => name.split_once(WITHIN).map_or(name, |(_, own)| own),
    }
}

pub(crate) fn call_name(name: &str) -> String {
    let own = name.strip_prefix(PREFIX).and_then(|n| n.split_once("$_"));
    match own {
        Some((kind, _)) => format!("new {kind}"),
        None => shown(name).to_owned(),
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
            if name.matches('$').count() > 1 && !name.starts_with(PROMISE) {
                out.by_word.entry(shown(name)).or_default().push(i);
            }
        }
        for text in texts {
            let uses = words(text).flat_map(|w| out.named(w)).collect();
            let of = out.type_of(declared(text));
            out.parts.push(Part { text, uses, of });
        }
        for i in 0..out.parts.len() {
            if let Some(of) = out.parts[i].of
                && shown(declared(out.parts[i].text)).starts_with('_')
            {
                out.parts[of].uses.push(whole(i));
            }
        }
        for (name, uses) in TYPES {
            let of = out.by_name[format!("{PREFIX}{name}").as_str()];
            let uses: Vec<Use> = uses.iter().map(|n| whole(out.by_name[n])).collect();
            out.parts[of].uses.extend(uses);
        }
        let regex = out.by_name[PATTERN];
        let uses = [
            whole(out.by_name["tsw$Match"]),
            whole(out.by_name["tsw$Items"]),
        ];
        out.parts[regex].uses.extend(uses);
        let text = whole(out.by_name["tsw$RegExp$toString"]);
        out.parts[regex].uses.push(text);
        for kind in DATES {
            let text = whole(out.by_name[format!("{PREFIX}{kind}${PLAIN_TEXT}").as_str()]);
            let of = out.by_name[format!("{PREFIX}{kind}").as_str()];
            out.parts[of].uses.push(text);
        }
        let record = out.by_name[RECORD];
        let uses: Vec<Use> = RECORDS.iter().map(|n| whole(out.by_name[n])).collect();
        out.parts[record].uses.extend(uses);
        let all = out.by_name[ALL];
        let uses: Vec<Use> = TOGETHER.iter().map(|n| whole(out.by_name[n])).collect();
        out.parts[all].uses.extend(uses);
        out
    }

    fn type_of(&self, name: &str) -> Option<usize> {
        let kind = name.strip_prefix(PREFIX)?.split_once('$')?.0;
        self.by_name
            .get(&name[..PREFIX.len() + kind.len()])
            .copied()
    }

    fn named(&self, w: Word<'_>) -> Vec<Use> {
        if w.text.starts_with(PREFIX) {
            return self
                .by_name
                .get(w.text)
                .map(|i| whole(*i))
                .into_iter()
                .collect();
        }
        if !w.member && matches!(w.text, PARSE_JSON | JSON) {
            let (start, end) = match w.text {
                PARSE_JSON => ("tsw$read", "$readJson"),
                _ => ("tsw$write", "$writeJson"),
            };
            let of_way = |(name, i): (&&'static str, &usize)| {
                (name.starts_with(start) || name.ends_with(end)).then(|| one(*i))
            };
            let first: &[&str] = match w.text {
                PARSE_JSON => &READ_JSON,
                _ => &WRITE_JSON,
            };
            let mut parts: Vec<Use> = self.by_name.iter().filter_map(of_way).collect();
            parts.extend(first.iter().map(|n| whole(self.by_name[n])));
            return parts;
        }
        if !w.member && w.text == PARSE_F64 {
            return vec![whole(self.by_name[READ_F64])];
        }
        if !w.member && w.text == PARSE_I64 {
            return vec![whole(self.by_name[READ_I64])];
        }
        if !w.member && (PLAIN.contains(&w.text) || ERRORS.contains(&w.text)) {
            return vec![whole(self.by_name[format!("{PREFIX}{}", w.text).as_str()])];
        }
        if !w.member && w.text == PARSE {
            return PARSE_PARTS.map(|n| whole(self.by_name[n])).to_vec();
        }
        if !w.member && PATTERN_WORDS.contains(&w.text) {
            return vec![whole(self.by_name[PATTERN])];
        }
        if !w.member && w.text == "Array" {
            return NEW_LIST.map(|n| whole(self.by_name[n])).to_vec();
        }
        if !w.member && w.text == YIELD {
            return vec![whole(self.by_name["tsw$Generator"])];
        }
        if !w.member && RECORD_WORDS.contains(&w.text) {
            return vec![whole(self.by_name[RECORD])];
        }
        if !w.member {
            let known = TYPES.iter().any(|(name, _)| *name == w.text);
            let part = known.then(|| self.by_name[format!("{PREFIX}{}", w.text).as_str()]);
            return part.map(whole).into_iter().collect();
        }
        if DATES.contains(&w.text) {
            return vec![whole(self.by_name[format!("{PREFIX}{}", w.text).as_str()])];
        }
        let parts = self.by_word.get(w.text).into_iter().flatten();
        parts.copied().map(one).collect()
    }

    fn taken_apart(&self, w: Word<'_>) -> impl Iterator<Item = Use> {
        let parts = self.by_word.get(w.text).into_iter().flatten();
        let read = |p: &usize| declared(self.parts[*p].text).ends_with(READER);
        parts.copied().filter(read).map(one)
    }
}

#[cfg(test)]
pub(crate) fn whole_text() -> String {
    FILES.concat()
}

fn has_pattern(src: &str) -> bool {
    let bytes = src.as_bytes();
    src.match_indices('/').any(|(at, _)| {
        let next = bytes.get(at + 1).copied();
        if matches!(next, None | Some(b'/' | b'*' | b'\n')) {
            return false;
        }
        let head = src[..at].trim_end();
        match head.bytes().last() {
            Some(b')' | b']' | b'/' | b'*' | b'"' | b'\'') => false,
            Some(b) if name_byte(b) => {
                let from = head.bytes().rposition(|b| !name_byte(b));
                let word = &head[from.map_or(0, |i| i + 1)..];
                BEFORE_PATTERN.contains(&word)
            }
            _ => true,
        }
    })
}

fn one(part: usize) -> Use {
    Use { part, named: false }
}

fn whole(part: usize) -> Use {
    Use { part, named: true }
}

fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(Library::read)
}

pub(crate) fn waits_for_all(src: &str) -> bool {
    src.split("Promise").skip(1).any(|s| {
        let member = s.trim_start().strip_prefix('.');
        member.is_some_and(|s| s.trim_start().starts_with("all"))
    })
}

pub(crate) fn used_by(src: &str, patterns: bool) -> String {
    let lib = library();
    let mut used = vec![false; lib.parts.len()];
    let mut todo: Vec<Use> = words(src)
        .flat_map(|w| lib.named(w).into_iter().chain(lib.taken_apart(w)))
        .collect();
    if src.contains("**") {
        todo.push(whole(lib.by_name[POWER]));
    }
    if waits_for_all(src) {
        todo.push(whole(lib.by_name[ALL]));
    }
    if src.contains("console") {
        todo.push(whole(lib.by_name[SHOWN]));
    }
    if patterns || has_pattern(src) {
        todo.push(whole(lib.by_name[PATTERN]));
    }
    if src.contains('[') {
        todo.push(whole(lib.by_name[CHARACTERS]));
    }
    if src.contains("unknown") || src.contains("catch") {
        todo.extend(OF_UNKNOWN.map(|n| whole(lib.by_name[n])));
    }
    if src
        .split("string")
        .skip(1)
        .any(|s| s.trim_start().starts_with(']'))
    {
        todo.push(whole(lib.by_name[RECORD]));
    }
    let mut waiting: HashMap<usize, Vec<usize>> = HashMap::new();
    while let Some(Use { part, named }) = todo.pop() {
        if let Some(of) = lib.parts[part].of.filter(|of| !named && !used[*of]) {
            waiting.entry(of).or_default().push(part);
        } else if !std::mem::replace(&mut used[part], true) {
            todo.extend(&lib.parts[part].uses);
            todo.extend(waiting.remove(&part).into_iter().flatten().map(whole));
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
