use tsw::{
    Field, MapKind, Wit, World, WorldExport, WorldFunc, WorldResource, WorldType, camel, type_args,
};

use crate::collections::key_ok;
use crate::error::Error;
use crate::host::{Answer, Cx, Host, IntoAsyncFunc, IntoFunc, Registered, Resource};
use crate::val::{Args, Ret, Val, arity, is_type_param, type_param};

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
        self.host.add(n, f.into_registered());
        self
    }

    pub fn func_async<A, R>(&mut self, name: &str, f: impl IntoAsyncFunc<T, A, R>) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host.add(n, f.into_registered());
        self
    }

    pub fn func_dyn(
        &mut self,
        name: &str,
        params: Vec<Field>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    ) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host.add(n, Registered::of_vals(params, result, f));
        self
    }

    pub fn func_dyn_async(
        &mut self,
        name: &str,
        params: Vec<Field>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
        + Send
        + Sync
        + 'static,
    ) -> &mut Self {
        let n = format!("{}.{}", self.name, camel(name));
        self.host
            .add(n, Registered::of_vals_async(params, result, f));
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
        self.host.add(n, f.into_registered());
        self
    }

    pub fn method_async<A, R>(&mut self, name: &str, f: impl IntoAsyncFunc<T, A, R>) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host.add(n, f.into_registered());
        self
    }

    pub fn method_dyn(
        &mut self,
        name: &str,
        params: Vec<Field>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Option<Val>, Error> + Send + Sync + 'static,
    ) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host.add(n, Registered::of_vals(params, result, f));
        self
    }

    pub fn method_dyn_async(
        &mut self,
        name: &str,
        params: Vec<Field>,
        result: Option<Wit>,
        f: impl Fn(&mut Cx<'_, T>, Vec<Val>) -> Result<Answer<Option<Val>>, Error>
        + Send
        + Sync
        + 'static,
    ) -> &mut Self {
        let n = format!("[method]{}.{}", self.name, camel(name));
        self.host
            .add(n, Registered::of_vals_async(params, result, f));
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

    pub fn open_exports(&mut self) -> &mut Self {
        self.open_exports = true;
        self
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
            let named = match (n.strip_suffix('?'), &p.ty) {
                (None, ty) => Field::new(*n, ty.clone()),
                (Some(n), Wit::Option(t)) => Field::optional(n, (**t).clone()),
                (Some(n), ty) => {
                    let last = self.last.clone().unwrap_or_default();
                    self.misnamed.push(format!(
                        "`{last}` names a parameter `{n}?` that may be left out, and its type {} is not an `Option`",
                        World::default().ts_type(ty)
                    ));
                    return;
                }
            };
            *p = named;
        }
    }

    fn exported(&self) -> impl Iterator<Item = &Wit> {
        self.exports
            .iter()
            .flat_map(|e| e.params.iter().chain(&e.result))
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
            let fits = match &*t.opened() {
                Wit::Record(_) | Wit::Choice(_) | Wit::Form(_) | Wit::Union(_) => true,
                Wit::Enum(Some(e), _) | Wit::Tagged(Some(e), ..) => {
                    e == n || type_args(e).is_some_and(|(base, _)| base == n)
                }
                _ => false,
            };
            if !fits {
                return Err(Error::World(format!(
                    "`name_type` names `{n}` {t:?}, and only a record, a choice of numbers, a text type or a union of kinds, or an enum or a tagged union of that name, takes a name"
                )));
            }
            fits_world(t)?;
            add_type(&mut w.types, &mut uses, n, t)?;
        }
        for e in &self.exports {
            e.params.iter().try_for_each(fits_world)?;
            e.result.iter().try_for_each(result_fits)?;
        }
        let mut methods: Vec<(String, Vec<WorldFunc>)> = Vec::new();
        let mut handles = self.resources.clone();
        for name in names.iter().copied() {
            let f = &self.fns[name];
            for (n, t) in &f.named {
                add_type(&mut w.types, &mut uses, n, t)?;
            }
            for (i, p) in f.sig.iter().enumerate() {
                if f.unknown.get(i).copied().unwrap_or(false) {
                    return Err(Error::World(format!(
                        "`{name}` takes a function `{}` with no signature: a `GuestFn` of `Vec<Val>` or `Option<Val>` is known only at run time, so register `{name}` with `func_dyn` and give that function's parameters and result",
                        p.name
                    )));
                }
                fits_world(&p.ty)?;
                handles_in(&p.ty, &mut handles);
            }
            if let Some(r) = &f.result {
                result_fits(r)?;
                handles_in(r, &mut handles);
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
        names
            .iter()
            .map(|n| &self.fns[*n])
            .flat_map(|f| f.sig.iter().map(|p| &p.ty).chain(&f.result))
            .chain(self.exported())
            .try_for_each(|t| names_fit(&w, t))?;
        w.resources = resources(handles, &methods)?;
        w.exports.clone_from(&self.exports);
        w.open_exports = self.open_exports;
        Ok(w)
    }
}

fn fn_arity<T>(f: &Registered<T>) -> usize {
    let mut ws: Vec<&Wit> = f.sig.iter().map(|p| &p.ty).collect();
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
    let (name, type_params) = match &*t.opened() {
        Wit::Enum(Some(e), _) | Wit::Tagged(Some(e), ..) => match type_args(e) {
            Some((base, args)) if base == name || e == name => {
                if !args.iter().all(|a| is_type_param(a)) {
                    uses.push(TypeUse {
                        base: base.to_owned(),
                        full: e.clone(),
                        count: args.len(),
                    });
                    return Ok(());
                }
                (base.to_owned(), args)
            }
            None if e == name => (name.to_owned(), vec![]),
            _ => {
                return Err(Error::World(format!(
                    "`{name}` names a type that calls itself `{e}`: give both one name"
                )));
            }
        },
        _ => {
            let params = (0..arity(&[t])).map(type_param).collect();
            (name.to_owned(), params)
        }
    };
    let wt = WorldType {
        name,
        type_params,
        ty: t.clone(),
    };
    if let Some(p) = wt.unused_param() {
        return Err(Error::World(format!(
            "`{}` does not use its type parameter `{p}`: a generic type uses every `Generic<N>` from 0 up",
            wt.name
        )));
    }
    match types.iter().find(|have| have.name == wt.name) {
        Some(have) if *have == wt => Ok(()),
        Some(_) => Err(Error::World(format!(
            "two different types are both named `{}`: rename one with `#[tsw(name = \"...\")]`",
            wt.name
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

fn handles_in(w: &Wit, out: &mut Vec<String>) {
    if let Wit::Handle(n) = w
        && !out.contains(n)
    {
        out.push(n.clone());
    }
    for t in w.parts() {
        handles_in(t, out);
    }
}

fn record_key(k: &Wit) -> bool {
    match k {
        Wit::Choice(c) => c.base() == Wit::S64,
        k => matches!(k, Wit::String | Wit::Enum(..) | Wit::Form(_)),
    }
}

fn result_fits(w: &Wit) -> Result<(), Error> {
    match w {
        Wit::Never => Ok(()),
        w => fits_world(w),
    }
}

fn holds_never(w: &Wit) -> bool {
    match w {
        Wit::Never => true,
        Wit::Func(f) => {
            let result = f.result.as_ref().filter(|r| **r != Wit::Never);
            f.params.iter().any(|p| holds_never(&p.ty)) || result.is_some_and(holds_never)
        }
        w => w.parts().into_iter().any(holds_never),
    }
}

fn fits_world(w: &Wit) -> Result<(), Error> {
    if holds_never(w) {
        return Err(Error::World(format!(
            "the host gives `{}`: `never` is only what a function gives, since no value has it",
            World::default().ts_type(w)
        )));
    }
    match w.unclear_union() {
        Some(kinds) => Err(Error::World(format!(
            "the host gives `{}`, and a program tells the kinds of a union apart only when each is another kind: text, a number, a boolean, a list, an object, or an object with a field that the others lack",
            World::default().ts_type(&Wit::Union(kinds.clone()))
        ))),
        None => keys_fit(w),
    }
}

fn names_fit(w: &World, t: &Wit) -> Result<(), Error> {
    if w.lacks_name(t) {
        return Err(Error::World(format!(
            "the host gives `{}`, which holds itself: a program writes such a type only with a named object type between, so name the record with `name_type`, or put the union in a record that has a name",
            w.ts_type(t)
        )));
    }
    Ok(())
}

fn keys_fit(w: &Wit) -> Result<(), Error> {
    let why = match w {
        Wit::Map(MapKind::Record | MapKind::Partial, k, _) if !record_key(k) => {
            "a key of a `Record` is text, one of a string union, a text type or one of a union of whole numbers"
        }
        Wit::Map(_, k, _) | Wit::Set(k) if !key_ok(k) => {
            "a key of a `Map` and a value of a `Set` is a number, a boolean, text or one of a string union, or one of these or `null`"
        }
        _ => return w.parts().into_iter().try_for_each(keys_fit),
    };
    Err(Error::World(format!(
        "the host gives `{}`: {why}",
        World::default().ts_type(w)
    )))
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
