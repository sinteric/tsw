use crate::wit::{Choices, DateKind, Field, FuncType, MapKind, Tag, WIT_DEPTH, Wit};
use crate::world::{OPEN_EXPORTS, Way, World, WorldFunc, WorldResource, WorldType};

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Text(String),
    Num(String),
    Punct(char),
    Arrow,
}

type Case = (String, Vec<Field>);

enum Arm {
    Case(Tag, Case),
    Ty(Wit),
}

impl Arm {
    fn alone(self) -> Wit {
        match self {
            Arm::Case(tag, (kind, fields)) => {
                let kind = Field::new(tag.field, Wit::Enum(None, vec![kind]));
                Wit::Record([kind].into_iter().chain(fields).collect())
            }
            Arm::Ty(w) => w,
        }
    }
}

fn literals(arms: &[Arm]) -> Option<Vec<String>> {
    let members = arms.iter().map(|a| match a {
        Arm::Ty(Wit::Enum(None, ms)) => Some(ms.as_slice()),
        _ => None,
    });
    Some(members.collect::<Option<Vec<_>>>()?.concat())
}

fn numbers(arms: &[Arm]) -> Option<Choices> {
    let mut all = arms.iter().map(|a| match a {
        Arm::Ty(Wit::Choice(c)) => Some(c),
        _ => None,
    });
    let first = all.next()??.clone();
    all.try_fold(first, |c, next| c.either(next?))
}

fn one_number(text: &str) -> Option<Choices> {
    let base = if text.contains(['.', 'e', 'E']) {
        Wit::F64
    } else {
        Wit::S64
    };
    Choices::new(&base, [text.replace('_', "").parse().ok()?])
}

fn cases(arms: Vec<Arm>, shown: &str, line: usize) -> Result<(Tag, Vec<Case>), String> {
    let mut tag = None;
    let mut cases: Vec<Case> = vec![];
    for arm in arms {
        let Arm::Case(own, (k, fs)) = arm else {
            continue;
        };
        let tag = tag.get_or_insert_with(|| own.clone());
        if own != *tag {
            return Err(format!(
                "line {line}: the cases of {shown} start with one field that tells them apart, `{}`",
                tag.field
            ));
        }
        if cases.iter().any(|(c, _)| *c == k) {
            return Err(format!(
                "line {line}: {shown} has two cases with the kind \"{k}\""
            ));
        }
        cases.push((k, fs));
    }
    Ok((tag.unwrap_or_default(), cases))
}

struct Lexed {
    toks: Vec<(Tok, usize, usize)>,
}

fn lex(text: &str) -> Result<Lexed, String> {
    let mut toks = vec![];
    let mut line = 1;
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c == '\n' {
            line += 1;
            continue;
        }
        if c.is_whitespace() {
            continue;
        }
        let signed = c == '-' && it.peek().is_some_and(|&(_, d)| d.is_ascii_digit());
        if signed || c.is_ascii_digit() {
            let mut end = i + 1;
            let mut last = c;
            while let Some(&(j, d)) = it.peek() {
                let sign = matches!(d, '+' | '-') && matches!(last, 'e' | 'E');
                if !(d.is_ascii_alphanumeric() || matches!(d, '.' | '_') || sign) {
                    break;
                }
                end = j + 1;
                last = d;
                it.next();
            }
            toks.push((Tok::Num(text[i..end].to_owned()), line, i));
            continue;
        }
        if c.is_alphanumeric() || c == '_' || c == '$' {
            let mut end = i + c.len_utf8();
            while let Some(&(j, d)) = it.peek() {
                if !(d.is_alphanumeric() || d == '_' || d == '$') {
                    break;
                }
                end = j + d.len_utf8();
                it.next();
            }
            toks.push((Tok::Word(text[i..end].to_owned()), line, i));
            continue;
        }
        if c == '"' {
            let mut s = String::new();
            loop {
                match it.next() {
                    Some((_, '"')) => break,
                    Some((_, '\\')) => match it.next() {
                        Some((_, 'n')) => s.push('\n'),
                        Some((_, 'r')) => s.push('\r'),
                        Some((_, d)) => s.push(d),
                        None => return Err(format!("line {line}: a string is not closed")),
                    },
                    Some((_, '\n')) | None => {
                        return Err(format!("line {line}: a string is not closed"));
                    }
                    Some((_, d)) => s.push(d),
                }
            }
            toks.push((Tok::Text(s), line, i));
            continue;
        }
        if c == '=' && it.peek().is_some_and(|&(_, d)| d == '>') {
            it.next();
            toks.push((Tok::Arrow, line, i));
            continue;
        }
        if "{}()<>[]|:;,=*?.".contains(c) {
            toks.push((Tok::Punct(c), line, i));
            continue;
        }
        return Err(format!("line {line}: `{c}` is not part of a declaration"));
    }
    Ok(Lexed { toks })
}

struct Reader<'t> {
    text: &'t str,
    toks: Vec<(Tok, usize, usize)>,
    at: usize,
    world: World,
    depth: usize,
    way: Way,
    locals: Vec<String>,
}

const PRIMS: [(&str, Wit); 14] = [
    ("i8", Wit::S8),
    ("i16", Wit::S16),
    ("i32", Wit::S32),
    ("i64", Wit::S64),
    ("u8", Wit::U8),
    ("u16", Wit::U16),
    ("u32", Wit::U32),
    ("u64", Wit::U64),
    ("f32", Wit::F32),
    ("f64", Wit::F64),
    ("boolean", Wit::Bool),
    ("string", Wit::String),
    ("decimal", Wit::Decimal),
    ("Places", Wit::Places),
];

pub(crate) fn read(text: &str) -> Result<World, String> {
    let Lexed { toks } = lex(text)?;
    let mut r = Reader {
        text,
        toks,
        at: 0,
        world: World::default(),
        depth: 0,
        way: Way::Neither,
        locals: vec![],
    };
    while r.at < r.toks.len() {
        r.item()?;
    }
    Ok(r.world)
}

impl Reader<'_> {
    fn line(&self) -> usize {
        self.toks
            .get(self.at)
            .or_else(|| self.toks.last())
            .map_or(1, |t| t.1)
    }

    fn fail<T>(&self, what: &str) -> Result<T, String> {
        let got = match self.toks.get(self.at).map(|t| &t.0) {
            Some(Tok::Word(w)) => format!("`{w}`"),
            Some(Tok::Text(s)) => format!("\"{s}\""),
            Some(Tok::Num(n)) => n.clone(),
            Some(Tok::Punct(c)) => format!("`{c}`"),
            Some(Tok::Arrow) => "`=>`".to_owned(),
            None => "the end".to_owned(),
        };
        Err(format!(
            "line {}: expected {what}, found {got}",
            self.line()
        ))
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.at).map(|t| &t.0)
    }

    fn peek_at(&self, n: usize) -> Option<&Tok> {
        self.toks.get(self.at + n).map(|t| &t.0)
    }

    fn is_punct(&self, c: char) -> bool {
        self.peek() == Some(&Tok::Punct(c))
    }

    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Word(x)) if x == w)
    }

    fn punct(&mut self, c: char) -> Result<(), String> {
        if self.is_punct(c) {
            self.at += 1;
            Ok(())
        } else {
            self.fail(&format!("`{c}`"))
        }
    }

    fn word(&mut self, w: &str) -> Result<(), String> {
        if self.is_word(w) {
            self.at += 1;
            Ok(())
        } else {
            self.fail(&format!("`{w}`"))
        }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(Tok::Word(w)) => {
                let w = w.clone();
                self.at += 1;
                Ok(w)
            }
            _ => self.fail("a name"),
        }
    }

    fn item(&mut self) -> Result<(), String> {
        if self.is_word("type") {
            return self.alias();
        }
        if self.is_word("export") {
            return self.export();
        }
        self.word("declare")?;
        if self.is_word("class") {
            return self.class();
        }
        if self.is_word("namespace") {
            return self.namespace();
        }
        self.word("function")?;
        let f = self.sig(Way::ToHost)?;
        self.punct(';')?;
        self.import(f)
    }

    fn import(&mut self, f: WorldFunc) -> Result<(), String> {
        if self.world.import(&f.name).is_some() {
            return Err(format!(
                "line {}: `{}` is declared twice",
                self.line(),
                f.name
            ));
        }
        self.world.imports.push(f);
        Ok(())
    }

    fn export(&mut self) -> Result<(), String> {
        self.word("export")?;
        if self.is_punct('*') {
            return self.open_exports();
        }
        self.word("declare")?;
        self.word("function")?;
        let line = self.line();
        let f = self.sig(Way::ToProgram)?;
        self.punct(';')?;
        if !f.type_params.is_empty() {
            return Err(format!(
                "line {line}: the host calls `{}` with no type parameters",
                f.name
            ));
        }
        if self.world.exports.iter().any(|e| e.name == f.name) {
            return Err(format!("line {line}: `{}` is declared twice", f.name));
        }
        self.world.exports.push(crate::world::WorldExport {
            name: f.name,
            params: f.params.into_iter().map(|p| p.ty).collect(),
            result: f.result,
            is_async: f.is_async,
        });
        Ok(())
    }

    fn open_exports(&mut self) -> Result<(), String> {
        self.punct('*')?;
        self.word("from")?;
        if self.peek() != Some(&Tok::Text("app".to_owned())) {
            return Err(format!(
                "line {}: a world whose program may export anything writes it `{OPEN_EXPORTS}`",
                self.line()
            ));
        }
        self.at += 1;
        self.punct(';')?;
        self.world.open_exports = true;
        Ok(())
    }

    fn alias(&mut self) -> Result<(), String> {
        self.word("type")?;
        let line = self.line();
        let n = self.name()?;
        let type_params = self.type_params()?;
        self.punct('=')?;
        self.locals.clone_from(&type_params);
        let w = self.alias_body(&n, &type_params, line);
        self.locals.clear();
        let w = w?;
        self.punct(';')?;
        if self.world.named_type(&n).is_some() {
            return Err(format!("line {line}: `{n}` is declared twice"));
        }
        let t = WorldType {
            name: n,
            type_params,
            ty: w,
        };
        if let Some(p) = t.unused_param() {
            return Err(format!(
                "line {line}: `{}` does not use its type parameter `{p}`",
                t.name
            ));
        }
        self.world.types.push(t);
        Ok(())
    }

    fn alias_body(&mut self, n: &str, type_params: &[String], line: usize) -> Result<Wit, String> {
        if !matches!(
            self.peek(),
            Some(Tok::Text(_) | Tok::Num(_) | Tok::Punct('{'))
        ) {
            return self.fail("a record `{ ... }`, cases in quotes or numbers");
        }
        let mut arms = self.arms()?;
        if arms.iter().all(|a| matches!(a, Arm::Case(..))) {
            let (tag, cases) = cases(arms, &format!("`{n}`"), line)?;
            let name = if type_params.is_empty() {
                n.to_owned()
            } else {
                format!("{n}<{}>", type_params.join(", "))
            };
            return Ok(Wit::Tagged(Some(name), tag, cases));
        }
        if let Some(members) = literals(&arms) {
            if !type_params.is_empty() {
                return Err(format!(
                    "line {line}: `{n}` is a set of names and takes no type parameters"
                ));
            }
            return Ok(Wit::Enum(Some(n.to_owned()), members));
        }
        if let Some(c) = numbers(&arms) {
            return Ok(Wit::Choice(c));
        }
        match arms.pop() {
            Some(Arm::Ty(w @ Wit::Record(_))) if arms.is_empty() => Ok(w),
            _ => Err(format!(
                "line {line}: `{n}` names a record, a set of texts in quotes, a set of numbers or a union of cases that one field tells apart"
            )),
        }
    }

    fn starts_case(&self) -> bool {
        self.is_punct('{')
            && matches!(self.peek_at(1), Some(Tok::Word(_)))
            && self.peek_at(2) == Some(&Tok::Punct(':'))
            && match self.peek_at(3) {
                Some(Tok::Text(_)) => true,
                Some(Tok::Word(w)) => w == "true" || w == "false",
                _ => false,
            }
    }

    fn case(&mut self) -> Result<(Tag, Case), String> {
        self.at += 1;
        let field = self.name()?;
        self.at += 1;
        let (kind, bools) = match self.peek().cloned() {
            Some(Tok::Text(k)) => (k, false),
            Some(Tok::Word(k)) => (k, true),
            _ => return self.fail("a kind"),
        };
        self.at += 1;
        if self.is_punct(';') {
            self.at += 1;
        }
        let fields = self.moving(Way::Neither, Self::fields)?;
        Ok((Tag { field, bools }, (kind, fields)))
    }

    fn record(&mut self) -> Result<Wit, String> {
        self.punct('{')?;
        self.moving(Way::Neither, Self::fields).map(Wit::Record)
    }

    fn typed(&mut self, name: String) -> Result<Field, String> {
        let optional = self.is_punct('?');
        self.at += usize::from(optional);
        self.punct(':')?;
        let line = self.line();
        match self.ty()? {
            Wit::Option(_) if optional => Err(format!(
                "line {line}: `{name}?:` may be left out, and its type takes `null` too: write `{name}?: T`, or `{name}: T | null`"
            )),
            t if optional => Ok(Field::optional(name, t)),
            t => Ok(Field::new(name, t)),
        }
    }

    fn fields(&mut self) -> Result<Vec<Field>, String> {
        let mut fs = vec![];
        while !self.is_punct('}') {
            let f = self.name()?;
            fs.push(self.typed(f)?);
            if self.is_punct(';') {
                self.at += 1;
            } else if !self.is_punct('}') {
                return self.fail("`;` or `}`");
            }
        }
        self.at += 1;
        Ok(fs)
    }

    fn class(&mut self) -> Result<(), String> {
        self.word("class")?;
        let line = self.line();
        let name = self.name()?;
        let type_params = self.type_params()?;
        self.punct('{')?;
        let mut methods: Vec<WorldFunc> = vec![];
        while !self.is_punct('}') {
            let m = self.sig(Way::ToHost)?;
            self.punct(';')?;
            if !m.type_params.is_empty() {
                return Err(format!(
                    "line {line}: method `{}` of `{name}` takes no type parameters of its own",
                    m.name
                ));
            }
            if methods.iter().any(|o| o.name == m.name) {
                return Err(format!("line {line}: `{name}` declares `{}` twice", m.name));
            }
            methods.push(m);
        }
        self.at += 1;
        if self.world.resource(&name).is_some() {
            return Err(format!("line {line}: `{name}` is declared twice"));
        }
        self.world.resources.push(WorldResource {
            name,
            type_params,
            methods,
        });
        Ok(())
    }

    fn namespace(&mut self) -> Result<(), String> {
        self.word("namespace")?;
        let space = self.name()?;
        self.punct('{')?;
        while !self.is_punct('}') {
            self.word("function")?;
            let mut f = self.sig(Way::ToHost)?;
            self.punct(';')?;
            f.name = format!("{space}.{}", f.name);
            self.import(f)?;
        }
        self.at += 1;
        Ok(())
    }

    fn type_params(&mut self) -> Result<Vec<String>, String> {
        if !self.is_punct('<') {
            return Ok(vec![]);
        }
        self.at += 1;
        let mut ps = vec![self.name()?];
        while self.is_punct(',') {
            self.at += 1;
            ps.push(self.name()?);
        }
        self.punct('>')?;
        Ok(ps)
    }

    fn moving<T>(
        &mut self,
        way: Way,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let was = std::mem::replace(&mut self.way, way);
        let done = f(self);
        self.way = was;
        done
    }

    fn sig(&mut self, way: Way) -> Result<WorldFunc, String> {
        let name = self.name()?;
        let type_params = self.type_params()?;
        let params = self.moving(way, Self::params)?;
        self.punct(':')?;
        let (result, is_async) = self.moving(way.back(), Self::result)?;
        Ok(WorldFunc {
            name,
            type_params,
            params,
            result,
            is_async,
        })
    }

    fn params(&mut self) -> Result<Vec<Field>, String> {
        self.punct('(')?;
        let mut ps = vec![];
        while !self.is_punct(')') {
            let name = self.name()?;
            ps.push(self.typed(name)?);
            if self.is_punct(',') {
                self.at += 1;
            } else if !self.is_punct(')') {
                return self.fail("`,` or `)`");
            }
        }
        self.at += 1;
        Ok(ps)
    }

    fn func_type(&mut self) -> Result<Wit, String> {
        self.nest()?;
        let params = self.moving(self.way.back(), Self::params)?;
        if self.peek() != Some(&Tok::Arrow) {
            return self.fail("`=>`");
        }
        self.at += 1;
        let (result, is_async) = self.result()?;
        self.depth -= 1;
        Ok(Wit::Func(Box::new(FuncType {
            params,
            result,
            is_async,
        })))
    }

    fn starts_fn(&self) -> bool {
        self.is_punct('(')
            && match self.peek_at(1) {
                Some(Tok::Punct(')')) => true,
                Some(Tok::Word(_)) => self.peek_at(2) == Some(&Tok::Punct(':')),
                _ => false,
            }
    }

    fn result(&mut self) -> Result<(Option<Wit>, bool), String> {
        if self.is_word("Promise") && self.peek_at(1) == Some(&Tok::Punct('<')) {
            self.at += 2;
            let r = self.value()?;
            self.punct('>')?;
            return Ok((r, true));
        }
        Ok((self.value()?, false))
    }

    fn value(&mut self) -> Result<Option<Wit>, String> {
        if self.is_word("void") {
            self.at += 1;
            return Ok(None);
        }
        self.ty().map(Some)
    }

    fn nest(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > WIT_DEPTH {
            return Err(format!(
                "line {}: a type nests more than {WIT_DEPTH} deep",
                self.line()
            ));
        }
        Ok(())
    }

    fn arms(&mut self) -> Result<Vec<Arm>, String> {
        let mut arms = vec![self.postfix()?];
        while self.is_punct('|') && self.peek_at(1) != Some(&Tok::Word("null".to_owned())) {
            self.at += 1;
            arms.push(self.postfix()?);
        }
        Ok(arms)
    }

    fn ty(&mut self) -> Result<Wit, String> {
        if self.starts_fn() {
            return self.func_type();
        }
        self.nest()?;
        let line = self.line();
        let mut arms = self.arms()?;
        let mut w = if arms.len() == 1 {
            arms.remove(0).alone()
        } else if let Some(members) = literals(&arms) {
            Wit::Enum(None, members)
        } else if let Some(c) = numbers(&arms) {
            Wit::Choice(c)
        } else if arms.iter().all(|a| matches!(a, Arm::Case(..))) {
            let (tag, cases) = cases(arms, "a union", line)?;
            Wit::Tagged(None, tag, cases)
        } else {
            return self.fail("a tagged union with `kind` instead of a union of types");
        };
        while self.is_punct('|') {
            self.at += 1;
            if !self.is_word("null") {
                return self.fail("`null` last");
            }
            self.at += 1;
            w = Wit::Option(Box::new(w));
        }
        self.depth -= 1;
        Ok(w)
    }

    fn only_read(&self) -> Result<(), String> {
        if self.way == Way::ToHost {
            return Ok(());
        }
        Err(format!(
            "line {}: only what the program gives the host is written readonly: write the type alone here",
            self.line()
        ))
    }

    fn postfix(&mut self) -> Result<Arm, String> {
        if self.is_word("readonly") {
            self.only_read()?;
            self.at += 1;
            if self.is_word("readonly") {
                return self.fail("`readonly` once");
            }
            return match self.postfix()? {
                Arm::Ty(w @ (Wit::List(_) | Wit::Tuple(_))) => Ok(Arm::Ty(w)),
                _ => self.fail("a list, `readonly T[]`"),
            };
        }
        let mut arm = if self.starts_case() {
            let (tag, case) = self.case()?;
            Arm::Case(tag, case)
        } else {
            Arm::Ty(self.primary()?)
        };
        while self.is_punct('[') && self.peek_at(1) == Some(&Tok::Punct(']')) {
            self.at += 2;
            arm = Arm::Ty(Wit::List(Box::new(arm.alone())));
        }
        Ok(arm)
    }

    fn close_angle(&mut self) -> Result<usize, String> {
        let mut depth = 0usize;
        while let Some((t, _, at)) = self.toks.get(self.at) {
            self.at += 1;
            match t {
                Tok::Punct('<') => depth += 1,
                Tok::Punct('>') if depth == 1 => return Ok(at + 1),
                Tok::Punct('>') => depth -= 1,
                _ => {}
            }
        }
        self.fail("`>`")
    }

    fn inside(&mut self) -> Result<Wit, String> {
        self.only_read()?;
        self.at += 2;
        let w = self.ty()?;
        self.punct('>')?;
        Ok(w)
    }

    fn tuple(&mut self) -> Result<Wit, String> {
        self.punct('[')?;
        let mut parts = vec![self.ty()?];
        while self.is_punct(',') {
            self.at += 1;
            parts.push(self.ty()?);
        }
        self.punct(']')?;
        Ok(Wit::Tuple(parts))
    }

    fn map(&mut self, kind: MapKind) -> Result<Wit, String> {
        self.at += 2;
        let k = self.ty()?;
        self.punct(',')?;
        let v = self.ty()?;
        self.punct('>')?;
        Ok(Wit::Map(kind, Box::new(k), Box::new(v)))
    }

    fn partial(&mut self) -> Result<Wit, String> {
        let line = self.line();
        self.at += 2;
        let Wit::Map(MapKind::Record, k, v) = self.ty()? else {
            return Err(format!(
                "line {line}: `Partial` is for a `Record`, `Partial<Record<K, V>>`"
            ));
        };
        self.punct('>')?;
        Ok(Wit::Map(MapKind::Partial, k, v))
    }

    fn own(&mut self) -> Result<Option<Wit>, String> {
        let Some(Tok::Word(w)) = self.peek() else {
            return Ok(None);
        };
        let kept = w.starts_with("Readonly");
        if matches!(w.as_str(), "ReadonlyMap" | "ReadonlySet") {
            self.only_read()?;
        }
        match w.strip_prefix("Readonly").unwrap_or(w) {
            "Map" => self.map(MapKind::Map),
            "Set" => {
                self.at += 2;
                let t = self.ty()?;
                self.punct('>')?;
                Ok(Wit::Set(Box::new(t)))
            }
            "Record" if !kept => self.map(MapKind::Record),
            "Partial" if !kept => self.partial(),
            _ => return Ok(None),
        }
        .map(Some)
    }

    fn date(&mut self) -> Result<Wit, String> {
        self.at += 2;
        match self.peek() {
            Some(Tok::Word(w)) if let Some(kind) = DateKind::named(w) => {
                self.at += 1;
                Ok(Wit::Date(kind))
            }
            _ => self.fail("a type of `Temporal`"),
        }
    }

    fn primary(&mut self) -> Result<Wit, String> {
        if self.is_punct('(') {
            self.at += 1;
            let w = self.ty()?;
            self.punct(')')?;
            return Ok(w);
        }
        if self.is_punct('{') {
            return self.record();
        }
        if self.is_punct('[') {
            return self.tuple();
        }
        if self.is_word("Temporal") && self.peek_at(1) == Some(&Tok::Punct('.')) {
            return self.date();
        }
        if let Some(Tok::Text(s)) = self.peek() {
            let w = Wit::Enum(None, vec![s.clone()]);
            self.at += 1;
            return Ok(w);
        }
        if let Some(Tok::Num(n)) = self.peek() {
            let Some(c) = one_number(n) else {
                return self.fail("a number that a type can hold");
            };
            self.at += 1;
            return Ok(Wit::Choice(c));
        }
        let start = self.toks.get(self.at).map_or(0, |t| t.2);
        if self.peek_at(1) == Some(&Tok::Punct('<')) {
            if self.is_word("Readonly") {
                return self.inside();
            }
            if self.is_word("ReadonlyArray") {
                return Ok(Wit::List(Box::new(self.inside()?)));
            }
            if let Some(w) = self.own()? {
                return Ok(w);
            }
        }
        let n = self.name()?;
        if let Some((_, w)) = PRIMS.iter().find(|(p, _)| *p == n) {
            return Ok(w.clone());
        }
        if self.locals.contains(&n) {
            return Ok(Wit::Handle(n));
        }
        let line = self.line();
        let generic = self
            .world
            .named_type(&n)
            .filter(|t| !t.type_params.is_empty())
            .cloned();
        if let Some(t) = generic {
            if !self.is_punct('<') {
                return Err(format!(
                    "line {line}: `{n}` takes {} type arguments: write `{n}<...>`",
                    t.type_params.len()
                ));
            }
            self.at += 1;
            let mut args = vec![self.ty()?];
            while self.is_punct(',') {
                self.at += 1;
                args.push(self.ty()?);
            }
            self.punct('>')?;
            return t
                .instance(&args, &self.world.types)
                .map_err(|e| format!("line {line}: {e}"));
        }
        if self.is_punct('<') {
            if self.world.named_type(&n).is_some() {
                return Err(format!("line {line}: `{n}` takes no type arguments"));
            }
            let end = self.close_angle()?;
            return Ok(Wit::Handle(self.text[start..end].to_owned()));
        }
        Ok(self
            .world
            .named_type(&n)
            .map_or_else(|| Wit::Handle(n.clone()), |t| t.ty.clone()))
    }
}
