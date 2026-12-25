use crate::wit::{FuncType, Tag, WIT_DEPTH, Wit};
use crate::world::{OPEN_EXPORTS, World, WorldFunc, WorldParam, WorldResource, WorldType};

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Text(String),
    Punct(char),
    Arrow,
}

type Case = (String, Vec<(String, Wit)>);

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
        if "{}()<>[]|:;,=*".contains(c) {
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
        let f = self.sig()?;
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
        let f = self.sig()?;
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
        Ok(if matches!(self.peek(), Some(Tok::Text(_))) {
            let mut cases = vec![];
            loop {
                match self.peek() {
                    Some(Tok::Text(s)) => {
                        cases.push(s.clone());
                        self.at += 1;
                    }
                    _ => return self.fail("a case in quotes"),
                }
                if !self.is_punct('|') {
                    break;
                }
                self.at += 1;
            }
            if !type_params.is_empty() {
                return Err(format!(
                    "line {line}: `{n}` is a set of names and takes no type parameters"
                ));
            }
            Wit::Enum(n.to_owned(), cases)
        } else if self.starts_case() {
            let (tag, first) = self.case()?;
            let mut cases = vec![first];
            while self.is_punct('|') {
                self.at += 1;
                if !self.starts_case() {
                    return self.fail(&format!("a case `{{ {}: ...; ... }}`", tag.field));
                }
                let (own, (k, fs)) = self.case()?;
                if own != tag {
                    return Err(format!(
                        "line {line}: the cases of `{n}` start with one field that tells them apart, `{}`",
                        tag.field
                    ));
                }
                if cases.iter().any(|(c, _)| *c == k) {
                    return Err(format!(
                        "line {line}: `{n}` has two cases with the kind \"{k}\""
                    ));
                }
                cases.push((k, fs));
            }
            let name = if type_params.is_empty() {
                n.to_owned()
            } else {
                format!("{n}<{}>", type_params.join(", "))
            };
            Wit::Tagged(name, tag, cases)
        } else if self.is_punct('{') {
            self.record()?
        } else {
            return self.fail("a record `{ ... }` or cases in quotes");
        })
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
        Ok((Tag { field, bools }, (kind, self.fields()?)))
    }

    fn record(&mut self) -> Result<Wit, String> {
        self.punct('{')?;
        self.fields().map(Wit::Record)
    }

    fn fields(&mut self) -> Result<Vec<(String, Wit)>, String> {
        let mut fs = vec![];
        while !self.is_punct('}') {
            let f = self.name()?;
            self.punct(':')?;
            let t = self.ty()?;
            fs.push((f, t));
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
            let m = self.sig()?;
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
            let mut f = self.sig()?;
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

    fn sig(&mut self) -> Result<WorldFunc, String> {
        let name = self.name()?;
        let type_params = self.type_params()?;
        let params = self.params()?;
        self.punct(':')?;
        let (result, is_async) = self.result()?;
        Ok(WorldFunc {
            name,
            type_params,
            params,
            result,
            is_async,
        })
    }

    fn params(&mut self) -> Result<Vec<WorldParam>, String> {
        self.punct('(')?;
        let mut ps = vec![];
        while !self.is_punct(')') {
            let name = self.name()?;
            self.punct(':')?;
            let p = WorldParam {
                name,
                ty: self.ty()?,
            };
            ps.push(p);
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
        let params = self.params()?;
        if self.peek() != Some(&Tok::Arrow) {
            return self.fail("`=>`");
        }
        self.at += 1;
        let (result, is_async) = self.result()?;
        self.depth -= 1;
        Ok(Wit::Func(Box::new(FuncType {
            params: params.into_iter().map(|p| (p.name, p.ty)).collect(),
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

    fn ty(&mut self) -> Result<Wit, String> {
        if self.starts_fn() {
            return self.func_type();
        }
        self.nest()?;
        let mut arms = vec![self.postfix()?];
        let mut nulls = 0;
        while self.is_punct('|') {
            self.at += 1;
            if self.is_word("null") {
                self.at += 1;
                nulls += 1;
                continue;
            }
            if nulls > 0 {
                return self.fail("`null` last");
            }
            arms.push(self.postfix()?);
        }
        if arms.len() > 1 {
            return self.fail("a tagged union with `kind` instead of a union of types");
        }
        let mut w = arms.remove(0);
        for _ in 0..nulls {
            w = Wit::Option(Box::new(w));
        }
        self.depth -= 1;
        Ok(w)
    }

    fn postfix(&mut self) -> Result<Wit, String> {
        let mut w = self.primary()?;
        while self.is_punct('[') && self.peek_at(1) == Some(&Tok::Punct(']')) {
            self.at += 2;
            w = Wit::List(Box::new(w));
        }
        Ok(w)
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
        let start = self.toks.get(self.at).map_or(0, |t| t.2);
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
