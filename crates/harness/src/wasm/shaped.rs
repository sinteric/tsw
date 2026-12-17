use std::sync::Arc;

use tsw::{Interface, Item};
use wasmtime::{Caller, Linker, Module, Val as W, ValType};

use super::{Host, Kind, Pending, fns_of, kept_fn, modulo, zero};
use tsw_host::canon::{self, Flat, Val};

use crate::guest::{InCaller, from_wasmtime, to_wasmtime, val_type};

type Out = wasmtime::Result<Option<Val>>;

const FIXED: [&str; 9] = [
    "point", "rows", "total", "half", "orZero", "many", "paintAt", "styleOf", "echoRows",
];

const SCALAR_SIGNALS: [&str; 3] = ["i64", "f64", "boolean"];

fn signal_of(name: &str) -> Option<&str> {
    let rest = name
        .strip_prefix("signal<")
        .or_else(|| name.strip_prefix("[method]Signal<"))
        .or_else(|| name.strip_prefix("[resource-drop]Signal<"))?;
    let end = rest.rfind('>')?;
    Some(&rest[..end])
}

fn shaped(name: &str) -> bool {
    FIXED.contains(&name)
        || name == "loadRows"
        || name == "[result]loadRows"
        || signal_of(name).is_some_and(|t| !SCALAR_SIGNALS.contains(&t))
}

pub(super) fn link(
    l: &mut Linker<Host>,
    module: &Module,
    iface: &Arc<Interface>,
) -> wasmtime::Result<()> {
    for imp in module.imports() {
        let name = imp.name();
        if imp.module() != "host" || !shaped(name) {
            continue;
        }
        let (Some(item), Some(ft)) = (iface.import(name), imp.ty().func().cloned()) else {
            continue;
        };
        if name != "loadRows" {
            let (p, r) = canon::import_types(&item.params, item.result.as_ref());
            let (p, r): (Vec<ValType>, Vec<ValType>) = (
                p.into_iter().map(val_type).collect(),
                r.into_iter().map(val_type).collect(),
            );
            let same = |a: &[ValType], b: Vec<ValType>| {
                a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| ValType::eq(x, y))
            };
            if !same(&p, ft.params().collect()) || !same(&r, ft.results().collect()) {
                return Err(wasmtime::Error::msg(format!(
                    "`{name}` is imported as {ft:?}, but its WIT type gives {p:?} -> {r:?}"
                )));
            }
        }
        let item = item.clone();
        let iface = Arc::clone(iface);
        l.func_new("host", name, ft, move |mut c, args, results| {
            let flat = from_wasmtime(args)?;
            let vals = canon::lift_args(&mut InCaller(&mut c), &item.params, &flat)?;
            if item.name == "loadRows" {
                let n = vals.first().and_then(Val::s64).unwrap_or(0);
                results[0] = W::I32(c.data_mut().call(Pending::Rows(n)));
                return Ok(());
            }
            let out = behave(&mut c, &iface, &item, vals)?;
            if let (Some(w), Some(v)) = (item.result.as_ref(), out) {
                let v = canon::fit(w, v)?;
                let (_, r) = canon::import_types(&item.params, item.result.as_ref());
                let mut out: Vec<Flat> = r.into_iter().map(Flat::zero).collect();
                canon::give_result(&mut InCaller(&mut c), Some(w), &v, &flat, &mut out)?;
                for (r, x) in results.iter_mut().zip(to_wasmtime(&out)) {
                    *r = x;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

pub(super) fn rows(n: i64) -> Val {
    Val::List(
        (0..n.rem_euclid(6))
            .map(|i| {
                let tail = if i % 2 == 1 { "가" } else { "" };
                Val::Record(vec![
                    ("id".into(), Val::S64(i * 10 + 1)),
                    ("name".into(), Val::Str(format!("r{i}{tail}"))),
                    ("done".into(), Val::Bool(i % 2 == 0)),
                ])
            })
            .collect(),
    )
}

fn total(rs: &Val) -> i64 {
    let Val::List(xs) = rs else {
        return 0;
    };
    xs.iter()
        .map(|r| {
            let id = r.field("id").and_then(Val::s64).unwrap_or(0);
            let len = r
                .field("name")
                .map_or(0, |s| s.text().unwrap_or_default().encode_utf16().count());
            let done = matches!(r.field("done"), Some(Val::Bool(true)));
            id.wrapping_add(i64::try_from(len).unwrap_or(0) + if done { 100 } else { 0 })
        })
        .fold(0, i64::wrapping_add)
}

fn handle(v: Option<&Val>) -> i32 {
    match v {
        Some(Val::Handle(h)) => *h,
        _ => 0,
    }
}

fn call_kept(c: &mut Caller<'_, Host>, iface: &Interface, name: &str, h: i32, args: &[Val]) -> Out {
    let item = iface
        .export(name)
        .ok_or_else(|| wasmtime::Error::msg(format!("no exported `{name}` in the interface")))?
        .clone();
    let f = kept_fn(c, name)?;
    let fns = fns_of(c)?;
    let mut a = vec![W::I32(fns), W::I32(h)];
    a.extend(to_wasmtime(&canon::lower_args(
        &mut InCaller(c),
        &item.params,
        args,
    )?));
    let mut r: Vec<W> = f.ty(&*c).results().map(|t| zero(&t)).collect();
    f.call(&mut *c, &a, &mut r)?;
    canon::take_result(&mut InCaller(c), item.result.as_ref(), &from_wasmtime(&r)?)
}

fn point(x: i64, y: i64) -> Val {
    Val::Record(vec![("x".into(), Val::S64(x)), ("y".into(), Val::S64(y))])
}

fn style_score(v: Option<&Val>) -> i64 {
    let Some(st) = v else {
        return 0;
    };
    let size = st.field("size").and_then(Val::s64).unwrap_or(0);
    let color = st
        .field("color")
        .map_or(0, |s| s.text().unwrap_or_default().encode_utf16().count());
    let bold = matches!(st.field("bold"), Some(Val::Bool(true)));
    let tag = match st.field("tag") {
        Some(Val::Opt(Some(t))) => {
            i64::try_from(t.text().unwrap_or_default().encode_utf16().count()).unwrap_or(0) * 100
        }
        _ => 7,
    };
    size + i64::try_from(color).unwrap_or(0) * 10 + if bold { 1000 } else { 0 } + tag
}

fn behave(c: &mut Caller<'_, Host>, iface: &Interface, item: &Item, vals: Vec<Val>) -> Out {
    let name = item.name.as_str();
    let k = vals.first().and_then(Val::s64).unwrap_or(0);
    Ok(Some(match name {
        "point" => point(k, modulo(i128::from(k), 1000) * 2),
        "rows" => rows(k),
        "total" => Val::S64(vals.first().map_or(0, total)),
        "half" => Val::Opt((k % 2 == 0).then(|| Box::new(Val::S64(k / 2)))),
        "orZero" => match vals.first() {
            Some(Val::Opt(Some(v))) => (**v).clone(),
            _ => Val::S64(0),
        },
        "many" => Val::S64(
            vals.iter()
                .map(|r| r.field("id").and_then(Val::s64).unwrap_or(0))
                .fold(0i64, i64::wrapping_add),
        ),
        "echoRows" => vals.into_iter().next().unwrap_or(Val::List(vec![])),
        "paintAt" => {
            let h = handle(vals.first());
            let f = "[fn]paintAt.f";
            let a = call_kept(c, iface, f, h, &[point(3, 4)])?
                .and_then(|v| v.s64())
                .unwrap_or(0);
            let b = call_kept(c, iface, f, h, &[point(-1, 9)])?
                .and_then(|v| v.s64())
                .unwrap_or(0);
            Val::S64(a ^ b)
        }
        "styleOf" => {
            let h = handle(vals.first());
            let mut sum = 0;
            for k in [1, 2] {
                sum +=
                    style_score(call_kept(c, iface, "[fn]styleOf.f", h, &[Val::S64(k)])?.as_ref());
            }
            Val::S64(sum)
        }
        "[result]loadRows" => c.data_mut().reply.take().unwrap_or(Val::List(vec![])),
        _ => return signal(c, name, vals),
    }))
}

fn signal(c: &mut Caller<'_, Host>, name: &str, vals: Vec<Val>) -> Out {
    let h = handle(vals.first());
    let host = c.data_mut();
    if name.starts_with("signal<") {
        let at = i64::try_from(host.anys.len())?;
        host.anys
            .push(vals.into_iter().next().unwrap_or(Val::S64(0)));
        return Ok(Some(Val::Handle(host.new_res(Kind::SignalAny, at))));
    }
    if name.starts_with("[resource-drop]") {
        host.drop_res(Kind::SignalAny, h);
        return Ok(None);
    }
    let at = usize::try_from(host.res(Kind::SignalAny, h)).unwrap_or(0);
    if name.ends_with(".get") {
        return Ok(host.anys.get(at).cloned());
    }
    if let (Some(slot), Some(v)) = (host.anys.get_mut(at), vals.into_iter().nth(1)) {
        *slot = v;
    }
    Ok(None)
}
