use tsw::{Wit, World, WorldExport, WorldFunc, WorldParam, WorldResource, WorldType, camel};

use crate::error::Error;
use crate::host::{Answer, Cx, Host, HostFn, IntoAsyncFunc, IntoFunc, Resource};
use crate::val::{Args, Ret, Val, arity, is_type_param, type_args, type_param};

pub struct Space<'h, T> {
    host: &'h mut Host<T>,
    name: String,
}

pub struct Methods<'h, T> {
    host: &'h mut Host<T>,
    name: String,
}

impl<T: 'static> Space<'_, T> {
    pub fn func<A, R>(&mut self, name: &str, f: impl IntoFunc<T, A, R>) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host.add(n, f.into_host_fn());
        self
    }

    pub fn func_async<A, R>(&mut self, name: &str, f: impl IntoAsyncFunc<T, A, R>) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host.add(n, f.into_host_fn());
        self
    }

    pub fn func_dyn(
        &mut self,
        name: &str,
        params: Vec<WorldParam>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    ) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host.add(n, HostFn::of_vals(params, result, f));
        self
    }

    pub fn func_dyn_async(
        &mut self,
        name: &str,
        params: Vec<WorldParam>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
        + Send
        + Sync
        + 'static,
    ) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host.add(n, HostFn::of_vals_async(params, result, f));
        self
    }

    pub fn params(&mut self, names: &[&str]) -> &mut Self {
        self.host.name_params(0, names);
        self
    }
}

impl<T: 'static> Methods<'_, T> {
    pub fn method<A, R>(&mut self, name: &str, f: impl IntoFunc<T, A, R>) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host.add(n, f.into_host_fn());
        self
    }

    pub fn method_async<A, R>(&mut self, name: &str, f: impl IntoAsyncFunc<T, A, R>) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host.add(n, f.into_host_fn());
        self
    }

    pub fn method_dyn(
        &mut self,
        name: &str,
        params: Vec<WorldParam>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    ) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host.add(n, HostFn::of_vals(params, result, f));
        self
    }

    pub fn method_dyn_async(
        &mut self,
        name: &str,
        params: Vec<WorldParam>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
        + Send
        + Sync
        + 'static,
    ) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host.add(n, HostFn::of_vals_async(params, result, f));
        self
    }

    pub fn params(&mut self, names: &[&str]) -> &mut Self {
        self.host.name_params(1, names);
        self
    }
}

impl<T: 'static> Host<T> {
    pub fn namespace(&mut self, name: &str) -> Space<'_, T> {
        Space {
            host: self,
            name: name.to_owned(),
        }
    }

    pub fn resource<R: Resource>(&mut self) -> Methods<'_, T> {
        let name = R::name();
        if !self.resources.contains(&name) {
            self.resources.push(name.clone());
        }
        Methods { host: self, name }
    }

    pub fn export<A: Args, R: Ret>(&mut self, name: &str) -> &mut Self {
        self.add_export::<A, R>(name, false)
    }

    pub fn export_async<A: Args, R: Ret>(&mut self, name: &str) -> &mut Self {
        self.add_export::<A, R>(name, true)
    }

    fn add_export<A: Args, R: Ret>(&mut self, name: &str, is_async: bool) -> &mut Self {
        if A::AT_RUN_TIME || R::AT_RUN_TIME {
            self.misnamed.push(format!(
                "`export` gives `{name}` no types: a `Vec<Val>` or `Option<Val>` is known only at run time, and the world declares an export by its types"
            ));
            return self;
        }
        self.exports.retain(|e| e.name != name);
        self.exports.push(WorldExport {
            name: name.to_owned(),
            params: A::wits(),
            result: R::wit(),
            is_async,
        });
        self
    }

    pub fn params(&mut self, names: &[&str]) -> &mut Self {
        self.name_params(0, names);
        self
    }

    pub fn name_type(&mut self, name: &str, w: Wit) -> &mut Self {
        self.types.push((name.to_owned(), w));
        self
    }

    pub(crate) fn name_params(&mut self, skip: usize, names: &[&str]) {
        let Some(f) = self.last.as_ref().and_then(|n| self.fns.get_mut(n)) else {
            self.misnamed.push(format!(
                "`params({names:?})` comes before any function it could name"
            ));
            return;
        };
        let have = f.sig.len().saturating_sub(skip);
        if have != names.len() {
            let last = self.last.clone().unwrap_or_default();
            self.misnamed.push(format!(
                "`{last}` takes {have} parameters, and `params` names {}",
                names.len()
            ));
            return;
        }
        for (p, n) in f.sig[skip..].iter_mut().zip(names) {
            (*n).clone_into(&mut p.name);
        }
    }

    pub fn world(&self) -> Result<World, Error> {
        if let Some(m) = self.misnamed.first() {
            return Err(Error::World(m.clone()));
        }
        let mut names: Vec<&String> = self.fns.keys().collect();
        names.sort();
        let mut w = World::default();
        let mut uses = Vec::new();
        for (n, t) in &self.types {
            let fits = match t {
                Wit::Record(_) => true,
                Wit::Enum(e, _) | Wit::Tagged(e, _) => {
                    e == n || type_args(e).is_some_and(|(base, _)| base == n)
                }
                _ => false,
            };
            if !fits {
                return Err(Error::World(format!(
                    "`name_type` names `{n}` {t:?}, and only a record, or an enum or a tagged union of that name, takes a name"
                )));
            }
            add_type(&mut w.types, &mut uses, n, t)?;
        }
        let mut methods: Vec<(String, Vec<WorldFunc>)> = Vec::new();
        let mut handles = self.resources.clone();
        for name in names {
            let f = &self.fns[name];
            for (n, t) in &f.named {
                add_type(&mut w.types, &mut uses, n, t)?;
            }
            for p in &f.sig {
                if p.ty == Wit::Func && p.func.is_none() {
                    return Err(Error::World(format!(
                        "`{name}` takes a function `{}` with no signature: a `GuestFn` of `Vec<Val>` or `Option<Val>` is known only at run time, so register `{name}` with `func_dyn` and give that function's parameters and result",
                        p.name
                    )));
                }
                handles_in(&p.ty, p.func.as_deref(), &mut handles);
            }
            if let Some(r) = &f.result {
                handles_in(r, None, &mut handles);
            }
            let func = WorldFunc {
                name: name.clone(),
                type_params: (0..fn_arity(f)).map(type_param).collect(),
                params: f.sig.clone(),
                result: f.result.clone(),
                is_async: f.is_async,
            };
            if let Some(rest) = name.strip_prefix("[method]") {
                let (res, m) = method_of(name, rest, f.sig.first().map(|p| &p.ty))?;
                let func = WorldFunc {
                    name: m.to_owned(),
                    type_params: vec![],
                    params: func.params[1..].to_vec(),
                    ..func
                };
                match methods.iter_mut().find(|(r, _)| r == res) {
                    Some((_, ms)) => ms.push(func),
                    None => methods.push((res.to_owned(), vec![func])),
                }
            } else if name.starts_with('[') {
                return Err(Error::World(format!(
                    "`{name}` is not a name a world gives: register a function by its name, one in a namespace with `namespace`, and a method with `resource`"
                )));
            } else if let Some((base, _)) = type_args(name) {
                if !self.fns.contains_key(base) {
                    return Err(Error::World(format!(
                        "the host gives `{name}`, but no `{base}` with type parameters: register `{base}` with `Generic` too, so the world declares it"
                    )));
                }
            } else {
                w.imports.push(func);
            }
        }
        type_uses(&w.types, &uses)?;
        w.resources = resources(handles, &methods)?;
        w.exports.clone_from(&self.exports);
        Ok(w)
    }
}

fn fn_arity<T>(f: &HostFn<T>) -> usize {
    fn walk<'w>(ps: &'w [tsw::WorldParam], out: &mut Vec<&'w Wit>) {
        for p in ps {
            out.push(&p.ty);
            if let Some(cb) = &p.func {
                walk(&cb.params, out);
                out.extend(cb.result.as_ref());
            }
        }
    }
    let mut ws = Vec::new();
    walk(&f.sig, &mut ws);
    ws.extend(f.result.as_ref());
    arity(&ws)
}

fn method_of<'a>(
    name: &str,
    rest: &'a str,
    first: Option<&Wit>,
) -> Result<(&'a str, &'a str), Error> {
    let (res, m) = rest
        .rsplit_once('.')
        .ok_or_else(|| Error::World(format!("`{name}` names no method")))?;
    if first != Some(&Wit::Handle(res.to_owned())) {
        return Err(Error::World(format!(
            "`{name}` takes {first:?} first, where a method of `{res}` takes its `Res<{res}>`"
        )));
    }
    Ok((res, m))
}

pub(crate) struct TypeUse {
    base: String,
    full: String,
    count: usize,
}

pub(crate) fn add_type(
    types: &mut Vec<WorldType>,
    uses: &mut Vec<TypeUse>,
    name: &str,
    t: &Wit,
) -> Result<(), Error> {
    let (name, type_params) = match t {
        Wit::Enum(e, _) | Wit::Tagged(e, _) => match type_args(e) {
            Some((base, args)) if base == name || e == name => {
                if !args.iter().all(|a| is_type_param(a)) {
                    uses.push(TypeUse {
                        base: base.to_owned(),
                        full: e.clone(),
                        count: args.len(),
                    });
                    return Ok(());
                }
                (base, args)
            }
            None if e == name => (name, vec![]),
            _ => {
                return Err(Error::World(format!(
                    "`{name}` names a type that calls itself `{e}`: give both one name"
                )));
            }
        },
        _ => (name, (0..arity(&[t])).map(type_param).collect()),
    };
    let wt = WorldType {
        name: name.to_owned(),
        type_params,
        ty: t.clone(),
    };
    if let Some(p) = wt.unused_param() {
        return Err(Error::World(format!(
            "`{name}` does not use its type parameter `{p}`: a generic type uses every `Generic<N>` from 0 up"
        )));
    }
    match types.iter().find(|have| have.name == wt.name) {
        Some(have) if *have == wt => Ok(()),
        Some(_) => Err(Error::World(format!(
            "two different types are both named `{name}`: rename one with `#[tsw(name = \"...\")]`"
        ))),
        None => {
            types.push(wt);
            Ok(())
        }
    }
}

fn type_uses(types: &[WorldType], uses: &[TypeUse]) -> Result<(), Error> {
    for u in uses {
        let Some(t) = types
            .iter()
            .find(|t| t.name == u.base && !t.type_params.is_empty())
        else {
            return Err(Error::World(format!(
                "the host gives `{}`, but no `{}` with type parameters: name `{}` with `Generic` in its place too, so the world declares it once",
                u.full, u.base, u.base
            )));
        };
        if t.type_params.len() != u.count {
            return Err(Error::World(format!(
                "the host gives `{}`, and `{}` takes {} type arguments",
                u.full,
                u.base,
                t.type_params.len()
            )));
        }
    }
    Ok(())
}

fn handles_in(w: &Wit, func: Option<&WorldFunc>, out: &mut Vec<String>) {
    match w {
        Wit::Handle(n) => {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        Wit::List(t) | Wit::Option(t) => handles_in(t, None, out),
        Wit::Record(fs) => fs.iter().for_each(|(_, t)| handles_in(t, None, out)),
        Wit::Variant(cs) => cs.iter().for_each(|t| handles_in(t, None, out)),
        Wit::Tagged(_, cs) => cs
            .iter()
            .flat_map(|(_, fs)| fs)
            .for_each(|(_, t)| handles_in(t, None, out)),
        _ => {}
    }
    if let Some(f) = func {
        for p in &f.params {
            handles_in(&p.ty, p.func.as_deref(), out);
        }
        if let Some(r) = &f.result {
            handles_in(r, None, out);
        }
    }
}

fn resources(
    mut handles: Vec<String>,
    methods: &[(String, Vec<WorldFunc>)],
) -> Result<Vec<WorldResource>, Error> {
    handles.sort();
    let mut out: Vec<WorldResource> = vec![];
    let mut uses = vec![];
    for h in handles {
        if is_type_param(&h) {
            continue;
        }
        let ms = methods
            .iter()
            .find(|(r, _)| *r == h)
            .map_or_default(|(_, m)| m.clone());
        let r = match type_args(&h) {
            None => WorldResource {
                name: h,
                type_params: vec![],
                methods: ms,
            },
            Some((base, args)) if args.iter().all(|a| is_type_param(a)) => WorldResource {
                name: base.to_owned(),
                type_params: args,
                methods: ms,
            },
            Some((base, _)) => {
                uses.push((base.to_owned(), h.clone()));
                continue;
            }
        };
        if out.iter().any(|o| o.name == r.name) {
            return Err(Error::World(format!(
                "the host gives resource `{}` in two shapes",
                r.name
            )));
        }
        out.push(r);
    }
    for (base, full) in uses {
        if !out
            .iter()
            .any(|r| r.name == base && !r.type_params.is_empty())
        {
            return Err(Error::World(format!(
                "the host gives `{full}`, but no `{base}` with type parameters: register `{base}`'s methods for `{base}<Generic<0>>` too, so the world declares `{base}<T>`"
            )));
        }
    }
    Ok(out)
}
