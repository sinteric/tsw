use std::collections::HashSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::{RegExpFlags, RegExpLiteral};
use oxc_regular_expression::ast::{
    Alternative, BoundaryAssertionKind as Bound, Character, CharacterClass,
    CharacterClassContents as Item, CharacterClassEscapeKind as Escape, CharacterKind, Disjunction,
    LookAroundAssertionKind as Around, Pattern, Quantifier, Term, UnicodePropertyEscape,
};
use oxc_regular_expression::{LiteralParser, Options};
use oxc_span::Span;
use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, HirKind};

use super::set::Set;

const DEEPEST: usize = 100;
const MOST_GROUPS: usize = 2000;
const HALVES: std::ops::RangeInclusive<u32> = 0xd800..=0xdfff;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Assert {
    Start,
    End,
    LineStart,
    LineEnd,
    Word { yes: bool, set: Set },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Repeat {
    pub(super) node: Node,
    pub(super) min: u32,
    pub(super) max: Option<u32>,
    pub(super) greedy: bool,
    pub(super) groups: std::ops::Range<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Look {
    pub(super) node: Node,
    pub(super) ahead: bool,
    pub(super) not: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Node {
    Empty,
    Set(Set),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Repeat(Box<Repeat>),
    Group(u32, Box<Node>),
    Assert(Assert),
    Look(Box<Look>),
    Back(u32),
}

impl Node {
    pub(super) fn sure(&self, groups: u32) -> Vec<bool> {
        let mut found = HashSet::new();
        self.surely(&mut found);
        (1..=groups).map(|g| found.contains(&g)).collect()
    }

    fn surely(&self, found: &mut HashSet<u32>) {
        match self {
            Node::Empty | Node::Set(_) | Node::Assert(_) | Node::Back(_) => {}
            Node::Seq(all) => all.iter().for_each(|n| n.surely(found)),
            Node::Alt(all) => {
                let mut each = all.iter().map(|n| {
                    let mut own = HashSet::new();
                    n.surely(&mut own);
                    own
                });
                let first = each.next().unwrap_or_default();
                found.extend(each.fold(first, |a, b| &a & &b));
            }
            Node::Repeat(r) if r.min > 0 => r.node.surely(found),
            Node::Repeat(_) => {}
            Node::Group(g, n) => {
                found.insert(*g);
                n.surely(found);
            }
            Node::Look(l) if !l.not => l.node.surely(found),
            Node::Look(_) => {}
        }
    }
}

pub(crate) struct Refusal {
    pub(crate) span: Span,
    pub(crate) rule: &'static str,
    pub(crate) msg: String,
    pub(crate) fix: Option<(Span, String)>,
}

type Read<T> = Result<T, Box<Refusal>>;

fn refuse<T>(span: Span, rule: &'static str, msg: impl Into<String>) -> Read<T> {
    Err(Box::new(Refusal {
        span,
        rule,
        msg: msg.into(),
        fix: None,
    }))
}

fn left_out<T>(span: Span, msg: impl Into<String>) -> Read<T> {
    refuse(span, "regex-left-out", msg)
}

pub(super) struct Tree {
    pub(super) node: Node,
    pub(super) names: Vec<Option<String>>,
}

pub(super) fn read(lit: &RegExpLiteral<'_>) -> Read<Tree> {
    let flags = lit.regex.flags;
    let text = lit.regex.pattern.text.as_str();
    let from = lit.span.start + 1;
    let end = Span::empty(lit.span.end);
    check_flags(flags, lit.span)?;
    check_groups(text, from)?;
    if !flags.contains(RegExpFlags::U)
        && let Some((at, part)) = needs_u(text)
    {
        return Err(Box::new(Refusal {
            span: Span::sized(from + at, part.len() as u32),
            rule: "regex-needs-u",
            msg: format!(
                "`{part}` means a character only with the `u` flag, and is plain letters without it: add `u` after the pattern"
            ),
            fix: Some((end, "u".to_owned())),
        }));
    }
    let letters = flags.to_string();
    let allocator = Allocator::default();
    let options = Options {
        pattern_span_offset: from,
        flags_span_offset: from + text.len() as u32 + 1,
    };
    let parser = LiteralParser::new(&allocator, text, Some(&letters), options);
    let pattern = match parser.parse() {
        Ok(p) => p,
        Err(e) => {
            let label = e.labels.iter().next();
            let span = label.map_or(lit.span, |l| Span::sized(l.offset(), l.len()));
            return Err(Box::new(unreadable(&e.message, span, text, from)));
        }
    };
    let mut reader = Reader {
        text,
        from,
        flags,
        names: vec![],
        starts: vec![],
        open: vec![],
    };
    reader.pattern(&pattern)
}

fn check_flags(flags: RegExpFlags, span: Span) -> Read<()> {
    if flags.contains(RegExpFlags::Y) && !flags.contains(RegExpFlags::G) {
        return Err(Box::new(Refusal {
            span,
            rule: "regex-needs-g",
            msg: "`y` goes together with `g`, `/.../gy`, for `text.matchAll(pattern)`, where each match starts at the end of the one before it: a pattern remembers no place by itself, so to look only at the start of a text, begin the pattern with `^`".to_owned(),
            fix: Some((Span::empty(span.end), "g".to_owned())),
        }));
    }
    for (flag, why) in [
        (
            RegExpFlags::D,
            "`d` is not in the language: `index` says where the match starts",
        ),
        (
            RegExpFlags::V,
            "`v` is not in the language: write the flag `u`, and a class without `--` and `&&`",
        ),
    ] {
        if flags.contains(flag) {
            return left_out(span, why);
        }
    }
    Ok(())
}

fn check_groups(text: &str, from: u32) -> Read<()> {
    let (mut open, mut count, mut in_class) = (0_usize, 0, false);
    let mut bytes = text.bytes().enumerate();
    while let Some((at, b)) = bytes.next() {
        match b {
            b'\\' => {
                bytes.next();
            }
            b'[' => in_class = true,
            b']' => in_class = false,
            b'(' if !in_class => {
                open += 1;
                count += 1;
                let why = if open > DEEPEST {
                    format!("a pattern nests at most {DEEPEST} groups")
                } else if count > MOST_GROUPS {
                    format!("a pattern has at most {MOST_GROUPS} groups")
                } else {
                    continue;
                };
                let more = "take it apart into several patterns";
                let span = Span::sized(from + at as u32, 1);
                return refuse(span, "regex-size", format!("{why}: {more}"));
            }
            b')' if !in_class => open = open.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

fn needs_u(text: &str) -> Option<(u32, &str)> {
    let mut at = 0;
    while let Some(found) = text[at..].find('\\') {
        let from = at + found;
        let rest = &text[from..];
        if [r"\p{", r"\P{", r"\u{"].iter().any(|s| rest.starts_with(s)) {
            let len = rest.find('}').map_or(rest.len(), |n| n + 1);
            return Some((from as u32, &rest[..len]));
        }
        let next = rest[1..].chars().next().map_or(0, char::len_utf8);
        at = from + 1 + next;
    }
    None
}

struct Reader<'t> {
    text: &'t str,
    from: u32,
    flags: RegExpFlags,
    names: Vec<Option<String>>,
    starts: Vec<u32>,
    open: Vec<u32>,
}

impl Reader<'_> {
    fn unicode(&self) -> bool {
        self.flags.contains(RegExpFlags::U)
    }

    fn any_case(&self) -> bool {
        self.flags.contains(RegExpFlags::I)
    }

    fn pattern(&mut self, p: &Pattern<'_>) -> Read<Tree> {
        self.count(&p.body)?;
        let names = self.names.clone();
        let node = self.either(&p.body)?;
        Ok(Tree { node, names })
    }

    fn count(&mut self, d: &Disjunction<'_>) -> Read<()> {
        for term in d.body.iter().flat_map(|a| a.body.iter()) {
            self.count_term(term)?;
        }
        Ok(())
    }

    fn count_term(&mut self, term: &Term<'_>) -> Read<()> {
        match term {
            Term::CapturingGroup(g) => {
                let name = g.name.map(|n| n.to_string());
                if name.is_some() && self.names.contains(&name) {
                    return left_out(g.span, "two groups have this name: give each group its own");
                }
                self.names.push(name);
                self.starts.push(g.span.start);
                self.count(&g.body)
            }
            Term::IgnoreGroup(g) => {
                if let Some(m) = &g.modifiers {
                    return left_out(
                        m.span,
                        "flags for a part of the pattern are not in the language: write the flag after the pattern, or both letters, as in `[aA]`",
                    );
                }
                self.count(&g.body)
            }
            Term::LookAroundAssertion(l) => self.count(&l.body),
            Term::Quantifier(q) => self.count_term(&q.body),
            _ => Ok(()),
        }
    }

    fn either(&mut self, d: &Disjunction<'_>) -> Read<Node> {
        let mut all = vec![];
        for a in &d.body {
            all.push(self.alternative(a)?);
        }
        if all.iter().all(|n| matches!(n, Node::Set(_))) && all.len() > 1 {
            let sets = all.iter().map(|n| match n {
                Node::Set(s) => s,
                _ => unreachable!("every part is a set"),
            });
            return Ok(Node::Set(sets.fold(Set::default(), |a, b| a.or(b))));
        }
        Ok(match all.len() {
            1 => all.remove(0),
            _ => Node::Alt(all),
        })
    }

    fn alternative(&mut self, a: &Alternative<'_>) -> Read<Node> {
        let mut all = vec![];
        let mut terms = a.body.iter().peekable();
        while let Some(term) = terms.next() {
            let node = match (term, terms.peek()) {
                (Term::Character(a), Some(Term::Character(b)))
                    if (0xd800..0xdc00).contains(&a.value)
                        && (0xdc00..0xe000).contains(&b.value) =>
                {
                    terms.next();
                    self.set(&Set::one(
                        0x1_0000 + ((a.value - 0xd800) << 10) + (b.value - 0xdc00),
                    ))
                }
                _ => self.term(term)?,
            };
            match node {
                Node::Empty => {}
                Node::Seq(parts) => all.extend(parts),
                node => all.push(node),
            }
        }
        Ok(match all.len() {
            0 => Node::Empty,
            1 => all.remove(0),
            _ => Node::Seq(all),
        })
    }

    fn term(&mut self, term: &Term<'_>) -> Read<Node> {
        Ok(match term {
            Term::BoundaryAssertion(b) => Node::Assert(self.bound(b.kind, b.span)?),
            Term::LookAroundAssertion(l) => Node::Look(Box::new(Look {
                node: self.either(&l.body)?,
                ahead: matches!(l.kind, Around::Lookahead | Around::NegativeLookahead),
                not: matches!(
                    l.kind,
                    Around::NegativeLookahead | Around::NegativeLookbehind
                ),
            })),
            Term::Quantifier(q) => self.repeat(q)?,
            Term::Character(c) => self.set(&Set::one(self.character(c, false)?)),
            Term::Dot(_) if self.flags.contains(RegExpFlags::S) => Node::Set(Set::all()),
            Term::Dot(_) => Node::Set(Set::line_ends().not()),
            Term::CharacterClassEscape(e) => self.set(&self.escape(e.kind)),
            Term::UnicodePropertyEscape(p) => self.set(&property(p)?),
            Term::CharacterClass(c) => self.class(c)?,
            Term::CapturingGroup(g) => {
                let at = self.starts.iter().position(|s| *s == g.span.start);
                let index = at.expect("every group was counted") as u32 + 1;
                self.open.push(index);
                let node = self.either(&g.body)?;
                self.open.pop();
                Node::Group(index, Box::new(node))
            }
            Term::IgnoreGroup(g) => self.either(&g.body)?,
            Term::IndexedReference(r) => self.back(r.index, r.span)?,
            Term::NamedReference(r) => {
                let name = Some(r.name.to_string());
                let at = self.names.iter().position(|n| *n == name);
                self.back(at.map_or(0, |i| i as u32 + 1), r.span)?
            }
        })
    }

    fn back(&self, index: u32, span: Span) -> Read<Node> {
        if self.any_case() {
            return left_out(
                span,
                "a back-reference is not matched without regard to case: drop the `i` flag and write both letters where the case may differ, as in `[aA]`",
            );
        }
        if index == 0 || index as usize > self.names.len() {
            return refuse(
                span,
                "regex-well-formed",
                "the pattern has no group for this back-reference",
            );
        }
        if self.open.contains(&index) {
            return Ok(Node::Empty);
        }
        Ok(Node::Back(index))
    }

    fn bound(&self, kind: Bound, span: Span) -> Read<Assert> {
        let lines = self.flags.contains(RegExpFlags::M);
        let word = |yes| Assert::Word {
            yes,
            set: self.words(),
        };
        Ok(match kind {
            Bound::Start if lines => Assert::LineStart,
            Bound::Start => Assert::Start,
            Bound::End if lines => Assert::LineEnd,
            Bound::End => Assert::End,
            Bound::Boundary => word(true),
            Bound::NegativeBoundary => word(false),
            _ => {
                let written = if self.text[(span.start - self.from) as usize..].starts_with("\\A") {
                    "\\A"
                } else {
                    "\\Z"
                };
                return Err(Box::new(no_escape(written, span, false)));
            }
        })
    }

    fn words(&self) -> Set {
        if self.unicode() && self.any_case() {
            Set::folded_words()
        } else {
            Set::words()
        }
    }

    fn escape(&self, kind: Escape) -> Set {
        match kind {
            Escape::D => Set::digits(),
            Escape::NegativeD => Set::digits().not(),
            Escape::S => Set::spaces(),
            Escape::NegativeS => Set::spaces().not(),
            Escape::W => self.words(),
            Escape::NegativeW => self.words().not(),
        }
    }

    fn cased(&self, set: &Set) -> Set {
        if !self.any_case() {
            return set.clone();
        }
        if self.unicode() {
            folded(set)
        } else {
            set.any_case()
        }
    }

    fn character(&self, c: &Character, in_class: bool) -> Read<u32> {
        let at = (c.span.start - self.from) as usize;
        let rest = &self.text[at..];
        let written = &rest[..(c.span.end - c.span.start) as usize];
        match c.kind {
            CharacterKind::Octal1 | CharacterKind::Octal2 | CharacterKind::Octal3 => {
                return no_group(written, c);
            }
            CharacterKind::Identifier if written.ends_with(|c: char| c.is_ascii_digit()) => {
                return no_group(written, c);
            }
            CharacterKind::Identifier if written.ends_with(|c: char| c.is_ascii_alphabetic()) => {
                return Err(Box::new(no_escape(written, c.span, in_class)));
            }
            CharacterKind::Symbol if written == "\\" => {
                return Err(Box::new(no_escape("\\c", c.span, in_class)));
            }
            CharacterKind::Symbol if written == "{" && !in_class => up_to(rest, c.span)?,
            _ => {}
        }
        if HALVES.contains(&c.value) {
            return no_half(c.value, c.span);
        }
        Ok(c.value)
    }

    fn set(&self, set: &Set) -> Node {
        Node::Set(self.cased(set))
    }

    fn class(&self, c: &CharacterClass<'_>) -> Read<Node> {
        let mut set = Set::default();
        let mut half = None;
        for item in &c.body {
            let part = match item {
                Item::CharacterClassRange(r) => Set::of(vec![(
                    self.character(&r.min, true)?,
                    self.character(&r.max, true)?,
                )]),
                Item::CharacterClassEscape(e) => self.escape(e.kind),
                Item::UnicodePropertyEscape(p) => property(p)?,
                Item::Character(ch) => match (half.take(), ch.value) {
                    (None, v @ 0xd800..=0xdbff) => {
                        half = Some((v, ch.span));
                        continue;
                    }
                    (Some((high, _)), low @ 0xdc00..=0xdfff) => {
                        Set::one(0x1_0000 + ((high - 0xd800) << 10) + (low - 0xdc00))
                    }
                    (Some((v, span)), _) => return no_half(v, span),
                    (None, _) => Set::one(self.character(ch, true)?),
                },
                Item::NestedCharacterClass(_) | Item::ClassStringDisjunction(_) => {
                    return left_out(c.span, "a class inside a class is not in the language");
                }
            };
            set = set.or(&part);
        }
        if let Some((v, span)) = half {
            return no_half(v, span);
        }
        let set = self.cased(&set);
        Ok(Node::Set(if c.negative { set.not() } else { set }))
    }

    fn repeat(&mut self, q: &Quantifier<'_>) -> Read<Node> {
        let groups = |s: &Self| {
            let within = |at: &&u32| (q.span.start..q.span.end).contains(*at);
            let from = s.starts.iter().take_while(|at| **at < q.span.start).count();
            let count = s.starts.iter().filter(within).count();
            from as u32 + 1..(from + count) as u32 + 1
        };
        let groups = groups(self);
        let node = self.term(&q.body)?;
        let count = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        if q.max == Some(0) {
            return Ok(Node::Empty);
        }
        Ok(Node::Repeat(Box::new(Repeat {
            node,
            min: count(q.min),
            max: q.max.map(count),
            greedy: q.greedy,
            groups,
        })))
    }
}

fn no_half<T>(v: u32, span: Span) -> Read<T> {
    left_out(
        span,
        format!(
            "`\\u{v:X}` is half of a character, and a string here never holds a half: write the character itself, or a class of them such as `\\p{{Emoji}}`, with the `u` flag"
        ),
    )
}

fn no_group<T>(written: &str, c: &Character) -> Read<T> {
    refuse(
        c.span,
        "regex-well-formed",
        format!(
            "`{written}` names no group of the pattern: write `\\x{:02x}` for the character with that number",
            c.value
        ),
    )
}

fn unreadable(why: &str, span: Span, text: &str, from: u32) -> Refusal {
    let why = why
        .strip_prefix("Invalid regular expression: ")
        .unwrap_or(why);
    let rest = span
        .start
        .checked_sub(from)
        .and_then(|at| text.get(at as usize..));
    let mut written = rest.unwrap_or_default().chars();
    let first = written.next().unwrap_or_default();
    let second = written.next().unwrap_or_default();
    let here = Span::empty(span.start);
    let (msg, fix) = match why {
        "Invalid escape sequence" | "Invalid class atom" if first == '\\' => {
            if second.is_ascii_alphabetic() {
                return no_escape(&format!("\\{second}"), span, why == "Invalid class atom");
            }
            if second.is_ascii_digit() {
                (
                    "a number after `\\` names a group, and this one names none: write a character by its number with two digits, as in `\\x09`".to_owned(),
                    None,
                )
            } else {
                (
                    format!("`{second}` takes no backslash in a pattern with the `u` flag"),
                    Some((Span::sized(span.start, 1), String::new())),
                )
            }
        }
        "Invalid indexed reference" => (
            "the pattern has no group for this back-reference".to_owned(),
            None,
        ),
        "Could not parse the entire pattern" if first == ')' => {
            ("no `(` opens this `)`: write `\\)` for the character".to_owned(), Some((here, "\\".to_owned())))
        }
        "Could not parse the entire pattern" if "{}]".contains(first) => (
            format!("`{first}` stands alone here: write `\\{first}` for the character"),
            Some((here, "\\".to_owned())),
        ),
        "Invalid braced quantifier" | "Lone quantifier found, expected with `Atom`" => {
            ("there is nothing before this that can repeat".to_owned(), None)
        }
        "Invalid unicode property name and/or value" => (
            "there is no such property of characters: `\\p{L}` is a letter, `\\p{N}` a number and `\\p{Script=Hangul}` a letter of one script".to_owned(),
            None,
        ),
        "Character class range with invalid atom" => (
            "a range goes from one character to another: put the `-` last in the class when it is the character that is meant".to_owned(),
            None,
        ),
        _ => (format!("this is not a regular expression: {why}"), None),
    };
    Refusal {
        span,
        rule: "regex-well-formed",
        msg,
        fix,
    }
}

fn no_escape(written: &str, span: Span, in_class: bool) -> Refusal {
    let (meant, instead) = match written {
        "\\A" => ("; the start of the text is `^`", Some("^")),
        "\\Z" | "\\z" => ("; the end of the text is `$`", Some("$")),
        "\\h" => ("; a space or a tab is `[ \\t]`", Some("[ \\t]")),
        "\\x" => (
            ": a character by its number has two digits, as in `\\x09`",
            None,
        ),
        "\\u" => (
            ": a character by its number has four digits, as in `\\u00e9`",
            None,
        ),
        "\\c" => (": a letter from `A` to `Z` comes after it", None),
        "\\k" => (": a group's name in `<` and `>` comes after it", None),
        _ => (
            ": write the letter alone when it is the letter that is meant",
            None,
        ),
    };
    Refusal {
        span,
        rule: "regex-well-formed",
        msg: format!("`{written}` means nothing in a regular expression{meant}"),
        fix: instead
            .filter(|_| !in_class)
            .map(|t| (Span::sized(span.start, 2), t.to_owned())),
    }
}

fn up_to(rest: &str, span: Span) -> Read<()> {
    let count = rest.strip_prefix("{,").and_then(|r| r.split_once('}'));
    let Some((most, _)) = count else {
        return Ok(());
    };
    if most.is_empty() || !most.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(Box::new(Refusal {
        span: Span::sized(span.start, most.len() as u32 + 3),
        rule: "regex-well-formed",
        msg: format!(
            "`{{,{most}}}` is no repeat, and stands for those letters: write `{{0,{most}}}`"
        ),
        fix: Some((Span::empty(span.start + 1), "0".to_owned())),
    }))
}

fn chars(set: &Set) -> ClassUnicode {
    let whole = |c: u32, up: bool| match char::from_u32(c) {
        Some(c) => c,
        None if up => '\u{e000}',
        None => '\u{d7ff}',
    };
    let ranges = set.ranges().iter();
    ClassUnicode::new(
        ranges.map(|(lo, hi)| ClassUnicodeRange::new(whole(*lo, true), whole(*hi, false))),
    )
}

pub(super) fn of_chars(class: &ClassUnicode) -> Set {
    let ranges = class.ranges().iter();
    Set::of(
        ranges
            .map(|r| (u32::from(r.start()), u32::from(r.end())))
            .collect(),
    )
}

fn folded(set: &Set) -> Set {
    let mut class = chars(set);
    class.case_fold_simple();
    of_chars(&class)
}

pub(super) fn property_set(name: &str) -> Option<Set> {
    let read = regex_syntax::parse(&format!(r"\p{{{name}}}")).ok()?;
    match read.kind() {
        HirKind::Class(Class::Unicode(c)) => Some(of_chars(c)),
        HirKind::Literal(one) => {
            let text = std::str::from_utf8(&one.0).ok()?;
            let codes = text.chars().map(|c| (u32::from(c), u32::from(c)));
            Some(Set::of(codes.collect()))
        }
        _ => None,
    }
}

fn property(p: &UnicodePropertyEscape<'_>) -> Read<Set> {
    let name = match &p.value {
        Some(v) => format!("{}={v}", p.name),
        None => p.name.to_string(),
    };
    let Some(set) = property_set(&name) else {
        return left_out(
            p.span,
            format!("`{name}` is not one of the character properties the language knows"),
        );
    };
    Ok(if p.negative { set.not() } else { set })
}
