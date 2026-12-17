use oxc_ast::ast::{Declaration, Function, Program, Statement};
use oxc_span::Span;

use crate::abi::{Interface, Wit};
use crate::{R, err_rule, err_rule_fix};

const RULE: &str = "export-matches-world";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    pub exports: Vec<WorldExport>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldExport {
    pub name: String,
    pub params: Vec<Wit>,
    pub result: Option<Wit>,
    pub is_async: bool,
}

impl World {
    pub fn parse(text: &str) -> Result<World, String> {
        let mut p = WitText {
            toks: tokens(text),
            at: 0,
            types: vec![],
        };
        p.world()
    }
}

fn tokens(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("");
        let mut word = String::new();
        for c in line.chars() {
            if c.is_alphanumeric() || matches!(c, '_' | '-' | '$') {
                if c == '-' && word.is_empty() {
                    out.push("-".to_owned());
                } else {
                    word.push(c);
                }
                continue;
            }
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            if c == '>' && out.last().is_some_and(|t| t == "-") {
                out.pop();
                out.push("->".to_owned());
            } else if !c.is_whitespace() {
                out.push(c.to_string());
            }
        }
        if !word.is_empty() {
            out.push(word);
        }
    }
    out
}

struct WitText {
    toks: Vec<String>,
    at: usize,
    types: Vec<(String, Wit)>,
}

impl WitText {
    fn peek(&self) -> Option<&str> {
        self.toks.get(self.at).map(String::as_str)
    }

    fn next(&mut self) -> Result<String, String> {
        let t = self
            .toks
            .get(self.at)
            .cloned()
            .ok_or_else(|| "the world ends too early".to_owned())?;
        self.at += 1;
        Ok(t)
    }

    fn eat(&mut self, t: &str) -> bool {
        if self.peek() == Some(t) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, t: &str) -> Result<(), String> {
        let got = self.next()?;
        if got == t {
            Ok(())
        } else {
            Err(format!("the world has `{got}` where `{t}` goes"))
        }
    }

    fn world(&mut self) -> Result<World, String> {
        self.expect("world")?;
        self.next()?;
        self.expect("{")?;
        let mut w = World::default();
        while !self.eat("}") {
            match self.next()?.as_str() {
                "export" => w.exports.push(self.export()?),
                "import" => self.skip_item()?,
                "record" => self.record()?,
                "enum" => self.enumeration()?,
                "resource" => {
                    let n = self.next()?;
                    self.expect(";")?;
                    self.types.push((n.clone(), Wit::Handle(n)));
                }
                "type" => {
                    let n = self.next()?;
                    self.expect("=")?;
                    let t = self.ty()?;
                    self.expect(";")?;
                    self.types.push((n, t));
                }
                other => return Err(format!("the world has `{other}`, which tsw does not read")),
            }
        }
        if let Some(t) = self.peek() {
            return Err(format!("the world has `{t}` after its end"));
        }
        Ok(w)
    }

    fn skip_item(&mut self) -> Result<(), String> {
        let mut depth = 0;
        loop {
            match self.next()?.as_str() {
                "{" | "(" => depth += 1,
                "}" | ")" => depth -= 1,
                ";" if depth == 0 => return Ok(()),
                _ => {}
            }
        }
    }

    fn export(&mut self) -> Result<WorldExport, String> {
        let name = self.next()?;
        self.expect(":")?;
        let is_async = self.eat("async");
        self.expect("func")?;
        self.expect("(")?;
        let mut params = vec![];
        while !self.eat(")") {
            self.next()?;
            self.expect(":")?;
            params.push(self.ty()?);
            self.eat(",");
        }
        let result = if self.eat("->") {
            Some(self.ty()?)
        } else {
            None
        };
        self.expect(";")?;
        Ok(WorldExport {
            name,
            params,
            result,
            is_async,
        })
    }

    fn record(&mut self) -> Result<(), String> {
        let n = self.next()?;
        self.expect("{")?;
        let mut fields = vec![];
        while !self.eat("}") {
            let f = self.next()?;
            self.expect(":")?;
            fields.push((f, self.ty()?));
            self.eat(",");
        }
        self.types.push((n, Wit::Record(fields)));
        Ok(())
    }

    fn enumeration(&mut self) -> Result<(), String> {
        let n = self.next()?;
        self.expect("{")?;
        let mut cases = vec![];
        while !self.eat("}") {
            cases.push(self.next()?);
            self.eat(",");
        }
        self.types.push((n.clone(), Wit::Enum(n, cases)));
        Ok(())
    }

    fn ty(&mut self) -> Result<Wit, String> {
        let t = self.next()?;
        Ok(match t.as_str() {
            "s64" => Wit::S64,
            "f64" => Wit::F64,
            "bool" => Wit::Bool,
            "string" => Wit::String,
            "list" | "option" | "own" | "borrow" => {
                self.expect("<")?;
                let inner = self.ty()?;
                self.expect(">")?;
                match t.as_str() {
                    "list" => Wit::List(Box::new(inner)),
                    "option" => Wit::Option(Box::new(inner)),
                    _ => inner,
                }
            }
            n => self
                .types
                .iter()
                .find(|(k, _)| k == n)
                .map(|(_, w)| w.clone())
                .ok_or_else(|| format!("the world uses `{n}` before it defines it"))?,
        })
    }
}

pub(crate) fn wit_ts(w: &Wit) -> String {
    match w {
        Wit::S64 => "i64".to_owned(),
        Wit::F64 => "f64".to_owned(),
        Wit::Bool => "boolean".to_owned(),
        Wit::String => "string".to_owned(),
        Wit::List(t) => match **t {
            Wit::Option(_) => format!("({})[]", wit_ts(t)),
            _ => format!("{}[]", wit_ts(t)),
        },
        Wit::Option(t) => format!("{} | null", wit_ts(t)),
        Wit::Record(fs) => {
            let fs: Vec<String> = fs
                .iter()
                .map(|(n, t)| format!("{n}: {}", wit_ts(t)))
                .collect();
            format!("{{ {} }}", fs.join("; "))
        }
        Wit::Handle(n) | Wit::Enum(n, _) => n.clone(),
        Wit::Func => "function".to_owned(),
    }
}

fn shape(params: &[Wit], result: Option<&Wit>, is_async: bool) -> String {
    let ps: Vec<String> = params
        .iter()
        .enumerate()
        .map(|(i, t)| format!("a{i}: {}", wit_ts(t)))
        .collect();
    let r = result.map_or_else(|| "void".to_owned(), wit_ts);
    if is_async {
        format!("({}) => Promise<{r}>", ps.join(", "))
    } else {
        format!("({}) => {r}", ps.join(", "))
    }
}

fn exported<'a, 's>(program: &'a Program<'s>, from: u32) -> Vec<(Span, &'a Function<'s>)> {
    program
        .body
        .iter()
        .filter_map(|s| match s {
            Statement::ExportDeclaration(e) if e.span.start >= from => match &e.declaration {
                Declaration::FunctionDeclaration(f) if !f.declare && f.body.is_some() => {
                    Some((e.span, &**f))
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

pub(crate) fn check(
    program: &Program<'_>,
    from: u32,
    interface: &Interface,
    world: &World,
) -> R<()> {
    let decls = exported(program, from);
    for (at, f) in &decls {
        let Some(id) = &f.id else { continue };
        let name = id.name.as_str();
        let Some(want) = world.exports.iter().find(|w| w.name == name) else {
            return err_rule_fix(
                id.span,
                RULE,
                format!(
                    "the host does not call `{name}`: its world has no export by that name, so drop `export`"
                ),
                Some((Span::new(at.start, f.span.start), String::new())),
            );
        };
        let wanted = shape(&want.params, want.result.as_ref(), want.is_async);
        if f.r#async && !want.is_async {
            return err_rule(
                id.span,
                RULE,
                format!(
                    "`{name}` is async, but the host calls it as {wanted}, which returns at once: drop `async` and `await` here; to wait on the host from it, hand an `async` arrow to a host function that takes a function returning `Promise`"
                ),
            );
        }
        if !f.r#async && want.is_async {
            return err_rule(
                id.span,
                RULE,
                format!(
                    "the host calls `{name}` as {wanted} and waits for it: declare it `export async function {name}(...): Promise<...>`"
                ),
            );
        }
        let Some(item) = interface.export(name) else {
            continue;
        };
        let result = if f.r#async {
            interface
                .export(&format!("{name}$result"))
                .and_then(|r| r.result.clone())
        } else {
            item.result.clone()
        };
        if item.params != want.params || result != want.result {
            let got = shape(&item.params, result.as_ref(), f.r#async);
            return err_rule(
                id.span,
                RULE,
                format!("the host calls `{name}` as {wanted}, but it is {got}"),
            );
        }
    }
    for want in &world.exports {
        let found = decls.iter().any(|(_, f)| {
            f.id.as_ref()
                .is_some_and(|id| id.name == want.name.as_str())
        });
        if !found {
            let wanted = shape(&want.params, want.result.as_ref(), want.is_async);
            let head = if want.is_async {
                "export async function"
            } else {
                "export function"
            };
            return err_rule(
                Span::new(from, from),
                RULE,
                format!(
                    "the host calls `{}` as {wanted}: add `{head} {}(...)`",
                    want.name, want.name
                ),
            );
        }
    }
    Ok(())
}
