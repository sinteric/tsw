use oxc_span::Span;

use crate::{R, err_rule};

pub(crate) const MAX_OPEN: u32 = 10_000;

pub(crate) const STACK_BYTES: [usize; 2] = [256 << 20, 64 << 20];

pub(crate) const INLINE_OPEN: u32 = 64;

pub(crate) const MAX_ANGLE_OPEN: u32 = 16;

pub(crate) const INLINE_BYTES: usize = 16 << 10;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Paren,
    Bracket,
    Brace,
    Subst,
    Text,
}

struct Frame {
    kind: Kind,
    run: u32,
    elses: u32,
    header: bool,
    angle: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Prev {
    Op,
    Word,
    End,
}

const COUNTED: &[&str] = &[
    "if", "while", "for", "with", "do", "typeof", "void", "delete", "await", "new", "yield",
    "keyof", "infer", "readonly", "unique",
];

const KEEP_RUN: &[&str] = &[
    "else",
    "while",
    "catch",
    "finally",
    "as",
    "satisfies",
    "in",
    "of",
    "instanceof",
    "extends",
    "implements",
    "is",
];

const HEADS: &[&str] = &["if", "while", "for", "with", "catch", "switch"];

const ENDS: &[&str] = &["this", "super", "null", "true", "false"];

const KEYWORDS: &[&str] = &[
    "abstract",
    "accessor",
    "as",
    "asserts",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "finally",
    "for",
    "function",
    "get",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "is",
    "keyof",
    "let",
    "module",
    "namespace",
    "new",
    "of",
    "out",
    "override",
    "package",
    "private",
    "protected",
    "public",
    "readonly",
    "return",
    "satisfies",
    "set",
    "static",
    "switch",
    "throw",
    "try",
    "type",
    "typeof",
    "unique",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

const PUNCT: &[&str] = &[
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "**", "<<", ">>",
];

pub(crate) fn blank(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

struct Scan<'a> {
    whole: &'a str,
    src: &'a [u8],
    at: usize,
    frames: Vec<Frame>,
    total: u32,
    peak: u32,
    prev: Prev,
    after_stmt: bool,
    last_word_heads: bool,
    angle_next: bool,
    angles: u32,
    comments: Vec<(usize, usize)>,
    patterns: bool,
}

pub(crate) struct Scanned {
    pub(crate) peak: u32,
    pub(crate) patterns: bool,
    comments: Vec<(usize, usize)>,
}

impl Scanned {
    pub(crate) fn without_comments(&self, src: &str) -> String {
        let mut out = String::with_capacity(src.len());
        let mut from = 0;
        for (start, end) in &self.comments {
            out.push_str(&src[from..*start]);
            out.push(' ');
            from = *end;
        }
        out.push_str(&src[from..]);
        out
    }
}

pub(crate) fn check(src: &str) -> R<Scanned> {
    let mut s = Scan {
        whole: src,
        src: src.as_bytes(),
        at: 0,
        frames: vec![Frame {
            kind: Kind::Brace,
            run: 0,
            elses: 0,
            header: false,
            angle: false,
        }],
        total: 0,
        peak: 0,
        prev: Prev::Op,
        after_stmt: true,
        last_word_heads: false,
        angle_next: false,
        angles: 0,
        comments: vec![],
        patterns: false,
    };
    while s.at < s.src.len() {
        if s.top().kind == Kind::Text {
            s.text()?;
        } else {
            s.code()?;
        }
    }
    Ok(Scanned {
        peak: s.peak,
        patterns: s.patterns,
        comments: s.comments,
    })
}

impl Scan<'_> {
    fn top(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap()
    }

    fn byte(&self, k: usize) -> u8 {
        self.src.get(self.at + k).copied().unwrap_or(0)
    }

    fn blank(&self) -> Option<usize> {
        let c = self.whole.get(self.at..)?.chars().next()?;
        blank(c).then(|| c.len_utf8())
    }

    fn count(&mut self, start: usize) -> R<()> {
        self.top().run += 1;
        self.bump(start)
    }

    fn count_else(&mut self, start: usize) -> R<()> {
        self.top().elses += 1;
        self.bump(start)
    }

    fn bump(&mut self, start: usize) -> R<()> {
        self.total += 1;
        self.peak = self.peak.max(self.total);
        if self.total > MAX_OPEN {
            return err_rule(
                Span::new(start as u32, start as u32 + 1),
                "program-size",
                format!(
                    "this code nests too deeply or runs too long to compile: more than {MAX_OPEN} operators, brackets and nested statements are open at once here; split it into smaller parts with `const` or a function"
                ),
            );
        }
        Ok(())
    }

    fn reset_run(&mut self) {
        let f = self.frames.last_mut().unwrap();
        self.total -= f.run;
        f.run = 0;
    }

    fn reset_elses(&mut self) {
        let f = self.frames.last_mut().unwrap();
        self.total -= f.elses;
        f.elses = 0;
    }

    fn open(&mut self, kind: Kind, start: usize) -> R<()> {
        let header = kind == Kind::Paren && self.last_word_heads;
        self.count(start)?;
        self.frames.push(Frame {
            kind,
            run: 0,
            elses: 0,
            header,
            angle: false,
        });
        self.prev = Prev::Op;
        self.after_stmt = kind != Kind::Text;
        Ok(())
    }

    fn close(&mut self, kinds: &[Kind]) {
        self.prev = Prev::End;
        if self.frames.len() > 1 && kinds.contains(&self.top().kind) {
            let f = self.frames.pop().unwrap();
            self.total -= f.run + f.elses;
            if f.angle {
                self.angles -= 1;
            }
            if f.header {
                self.prev = Prev::Op;
            }
        }
        self.after_stmt = false;
    }

    fn text(&mut self) -> R<()> {
        while self.at < self.src.len() {
            match self.byte(0) {
                b'\\' => self.at += 2,
                b'`' => {
                    self.at += 1;
                    self.close(&[Kind::Text]);
                    return Ok(());
                }
                b'$' if self.byte(1) == b'{' => {
                    let start = self.at;
                    self.at += 2;
                    return self.open(Kind::Subst, start);
                }
                _ => self.at += 1,
            }
        }
        Ok(())
    }

    fn token_start(&mut self, value: Option<&str>) {
        let resets = self.prev == Prev::End && value.is_some_and(|w| !KEEP_RUN.contains(&w));
        if resets {
            self.reset_run();
        }
        if (resets || self.after_stmt) && value != Some("else") {
            self.reset_elses();
        }
        self.after_stmt = false;
        self.last_word_heads = false;
        self.angle_next = false;
    }

    fn open_after_angle(&mut self, start: usize) -> R<()> {
        self.top().angle = true;
        self.angles += 1;
        if self.angles > MAX_ANGLE_OPEN {
            return err_rule(
                Span::new(start as u32, start as u32 + 1),
                "program-size",
                format!(
                    "this code opens more than {MAX_ANGLE_OPEN} `<(` at once, which tsw cannot parse in reasonable time; take the nested parts apart with `const`"
                ),
            );
        }
        Ok(())
    }

    fn code(&mut self) -> R<()> {
        let c = self.byte(0);
        let start = self.at;
        if let Some(space) = self.blank() {
            self.at += space;
            return Ok(());
        }
        match c {
            b'/' if self.byte(1) == b'/' => {
                let ends =
                    |r: &[u8]| matches!(r, [b'\n' | b'\r', ..] | [0xe2, 0x80, 0xa8 | 0xa9, ..]);
                while self.at < self.src.len() && !ends(&self.src[self.at..]) {
                    self.at += 1;
                }
                self.comments.push((start, self.at));
            }
            b'/' if self.byte(1) == b'*' => {
                self.at += 2;
                while self.at < self.src.len() && !(self.byte(0) == b'*' && self.byte(1) == b'/') {
                    self.at += 1;
                }
                self.at += 2;
                self.comments.push((start, self.at.min(self.src.len())));
            }
            b'\'' | b'"' => self.quoted(c),
            b'`' => {
                self.token_start(None);
                self.at += 1;
                self.open(Kind::Text, start)?;
            }
            b'0'..=b'9' => {
                self.token_start(Some(""));
                while self.byte(0).is_ascii_alphanumeric() || matches!(self.byte(0), b'_' | b'.') {
                    self.at += 1;
                }
                self.prev = Prev::End;
            }
            b'.' if self.byte(1).is_ascii_digit() => {
                self.token_start(Some(""));
                self.at += 1;
                while self.byte(0).is_ascii_alphanumeric() || self.byte(0) == b'_' {
                    self.at += 1;
                }
                self.prev = Prev::End;
            }
            b'(' | b'[' | b'{' => {
                let heads = self.last_word_heads;
                let angle = c == b'(' && self.angle_next;
                self.token_start(None);
                self.last_word_heads = heads;
                self.at += 1;
                let kind = match c {
                    b'(' => Kind::Paren,
                    b'[' => Kind::Bracket,
                    _ => Kind::Brace,
                };
                self.open(kind, start)?;
                if angle {
                    self.open_after_angle(start)?;
                }
            }
            b')' => {
                self.at += 1;
                self.close(&[Kind::Paren]);
            }
            b']' => {
                self.at += 1;
                self.close(&[Kind::Bracket]);
            }
            b'}' => {
                self.at += 1;
                self.close(&[Kind::Brace, Kind::Subst]);
            }
            b';' | b',' => {
                self.at += 1;
                self.reset_run();
                self.prev = Prev::Op;
                self.after_stmt = c == b';';
            }
            b'/' if self.prev != Prev::End => self.regex(),
            c if c.is_ascii_alphabetic()
                || matches!(c, b'_' | b'$' | b'#' | b'\\')
                || c >= 0x80 =>
            {
                self.word(start)?;
            }
            b'.' => {
                self.at += if self.byte(1) == b'.' && self.byte(2) == b'.' {
                    3
                } else {
                    1
                };
                if self.at - start == 3 {
                    self.token_start(None);
                    self.count(start)?;
                }
                self.prev = Prev::Op;
            }
            _ => self.punct(start)?,
        }
        Ok(())
    }

    fn quoted(&mut self, quote: u8) {
        self.token_start(Some(""));
        self.at += 1;
        while self.at < self.src.len() && self.byte(0) != quote && self.byte(0) != b'\n' {
            self.at += if self.byte(0) == b'\\' { 2 } else { 1 };
        }
        self.at += 1;
        self.prev = Prev::End;
    }

    fn regex(&mut self) {
        self.patterns = true;
        self.token_start(Some(""));
        self.at += 1;
        let mut class = false;
        while self.at < self.src.len() && self.byte(0) != b'\n' {
            match self.byte(0) {
                b'\\' => self.at += 1,
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => break,
                _ => {}
            }
            self.at += 1;
        }
        self.at += 1;
        while self.byte(0).is_ascii_alphanumeric() {
            self.at += 1;
        }
        self.prev = Prev::End;
    }

    fn word(&mut self, start: usize) -> R<()> {
        while self.at < self.src.len() {
            let b = self.byte(0);
            let named = b.is_ascii_alphanumeric()
                || matches!(b, b'_' | b'$' | b'#' | b'\\')
                || b >= 0x80 && self.blank().is_none();
            if named {
                self.at += 1;
            } else {
                break;
            }
        }
        let word = std::str::from_utf8(&self.src[start..self.at]).unwrap_or("");
        let heads = self.last_word_heads;
        self.token_start(Some(word));
        if word == "else" {
            self.count_else(start)?;
        } else if COUNTED.contains(&word) {
            self.count(start)?;
        }
        self.last_word_heads = HEADS.contains(&word) || (heads && word == "await");
        self.prev = if ENDS.contains(&word) || !KEYWORDS.contains(&word) {
            Prev::End
        } else {
            Prev::Word
        };
        Ok(())
    }

    fn punct(&mut self, start: usize) -> R<()> {
        let rest = &self.src[self.at..];
        let len = PUNCT
            .iter()
            .find(|p| rest.starts_with(p.as_bytes()))
            .map_or(1, |p| p.len());
        let dot =
            len == 2 && rest.starts_with(b"?.") && rest.get(2).is_some_and(u8::is_ascii_digit);
        let len = if dot { 1 } else { len };
        self.at += len;
        if &rest[..len] == b"?." {
            self.angle_next = false;
            self.prev = Prev::Op;
            return Ok(());
        }
        let prefix_angle = &rest[..len] == b"<" && self.prev != Prev::End;
        self.token_start(None);
        self.count(start)?;
        self.angle_next = prefix_angle;
        self.prev = Prev::Op;
        Ok(())
    }
}
