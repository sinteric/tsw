use crate::kinds::Kinds;
use crate::trees::Tree;
use crate::typenames::list_name;
use crate::wit::{Field, FuncType, MapKind, Tag, WIT_DEPTH, Wit, text_ts};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    pub exports: Vec<WorldExport>,
    pub imports: Vec<WorldFunc>,
    pub resources: Vec<WorldResource>,
    pub types: Vec<WorldType>,
    pub open_exports: bool,
}

pub(crate) const OPEN_EXPORTS: &str = "export * from \"app\";";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldType {
    pub name: String,
    pub type_params: Vec<String>,
    pub ty: Wit,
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
    pub params: Vec<Field>,
    pub result: Option<Wit>,
    pub is_async: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldResource {
    pub name: String,
    pub type_params: Vec<String>,
    pub methods: Vec<WorldFunc>,
}

impl WorldFunc {
    pub fn func_type(&self) -> FuncType {
        FuncType {
            params: self.params.clone(),
            result: self.result.clone(),
            is_async: self.is_async,
        }
    }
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

    pub fn from_declarations(text: &str) -> Result<World, String> {
        crate::decls::read(text)
    }

    pub fn import(&self, name: &str) -> Option<&WorldFunc> {
        self.imports.iter().find(|f| f.name == name)
    }

    #[cfg(feature = "compile")]
    pub(crate) fn declares(&self, name: &str) -> bool {
        let spaces = self.imports.iter().filter_map(|f| f.name.split_once('.'));
        self.import(name).is_some()
            || self.resource(name).is_some()
            || self.named_type(name).is_some()
            || spaces.map(|(space, _)| space).any(|s| s == name)
    }

    pub fn resource(&self, name: &str) -> Option<&WorldResource> {
        self.resources.iter().find(|r| r.name == name)
    }

    pub fn named_type(&self, name: &str) -> Option<&WorldType> {
        self.types.iter().find(|t| t.name == name)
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
        wit_ts(w, self.names())
    }

    pub fn lacks_name(&self, w: &Wit) -> bool {
        let named = self.names();
        match w {
            Wit::Tree(t) => {
                t.loops_past(&|t| named.object(t)) || t.defs().iter().any(|w| self.lacks_name(w))
            }
            w => w.parts().into_iter().any(|w| self.lacks_name(w)),
        }
    }

    pub(crate) fn names(&self) -> Names<'_> {
        Names::of(&self.types)
    }

    pub fn declarations(&self) -> String {
        let mut out = self.declared(|_| true);
        for e in &self.exports {
            out.push_str(&declare_export(e, self.names()));
            out.push('\n');
        }
        if self.open_exports {
            out.push_str(OPEN_EXPORTS);
            out.push('\n');
        }
        out
    }

    pub(crate) fn declared(&self, shown: impl Fn(&str) -> bool) -> String {
        let mut out = String::new();
        for t in &self.types {
            let body = match &*t.ty.opened() {
                Wit::Enum(_, cases) => enum_ts(cases),
                Wit::Choice(c) => c.ts(),
                Wit::Form(all) => all.ts(),
                Wit::Record(fs) => record_ts(fs, self.names()),
                Wit::Tagged(_, tag, cs) => tagged_ts(tag, cs, self.names()),
                Wit::Union(kinds) => union_ts(kinds, Way::Neither, self.names()),
                _ => continue,
            };
            out.push_str("type ");
            out.push_str(&t.name);
            out.push_str(&type_params(&t.type_params));
            out.push_str(" = ");
            out.push_str(&body);
            out.push_str(";\n");
        }
        for r in &self.resources {
            out.push_str(&declare_class(r, self.names()));
            out.push('\n');
        }
        let mut spaces: Vec<&str> = vec![];
        for f in &self.imports {
            match f.name.split_once('.') {
                Some((sp, _)) => {
                    if !spaces.contains(&sp) && shown(sp) {
                        spaces.push(sp);
                    }
                }
                None => {
                    out.push_str(&declare_fn(f, self.names()));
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
                    out.push_str(&space_fn(f, self.names()));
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

#[derive(Clone, Copy)]
pub(crate) struct Names<'n> {
    pub(crate) types: &'n [WorldType],
    open: Option<&'n Open<'n>>,
}

struct Open<'n> {
    tree: &'n Tree,
    around: Option<&'n Open<'n>>,
}

impl<'n> Names<'n> {
    pub(crate) fn of(types: &'n [WorldType]) -> Names<'n> {
        Names { types, open: None }
    }

    fn own(self, w: &Wit) -> Option<String> {
        let def = match w {
            Wit::Tree(t) => t.def(),
            w => w,
        };
        if let Wit::Enum(Some(n), _) | Wit::Tagged(Some(n), ..) = def {
            return Some(n.clone());
        }
        let mut plain = self.types.iter().filter(|t| t.type_params.is_empty());
        plain.find(|t| t.ty == *w).map(|t| t.name.clone())
    }

    fn fitted(self, w: &Wit) -> Option<String> {
        self.types.iter().find_map(|t| {
            let args = t.fit_among(w, self)?;
            let args: Vec<String> = args.iter().map(|a| wit_ts(a, self)).collect();
            Some(format!("{}<{}>", t.name, args.join(", ")))
        })
    }

    fn object(self, t: &Tree) -> bool {
        matches!(t.def(), Wit::Record(_) | Wit::Tagged(..)) && self.tree(t).is_some()
    }

    fn tree(self, t: &Tree) -> Option<String> {
        let w = Wit::Tree(t.clone());
        self.own(&w).or_else(|| {
            let mut around = self.open;
            while let Some(open) = around {
                if open.tree.same_place(t) {
                    return None;
                }
                around = open.around;
            }
            let here = Open {
                tree: t,
                around: self.open,
            };
            let names = Names {
                types: self.types,
                open: Some(&here),
            };
            names.fitted(&w)
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    ToHost,
    ToProgram,
    Neither,
}

impl Way {
    pub(crate) fn back(self) -> Way {
        match self {
            Way::ToHost => Way::ToProgram,
            Way::ToProgram => Way::ToHost,
            Way::Neither => Way::Neither,
        }
    }
}

fn type_params(ps: &[String]) -> String {
    if ps.is_empty() {
        String::new()
    } else {
        format!("<{}>", ps.join(", "))
    }
}

fn params_ts(f: &WorldFunc, named: Names<'_>) -> String {
    f.params
        .iter()
        .map(|p| field_ts(p, Way::ToHost, named))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn func_type_ts(f: &FuncType, named: Names<'_>) -> String {
    func_ts(f, Way::Neither, named)
}

fn func_ts(f: &FuncType, way: Way, named: Names<'_>) -> String {
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|p| field_ts(p, way.back(), named))
        .collect();
    let r = result_ts(f.result.as_ref(), f.is_async, way, named);
    format!("({}) => {r}", ps.join(", "))
}

fn result_ts(result: Option<&Wit>, is_async: bool, way: Way, named: Names<'_>) -> String {
    let r = result.map_or_else(|| "void".to_owned(), |w| moved_ts(w, way, named));
    if is_async { format!("Promise<{r}>") } else { r }
}

fn moved_ts(w: &Wit, way: Way, named: Names<'_>) -> String {
    match (w, way) {
        (Wit::List(t), _) => {
            let list = list_name(&moved_ts(t, way, named));
            match way {
                Way::ToHost => format!("readonly {list}"),
                Way::ToProgram | Way::Neither => list,
            }
        }
        (Wit::Option(t), _) => format!("{} | null", member_ts(t, way, named)),
        (Wit::Tree(t), _) => tree_ts(t, way, named),
        (Wit::Union(kinds), _) if kinds.only_objects(&[]) => {
            let name = named.own(w).or_else(|| named.fitted(w));
            let text = name.unwrap_or_else(|| union_ts(kinds, Way::Neither, named));
            match way {
                Way::ToHost => format!("Readonly<{text}>"),
                Way::ToProgram | Way::Neither => text,
            }
        }
        (Wit::Union(kinds), _) => {
            let own = if kinds.members().iter().all(|w| w.parts().is_empty()) || way != Way::ToHost
            {
                named.own(w)
            } else {
                None
            };
            own.unwrap_or_else(|| union_ts(kinds, way, named))
        }
        (Wit::Record(_) | Wit::Tagged(..), Way::ToHost) => {
            format!("Readonly<{}>", wit_ts(w, named))
        }
        (Wit::Tuple(ws), _) => {
            let ws: Vec<String> = ws.iter().map(|w| moved_ts(w, way, named)).collect();
            let kept = if way == Way::ToHost { "readonly " } else { "" };
            format!("{kept}[{}]", ws.join(", "))
        }
        (Wit::Set(t), _) => {
            let kept = if way == Way::ToHost { "Readonly" } else { "" };
            format!("{kept}Set<{}>", moved_ts(t, way, named))
        }
        (Wit::Map(kind, k, v), _) => map_ts(*kind, k, v, way, named),
        (Wit::Func(f), _) => func_ts(f, way, named),
        _ => wit_ts(w, named),
    }
}

fn member_ts(w: &Wit, way: Way, named: Names<'_>) -> String {
    let text = moved_ts(w, way, named);
    if matches!(w, Wit::Func(_)) {
        format!("({text})")
    } else {
        text
    }
}

fn union_ts(kinds: &Kinds, way: Way, named: Names<'_>) -> String {
    let all = kinds.members().iter();
    let all: Vec<String> = all.map(|w| member_ts(w, way, named)).collect();
    all.join(" | ")
}

fn tree_ts(t: &Tree, way: Way, named: Names<'_>) -> String {
    let mixed = matches!(t.def(), Wit::Union(kinds) if !kinds.only_objects(t.defs()));
    let through = mixed && way == Way::ToHost;
    let name = if through { None } else { named.tree(t) };
    if let Some(name) = name {
        return match way {
            Way::ToHost => format!("Readonly<{name}>"),
            Way::ToProgram | Way::Neither => name,
        };
    }
    if t.loops_past(&|t| named.object(t)) {
        return Labels::default().text(t, named);
    }
    moved_ts(&t.body(), way, named)
}

#[derive(Default)]
struct Labels(Vec<usize>);

impl Labels {
    fn text(&mut self, t: &Tree, named: Names<'_>) -> String {
        if let Some(at) = self.0.iter().position(|i| *i == t.at()) {
            return format!("#{}", at + 1);
        }
        self.0.push(t.at());
        let label = self.0.len();
        let body = t.with_nodes(&mut |t| {
            let own = named.own(&Wit::Tree(t.clone()));
            Wit::Handle(own.unwrap_or_else(|| self.text(&t, named)))
        });
        format!("#{label}{}", wit_ts(&body, named))
    }
}

fn map_ts(kind: MapKind, k: &Wit, v: &Wit, way: Way, named: Names<'_>) -> String {
    if kind == MapKind::Map {
        let kept = if way == Way::ToHost { "Readonly" } else { "" };
        let (k, v) = (moved_ts(k, way, named), moved_ts(v, way, named));
        return format!("{kept}Map<{k}, {v}>");
    }
    let mut out = format!("Record<{}, {}>", wit_ts(k, named), wit_ts(v, named));
    if kind == MapKind::Partial {
        out = format!("Partial<{out}>");
    }
    if way == Way::ToHost {
        out = format!("Readonly<{out}>");
    }
    out
}

fn sig_ts(f: &WorldFunc, named: Names<'_>) -> String {
    format!(
        "{}{}({}): {}",
        f.name.rsplit_once('.').map_or(f.name.as_str(), |(_, n)| n),
        type_params(&f.type_params),
        params_ts(f, named),
        result_ts(f.result.as_ref(), f.is_async, Way::ToProgram, named)
    )
}

pub(crate) fn declare_fn(f: &WorldFunc, named: Names<'_>) -> String {
    format!("declare function {};", sig_ts(f, named))
}

pub(crate) fn space_fn(f: &WorldFunc, named: Names<'_>) -> String {
    format!("function {};", sig_ts(f, named))
}

fn declare_export(e: &WorldExport, named: Names<'_>) -> String {
    let ps: Vec<String> = e
        .params
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let t = moved_ts(t, Way::ToProgram, named);
            format!("{}: {t}", export_param(i))
        })
        .collect();
    let r = result_ts(e.result.as_ref(), e.is_async, Way::ToHost, named);
    format!(
        "export declare function {}({}): {r};",
        e.name,
        ps.join(", ")
    )
}

fn export_param(i: usize) -> String {
    match u8::try_from(i) {
        Ok(k) if k < 26 => char::from(b'a' + k).to_string(),
        _ => format!("p{i}"),
    }
}

pub(crate) fn declare_class(r: &WorldResource, named: Names<'_>) -> String {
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
    named: Vec<WorldType>,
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
                "export" if self.eat("*") => {
                    self.expect(";")?;
                    w.open_exports = true;
                }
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
            params.push(Field::new(pname, self.ty()?));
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
            fields.push(Field::new(f, self.ty()?));
            self.eat(",");
        }
        let w = Wit::Record(fields);
        self.named.push(WorldType::plain(&n, w.clone()));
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
        let w = Wit::Enum(Some(n.clone()), cases);
        self.named.push(WorldType::plain(&n, w.clone()));
        self.types.push((n, w));
        Ok(())
    }

    fn variant(&mut self) -> Result<(), String> {
        let n = self.next()?;
        self.expect("{")?;
        let mut cases = vec![];
        while !self.eat("}") {
            let c = self.next()?;
            let mut fields = vec![];
            if self.eat("(") {
                fields.push(Field::new(c.clone(), self.ty()?));
                self.expect(")")?;
            }
            cases.push((c, fields));
            self.eat(",");
        }
        let w = Wit::Tagged(Some(n.clone()), Tag::default(), cases);
        self.named.push(WorldType::plain(&n, w.clone()));
        self.types.push((n, w));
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
            "s8" => Wit::S8,
            "s16" => Wit::S16,
            "s32" => Wit::S32,
            "s64" => Wit::S64,
            "u8" => Wit::U8,
            "u16" => Wit::U16,
            "u32" => Wit::U32,
            "u64" => Wit::U64,
            "f32" => Wit::F32,
            "f64" => Wit::F64,
            "bool" => Wit::Bool,
            "string" => Wit::String,
            "func" | "async" => {
                self.at -= 1;
                let f = self.func(String::new(), vec![])?;
                Wit::Func(Box::new(f.func_type()))
            }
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
            "tuple" => {
                self.expect("<")?;
                let mut parts = vec![];
                while !self.eat(">") {
                    parts.push(self.ty()?);
                    self.eat(",");
                }
                Wit::Tuple(parts)
            }
            "map" => {
                self.expect("<")?;
                let k = self.ty()?;
                self.expect(",")?;
                let v = self.ty()?;
                self.expect(">")?;
                Wit::Map(MapKind::Map, Box::new(k), Box::new(v))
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
                    args.push(wit_ts(&a, Names::of(&self.named)));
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

fn field_ts(f: &Field, way: Way, named: Names<'_>) -> String {
    match &f.ty {
        Wit::Option(t) if f.is_optional() => format!("{}?: {}", f.name, moved_ts(t, way, named)),
        t => format!("{}: {}", f.name, moved_ts(t, way, named)),
    }
}

fn enum_ts(cases: &[String]) -> String {
    let cases: Vec<String> = cases.iter().map(|c| text_ts(c)).collect();
    cases.join(" | ")
}

fn record_ts(fs: &[Field], named: Names<'_>) -> String {
    let fs: Vec<String> = fs
        .iter()
        .map(|f| field_ts(f, Way::Neither, named))
        .collect();
    format!("{{ {} }}", fs.join("; "))
}

fn tagged_ts(tag: &Tag, cs: &[(String, Vec<Field>)], named: Names<'_>) -> String {
    cs.iter()
        .map(|(k, fs)| {
            let kind = if tag.bools { k.clone() } else { text_ts(k) };
            let mut parts = vec![format!("{}: {kind}", tag.field)];
            parts.extend(fs.iter().map(|f| field_ts(f, Way::Neither, named)));
            format!("{{ {} }}", parts.join("; "))
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

pub(crate) fn wit_ts(w: &Wit, named: Names<'_>) -> String {
    match w {
        Wit::S8 => "i8".to_owned(),
        Wit::S16 => "i16".to_owned(),
        Wit::S32 => "i32".to_owned(),
        Wit::S64 => "i64".to_owned(),
        Wit::U8 => "u8".to_owned(),
        Wit::U16 => "u16".to_owned(),
        Wit::U32 => "u32".to_owned(),
        Wit::U64 => "u64".to_owned(),
        Wit::F32 => "f32".to_owned(),
        Wit::F64 => "f64".to_owned(),
        Wit::Decimal => "decimal".to_owned(),
        Wit::Places => "Places".to_owned(),
        Wit::Never => "never".to_owned(),
        Wit::Bool => "boolean".to_owned(),
        Wit::String => "string".to_owned(),
        Wit::Date(kind) => format!("Temporal.{}", kind.name()),
        Wit::List(_)
        | Wit::Option(_)
        | Wit::Tuple(_)
        | Wit::Set(_)
        | Wit::Map(..)
        | Wit::Union(_)
        | Wit::Tree(_) => moved_ts(w, Way::Neither, named),
        Wit::Choice(c) => named.own(w).unwrap_or_else(|| c.ts()),
        Wit::Form(all) => named.own(w).unwrap_or_else(|| all.ts()),
        Wit::Record(fs) => {
            let name = named.own(w).or_else(|| named.fitted(w));
            name.unwrap_or_else(|| record_ts(fs, named))
        }
        Wit::Node(i) => format!("#{i}"),
        Wit::Handle(n) | Wit::Enum(Some(n), _) | Wit::Tagged(Some(n), ..) => n.clone(),
        Wit::Enum(None, cases) => enum_ts(cases),
        Wit::Tagged(None, tag, cs) => tagged_ts(tag, cs, named),
        Wit::Func(f) => func_type_ts(f, named),
    }
}
