use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, Declaration, Function, Program, PropertyKey, Statement,
    TSNamespaceDeclarationBody, TSTypeParameterDeclaration,
};
use oxc_span::{GetSpan, Span};

use crate::abi::{Interface, Wit};
use crate::limits::WIT_DEPTH;
use crate::{R, err_rule, err_rule_fix};

const RULE: &str = "export-matches-world";
const HOST_RULE: &str = "host-from-world";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    pub exports: Vec<WorldExport>,
    pub imports: Vec<WorldFunc>,
    pub resources: Vec<WorldResource>,
    pub types: Vec<(String, Wit)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldExport {
    pub name: String,
    pub params: Vec<Wit>,
    pub result: Option<Wit>,
    pub is_async: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldFunc {
    pub name: String,
    pub type_params: Vec<String>,
    pub params: Vec<WorldParam>,
    pub result: Option<Wit>,
    pub is_async: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldParam {
    pub name: String,
    pub ty: Wit,
    pub func: Option<Box<WorldFunc>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldResource {
    pub name: String,
    pub type_params: Vec<String>,
    pub methods: Vec<WorldFunc>,
}

impl World {
    pub fn parse(text: &str) -> Result<World, String> {
        let mut p = WitText {
            toks: tokens(text),
            at: 0,
            types: vec![],
            named: vec![],
            generics: vec![],
            locals: vec![],
            depth: 0,
        };
        p.world()
    }

    pub fn import(&self, name: &str) -> Option<&WorldFunc> {
        self.imports.iter().find(|f| f.name == name)
    }

    pub fn resource(&self, name: &str) -> Option<&WorldResource> {
        self.resources.iter().find(|r| r.name == name)
    }

    fn add_imports(&mut self, fs: Vec<WorldFunc>) -> Result<(), String> {
        for f in fs {
            if self.import(&f.name).is_some() {
                return Err(format!("the world imports `{}` twice", f.name));
            }
            self.imports.push(f);
        }
        Ok(())
    }

    pub fn ts_type(&self, w: &Wit) -> String {
        wit_ts(w, &self.types)
    }

    pub fn declarations(&self) -> String {
        let mut out = String::new();
        for (n, w) in &self.types {
            let body = match w {
                Wit::Enum(_, cases) => cases
                    .iter()
                    .map(|c| format!("\"{c}\""))
                    .collect::<Vec<_>>()
                    .join(" | "),
                Wit::Record(fs) => record_ts(fs, &self.types),
                _ => continue,
            };
            out.push_str("type ");
            out.push_str(n);
            out.push_str(" = ");
            out.push_str(&body);
            out.push_str(";\n");
        }
        for r in &self.resources {
            out.push_str(&declare_class(r, &self.types));
            out.push('\n');
        }
        let mut spaces: Vec<&str> = vec![];
        for f in &self.imports {
            match f.name.split_once('.') {
                Some((sp, _)) => {
                    if !spaces.contains(&sp) {
                        spaces.push(sp);
                    }
                }
                None => {
                    out.push_str(&declare_fn(f, &self.types));
                    out.push('\n');
                }
            }
        }
        for sp in spaces {
            out.push_str("declare namespace ");
            out.push_str(sp);
            out.push_str(" {");
            for f in &self.imports {
                if f.name.split_once('.').is_some_and(|(s, _)| s == sp) {
                    out.push_str("\n  ");
                    out.push_str(&space_fn(f, &self.types));
                }
            }
            out.push_str("\n}\n");
        }
        out
    }
}

pub fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in name.chars() {
        if c == '_' {
            up = !out.is_empty();
        } else if up {
            out.extend(c.to_uppercase());
            up = false;
        } else {
            out.push(c);
        }
    }
    out
}

fn type_params(ps: &[String]) -> String {
    if ps.is_empty() {
        String::new()
    } else {
        format!("<{}>", ps.join(", "))
    }
}

fn params_ts(f: &WorldFunc, named: &[(String, Wit)]) -> String {
    f.params
        .iter()
        .map(|p| format!("{}: {}", p.name, param_ts(p, named)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn func_ts(f: &WorldFunc, named: &[(String, Wit)]) -> String {
    format!("({}) => {}", params_ts(f, named), result_ts(f, named))
}

fn param_ts(p: &WorldParam, named: &[(String, Wit)]) -> String {
    match &p.func {
        Some(f) => func_ts(f, named),
        None => wit_ts(&p.ty, named),
    }
}

fn result_ts(f: &WorldFunc, named: &[(String, Wit)]) -> String {
    let r = f
        .result
        .as_ref()
        .map_or_else(|| "void".to_owned(), |w| wit_ts(w, named));
    if f.is_async {
        format!("Promise<{r}>")
    } else {
        r
    }
}

fn sig_ts(f: &WorldFunc, named: &[(String, Wit)]) -> String {
    format!(
        "{}{}({}): {}",
        f.name.rsplit_once('.').map_or(f.name.as_str(), |(_, n)| n),
        type_params(&f.type_params),
        params_ts(f, named),
        result_ts(f, named)
    )
}

fn declare_fn(f: &WorldFunc, named: &[(String, Wit)]) -> String {
    format!("declare function {};", sig_ts(f, named))
}

fn space_fn(f: &WorldFunc, named: &[(String, Wit)]) -> String {
    format!("function {};", sig_ts(f, named))
}

fn declare_class(r: &WorldResource, named: &[(String, Wit)]) -> String {
    let mut out = format!("declare class {}{} {{", r.name, type_params(&r.type_params));
    for m in &r.methods {
        out.push_str("\n  ");
        out.push_str(&sig_ts(m, named));
        out.push(';');
    }
    if !r.methods.is_empty() {
        out.push('\n');
    }
    out.push('}');
    out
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
    named: Vec<(String, Wit)>,
    generics: Vec<(String, usize)>,
    locals: Vec<String>,
    depth: usize,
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
                "import" => w.add_imports(self.import()?)?,
                "record" => self.record()?,
                "enum" => self.enumeration()?,
                "variant" => self.variant()?,
                "resource" => {
                    let r = self.resource()?;
                    if w.resource(&r.name).is_some() {
                        return Err(format!("the world has resource `{}` twice", r.name));
                    }
                    w.resources.push(r);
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
        w.types = std::mem::take(&mut self.named);
        Ok(w)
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

    fn generic_names(&mut self) -> Result<Vec<String>, String> {
        let mut ps = vec![];
        if self.eat("<") {
            while !self.eat(">") {
                ps.push(self.next()?);
                self.eat(",");
            }
            if ps.is_empty() {
                return Err("the world has `<>` with no type parameter".to_owned());
            }
        }
        Ok(ps)
    }

    fn import(&mut self) -> Result<Vec<WorldFunc>, String> {
        let name = self.next()?;
        if self.peek() != Some(":")
            || self.toks.get(self.at + 1).map(String::as_str) != Some("interface")
        {
            return Ok(vec![self.import_fn(name)?]);
        }
        self.expect(":")?;
        self.expect("interface")?;
        self.expect("{")?;
        let mut out = vec![];
        while !self.eat("}") {
            let n = self.next()?;
            let f = self.import_fn(n)?;
            out.push(WorldFunc {
                name: format!("{name}.{}", f.name),
                ..f
            });
        }
        self.eat(";");
        if out.is_empty() {
            return Err(format!("the world's interface `{name}` has no functions"));
        }
        Ok(out)
    }

    fn import_fn(&mut self, name: String) -> Result<WorldFunc, String> {
        let type_params = self.generic_names()?;
        self.expect(":")?;
        self.locals.clone_from(&type_params);
        let f = self.func(name, type_params);
        self.locals.clear();
        let f = f?;
        self.expect(";")?;
        Ok(f)
    }

    fn func(&mut self, name: String, type_params: Vec<String>) -> Result<WorldFunc, String> {
        let is_async = self.eat("async");
        self.expect("func")?;
        self.expect("(")?;
        let mut params = vec![];
        while !self.eat(")") {
            let pname = self.next()?;
            self.expect(":")?;
            if matches!(self.peek(), Some("func" | "async")) {
                let inner = self.func(pname.clone(), vec![])?;
                params.push(WorldParam {
                    name: pname,
                    ty: Wit::Func,
                    func: Some(Box::new(inner)),
                });
            } else {
                params.push(WorldParam {
                    name: pname,
                    ty: self.ty()?,
                    func: None,
                });
            }
            self.eat(",");
        }
        let result = if self.eat("->") {
            Some(self.ty()?)
        } else {
            None
        };
        Ok(WorldFunc {
            name,
            type_params,
            params,
            result,
            is_async,
        })
    }

    fn resource(&mut self) -> Result<WorldResource, String> {
        let name = self.next()?;
        let type_params = self.generic_names()?;
        if type_params.is_empty() {
            self.types.push((name.clone(), Wit::Handle(name.clone())));
        } else {
            self.generics.push((name.clone(), type_params.len()));
        }
        let mut methods = vec![];
        if !self.eat(";") {
            self.expect("{")?;
            self.locals.clone_from(&type_params);
            while !self.eat("}") {
                let m = self.next()?;
                if m == "constructor" || m == "static" {
                    self.locals.clear();
                    return Err(format!(
                        "the world has `{m}` in resource `{name}`: tsw resources only have methods, so make it an import that returns `{name}`"
                    ));
                }
                self.expect(":")?;
                let f = self.func(m, vec![])?;
                self.expect(";")?;
                if methods.iter().any(|x: &WorldFunc| x.name == f.name) {
                    self.locals.clear();
                    return Err(format!(
                        "the world has method `{}` twice in resource `{name}`",
                        f.name
                    ));
                }
                methods.push(f);
            }
            self.locals.clear();
        }
        Ok(WorldResource {
            name,
            type_params,
            methods,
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
        let w = Wit::Record(fields);
        self.named.push((n.clone(), w.clone()));
        self.types.push((n, w));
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
        let w = Wit::Enum(n.clone(), cases);
        self.named.push((n.clone(), w.clone()));
        self.types.push((n, w));
        Ok(())
    }

    fn variant(&mut self) -> Result<(), String> {
        let n = self.next()?;
        self.expect("{")?;
        let mut cases = vec![];
        while !self.eat("}") {
            let c = self.next()?;
            if !self.eat("(") {
                return Err(format!(
                    "case `{c}` of variant `{n}` has no type, which tsw does not read yet"
                ));
            }
            cases.push(self.ty()?);
            self.expect(")")?;
            self.eat(",");
        }
        self.types.push((n, Wit::Variant(cases)));
        Ok(())
    }

    fn ty(&mut self) -> Result<Wit, String> {
        if self.depth == WIT_DEPTH {
            return Err(format!(
                "the world nests a type more than {WIT_DEPTH} deep: name the inner types"
            ));
        }
        self.depth += 1;
        let t = self.ty_here();
        self.depth -= 1;
        t
    }

    fn ty_here(&mut self) -> Result<Wit, String> {
        let t = self.next()?;
        Ok(match t.as_str() {
            "s64" => Wit::S64,
            "f64" => Wit::F64,
            "s32" => Wit::S32,
            "u32" => Wit::U32,
            "f32" => Wit::F32,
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
            n if self.locals.iter().any(|l| l == n) => Wit::Handle(n.to_owned()),
            n if self.generics.iter().any(|(g, _)| g == n) => {
                let want = self
                    .generics
                    .iter()
                    .find(|(g, _)| g == n)
                    .map_or(0, |(_, k)| *k);
                self.expect("<")?;
                let mut args = vec![];
                while !self.eat(">") {
                    let a = self.ty()?;
                    args.push(wit_ts(&a, &self.named));
                    self.eat(",");
                }
                if args.len() != want {
                    return Err(format!(
                        "the world gives `{n}` {} type arguments where it takes {want}",
                        args.len()
                    ));
                }
                Wit::Handle(format!("{n}<{}>", args.join(", ")))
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

fn record_ts(fs: &[(String, Wit)], named: &[(String, Wit)]) -> String {
    let fs: Vec<String> = fs
        .iter()
        .map(|(n, t)| format!("{n}: {}", wit_ts(t, named)))
        .collect();
    format!("{{ {} }}", fs.join("; "))
}

fn wit_ts(w: &Wit, named: &[(String, Wit)]) -> String {
    match w {
        Wit::S64 => "i64".to_owned(),
        Wit::F64 => "f64".to_owned(),
        Wit::S32 => "i32".to_owned(),
        Wit::U32 => "u32".to_owned(),
        Wit::F32 => "f32".to_owned(),
        Wit::Bool => "boolean".to_owned(),
        Wit::String => "string".to_owned(),
        Wit::List(t) => {
            let el = wit_ts(t, named);
            if el.contains(' ') {
                format!("({el})[]")
            } else {
                format!("{el}[]")
            }
        }
        Wit::Option(t) => format!("{} | null", wit_ts(t, named)),
        Wit::Record(fs) => named
            .iter()
            .find(|(_, k)| k == w)
            .map_or_else(|| record_ts(fs, named), |(n, _)| n.clone()),
        Wit::Handle(n) | Wit::Enum(n, _) => n.clone(),
        Wit::Func => "function".to_owned(),
        Wit::Variant(cs) => cs
            .iter()
            .map(|c| wit_ts(c, named))
            .collect::<Vec<_>>()
            .join(" | "),
    }
}

fn shape(params: &[Wit], result: Option<&Wit>, is_async: bool, world: &World) -> String {
    let ps: Vec<String> = params
        .iter()
        .enumerate()
        .map(|(i, t)| format!("a{i}: {}", wit_ts(t, &world.types)))
        .collect();
    let r = result.map_or_else(|| "void".to_owned(), |w| wit_ts(w, &world.types));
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

enum Host<'a, 's> {
    Fn(&'a Function<'s>, Option<&'a str>),
    Class(&'a Class<'s>),
}

fn hosts<'a, 's>(program: &'a Program<'s>) -> Vec<Host<'a, 's>> {
    let mut out = vec![];
    for st in &program.body {
        let d = match st {
            Statement::ExportDeclaration(e) => &e.declaration,
            _ => match st.as_declaration() {
                Some(d) => d,
                None => continue,
            },
        };
        match d {
            Declaration::FunctionDeclaration(f) if f.declare || f.body.is_none() => {
                out.push(Host::Fn(f, None));
            }
            Declaration::ClassDeclaration(c) if c.declare => out.push(Host::Class(c)),
            Declaration::TSNamespaceDeclaration(n) => {
                let TSNamespaceDeclarationBody::TSModuleBlock(b) = &n.body else {
                    continue;
                };
                for st in &b.body {
                    let d = match st {
                        Statement::ExportDeclaration(e) => Some(&e.declaration),
                        _ => st.as_declaration(),
                    };
                    if let Some(Declaration::FunctionDeclaration(f)) = d {
                        out.push(Host::Fn(f, Some(n.id.name.as_str())));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = if ca == cb {
                prev
            } else {
                1 + prev.min(row[j]).min(row[j + 1])
            };
            prev = here;
        }
    }
    row[b.len()]
}

fn choices<'w>(name: &str, names: impl Iterator<Item = &'w str>) -> String {
    let mut ns: Vec<&str> = names.collect();
    if ns.is_empty() {
        return String::new();
    }
    ns.sort_by_key(|n| (distance(name, n), *n));
    let shown: Vec<String> = ns.iter().take(8).map(|n| format!("`{n}`")).collect();
    let more = if ns.len() > 8 {
        format!(" and {} more", ns.len() - 8)
    } else {
        String::new()
    };
    format!(" It gives {}{more}.", shown.join(", "))
}

fn same_fn(
    interface: &Interface,
    iname: &str,
    lead: usize,
    names: &[String],
    want: &WorldFunc,
) -> bool {
    let Some(item) = interface.import(iname) else {
        return false;
    };
    let result = if want.is_async {
        match interface.import(&format!("[result]{iname}")) {
            Some(r) => r.result.clone(),
            None => return false,
        }
    } else {
        if interface.import(&format!("[result]{iname}")).is_some() {
            return false;
        }
        item.result.clone()
    };
    if result != want.result || item.params.len() != lead + want.params.len() {
        return false;
    }
    item.params[lead..]
        .iter()
        .zip(&want.params)
        .zip(names)
        .all(|((got, w), pname)| match &w.func {
            None => *got == w.ty,
            Some(cb) => *got == Wit::Func && same_callback(interface, iname, pname, cb),
        })
}

fn same_callback(interface: &Interface, iname: &str, pname: &str, want: &WorldFunc) -> bool {
    let ename = format!("[fn]{iname}.{pname}");
    let Some(item) = interface.export(&ename) else {
        return false;
    };
    let result = if want.is_async {
        if item.result.is_some() {
            return false;
        }
        match interface.export(&format!("{ename}$result")) {
            Some(r) => r.result.clone(),
            None => return false,
        }
    } else {
        if interface.export(&format!("{ename}$result")).is_some() {
            return false;
        }
        item.result.clone()
    };
    let params: Vec<Wit> = want.params.iter().map(|p| p.ty.clone()).collect();
    result == want.result && item.params == params
}

fn param_names(f: &Function<'_>) -> Vec<String> {
    f.params
        .items
        .iter()
        .map(|p| match &p.pattern {
            BindingPattern::BindingIdentifier(b) => b.name.to_string(),
            _ => String::new(),
        })
        .collect()
}

fn generic_count(n: Option<usize>, want: &[String]) -> bool {
    n.unwrap_or(0) == want.len()
}

fn norm(text: &str, rename: &[(&str, &str)]) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if !(c.is_alphanumeric() || c == '_' || c == '$') {
            if !c.is_whitespace() {
                out.push(c);
            }
            i += 1;
            continue;
        }
        let start = i;
        while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') {
            i += 1;
        }
        let word: String = cs[start..i].iter().collect();
        let mut j = i;
        while j < cs.len() && cs[j].is_whitespace() {
            j += 1;
        }
        if cs.get(j) == Some(&':') {
            i = j + 1;
            continue;
        }
        if word == "readonly" {
            continue;
        }
        let word = rename
            .iter()
            .find(|(from, _)| *from == word)
            .map_or(word.as_str(), |(_, to)| *to);
        out.push_str(word);
    }
    out
}

fn same_text(
    src: &str,
    f: &Function<'_>,
    rename: &[(&str, &str)],
    want: &WorldFunc,
    named: &[(String, Wit)],
) -> bool {
    if f.params.rest.is_some() || f.params.items.len() != want.params.len() {
        return false;
    }
    let fits = f.params.items.iter().zip(&want.params).all(|(p, w)| {
        p.type_annotation.as_ref().is_some_and(|ta| {
            norm(ta.type_annotation.span().source_text(src), rename)
                == norm(&param_ts(w, named), &[])
        })
    });
    let got = f.return_type.as_ref().map_or_else(
        || "void".to_owned(),
        |ta| norm(ta.type_annotation.span().source_text(src), rename),
    );
    fits && got == norm(&result_ts(want, named), &[])
}

fn renames<'a>(
    params: Option<&'a oxc_allocator::Box<'_, TSTypeParameterDeclaration<'_>>>,
    want: &'a [String],
) -> Vec<(&'a str, &'a str)> {
    params.map_or_else(Vec::new, |t| {
        t.params
            .iter()
            .zip(want)
            .map(|(p, w)| (p.name.name.as_str(), w.as_str()))
            .collect()
    })
}

fn check_fn(
    src: &str,
    f: &Function<'_>,
    space: Option<&str>,
    interface: &Interface,
    world: &World,
) -> R<()> {
    let Some(id) = &f.id else { return Ok(()) };
    let qualified = space.map(|sp| format!("{sp}.{}", id.name));
    let name = qualified.as_deref().unwrap_or(id.name.as_str());
    let Some(want) = world.import(name) else {
        return err_rule(
            id.span,
            HOST_RULE,
            format!(
                "the host gives no function `{name}`: an app calls only the functions its host's world gives, so call one of those or write this step in the app.{}",
                choices(name, world.imports.iter().map(|f| f.name.as_str()))
            ),
        );
    };
    let n = f.type_parameters.as_ref().map(|t| t.params.len());
    let fits = if want.type_params.is_empty() && n.is_none() {
        same_fn(interface, name, 0, &param_names(f), want)
    } else {
        generic_count(n, &want.type_params)
            && same_text(
                src,
                f,
                &renames(f.type_parameters.as_ref(), &want.type_params),
                want,
                &world.types,
            )
    };
    if fits {
        return Ok(());
    }
    let decl = match space {
        Some(_) => space_fn(want, &world.types),
        None => declare_fn(want, &world.types),
    };
    let names = param_names(f);
    let other = world
        .imports
        .iter()
        .find(|o| {
            o.name != name && o.type_params.is_empty() && same_fn(interface, name, 0, &names, o)
        })
        .map_or_else(String::new, |o| {
            format!(", or to pass this shape, call `{}`", o.name)
        });
    err_rule_fix(
        id.span,
        HOST_RULE,
        format!("the host gives `{name}` as `{decl}`: declare it that way{other}"),
        Some((f.span, decl)),
    )
}

fn check_class(src: &str, c: &Class<'_>, interface: &Interface, world: &World) -> R<()> {
    let Some(id) = &c.id else { return Ok(()) };
    let name = id.name.as_str();
    let Some(want) = world.resource(name) else {
        return err_rule(
            id.span,
            HOST_RULE,
            format!(
                "the host gives no resource `{name}`: an app uses only the resources its host's world gives.{}",
                choices(name, world.resources.iter().map(|r| r.name.as_str()))
            ),
        );
    };
    let decl = declare_class(want, &world.types);
    let wrong = || {
        err_rule_fix(
            id.span,
            HOST_RULE,
            format!("the host gives `{name}` as `{decl}`: declare it that way"),
            Some((c.span, decl.clone())),
        )
    };
    let n = c.type_parameters.as_ref().map(|t| t.params.len());
    if !generic_count(n, &want.type_params) {
        return wrong();
    }
    let rename = renames(c.type_parameters.as_ref(), &want.type_params);
    for el in &c.body.body {
        let ClassElement::MethodDefinition(m) = el else {
            continue;
        };
        let PropertyKey::StaticIdentifier(k) = &m.key else {
            continue;
        };
        let Some(wm) = want.methods.iter().find(|w| w.name == k.name.as_str()) else {
            return err_rule(
                k.span,
                HOST_RULE,
                format!(
                    "the host gives `{name}` no method `{}`.{}",
                    k.name,
                    choices(&k.name, want.methods.iter().map(|m| m.name.as_str()))
                ),
            );
        };
        let fits = if want.type_params.is_empty() {
            same_fn(
                interface,
                &format!("[method]{name}.{}", k.name),
                1,
                &param_names(&m.value),
                wm,
            )
        } else {
            m.value.type_parameters.is_none() && same_text(src, &m.value, &rename, wm, &world.types)
        };
        if !fits {
            return wrong();
        }
    }
    Ok(())
}

pub(crate) fn check(
    program: &Program<'_>,
    from: u32,
    interface: &Interface,
    world: &World,
) -> R<()> {
    for h in hosts(program) {
        match h {
            Host::Fn(f, space) => check_fn(program.source_text, f, space, interface, world)?,
            Host::Class(c) => check_class(program.source_text, c, interface, world)?,
        }
    }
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
        let wanted = shape(&want.params, want.result.as_ref(), want.is_async, world);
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
            let got = shape(&item.params, result.as_ref(), f.r#async, world);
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
            let wanted = shape(&want.params, want.result.as_ref(), want.is_async, world);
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
