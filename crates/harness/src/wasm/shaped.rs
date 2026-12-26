use std::sync::Arc;

use tsw::{Interface, Wit};
use wasmtime::{Caller, Linker, Module, Val as W, ValType};

use super::{Host, Kind, Pending, escaped, export_fn, modulo, not_thrown, zero};
use crate::canon::{self, InCaller, Read, Val};
use crate::clock;

type Out = wasmtime::Result<Option<Val>>;

const FIXED: [&str; 10] = [
    "point", "rows", "total", "half", "orZero", "many", "applyAt", "specOf", "echoRows", "snap",
];

const CONSOLE: &str = "console";
const TEMPORAL: &str = "Temporal";

const SCALAR_CELLS: [&str; 3] = ["i64", "f64", "boolean"];

fn cell_of(name: &str) -> Option<&str> {
    let rest = name
        .strip_prefix("cell<")
        .or_else(|| name.strip_prefix("[method]Cell<"))
        .or_else(|| name.strip_prefix("[resource-drop]Cell<"))?;
    let end = rest.rfind('>')?;
    Some(&rest[..end])
}

fn shaped(name: &str) -> bool {
    FIXED.contains(&name)
        || name == "loadRows"
        || name == "[result]loadRows"
        || cell_of(name).is_some_and(|t| !SCALAR_CELLS.contains(&t))
}

struct Called {
    name: String,
    params: Vec<Wit>,
    result: Option<Wit>,
}

impl Called {
    fn of(iface: &Interface, name: &str, qualified: &str) -> Option<Called> {
        let own = qualified.strip_prefix("[result]");
        let func = &iface.import(own.unwrap_or(qualified))?.func;
        let waits = own.is_none() && func.is_async;
        Some(Called {
            name: name.to_owned(),
            params: if own.is_some() {
                vec![]
            } else {
                func.param_types()
            },
            result: func.result.clone().filter(|_| !waits),
        })
    }
}

pub(super) fn link(
    l: &mut Linker<Host>,
    module: &Module,
    iface: &Arc<Interface>,
) -> wasmtime::Result<()> {
    for imp in module.imports() {
        let (space, name) = (imp.module(), imp.name());
        if space != CONSOLE && space != TEMPORAL && !shaped(name) {
            continue;
        }
        let qualified = match (space, name.split_once(']')) {
            ("host", _) => name.to_owned(),
            (_, Some((tag, bare))) if name.starts_with('[') => format!("{tag}]{space}.{bare}"),
            _ => format!("{space}.{name}"),
        };
        let called = Called::of(iface, name, &qualified);
        let (Some(item), Some(ft)) = (called, imp.ty().func().cloned()) else {
            continue;
        };
        if name != "loadRows" {
            let (p, r) = canon::import_types(&item.params, item.result.as_ref());
            let same = |a: &[ValType], b: Vec<ValType>| {
                a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| ValType::eq(x, y))
            };
            if !same(&p, ft.params().collect()) || !same(&r, ft.results().collect()) {
                return Err(wasmtime::Error::msg(format!(
                    "`{name}` is imported as {ft:?}, but its WIT type gives {p:?} -> {r:?}"
                )));
            }
        }
        let iface = Arc::clone(iface);
        let own_space = space.to_owned();
        l.func_new(space, name, ft, move |mut c, args, results| {
            let vals = canon::lift_args(&mut InCaller(&mut c), &item.params, args)?;
            if item.name == "loadRows" {
                let n = vals.first().map_or(0, Val::s64);
                results[0] = W::I32(c.data_mut().call(Pending::Rows(n)));
                return Ok(());
            }
            if own_space == CONSOLE {
                let text = vals.first().map_or("", Val::text);
                c.data_mut().said.push(format!("{}: {text}", item.name));
                return Ok(());
            }
            let out = if own_space == TEMPORAL {
                clock::answer(&item.name, &vals)
            } else {
                escaped(behave(&mut c, &iface, &item, vals), None)?
            };
            if let (Some(w), Some(v)) = (item.result.as_ref(), out) {
                canon::give_result(&mut InCaller(&mut c), Some(w), &v, args, results)?;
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
                    ("name".into(), Val::String(format!("r{i}{tail}"))),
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
            let id = r.field("id").map_or(0, Val::s64);
            let len = r
                .field("name")
                .map_or(0, |s| s.text().encode_utf16().count());
            let done = matches!(r.field("done"), Some(Val::Bool(true)));
            id.wrapping_add(i64::try_from(len).unwrap_or(0) + if done { 100 } else { 0 })
        })
        .fold(0, i64::wrapping_add)
}

fn handle(v: Option<&Val>) -> i32 {
    match v {
        Some(Val::Handle(h)) => h.cast_signed(),
        _ => 0,
    }
}

fn call_value(
    c: &mut Caller<'_, Host>,
    iface: &Interface,
    ft: &tsw::FuncType,
    h: i32,
    args: &[Val],
) -> Out {
    let name = tsw::call_export_name(ft);
    let item = iface
        .export(&name)
        .ok_or_else(|| wasmtime::Error::msg(format!("no exported `{name}` in the interface")))?
        .func
        .clone();
    let f = export_fn(c, &name)?;
    let mut a = vec![W::I32(h)];
    a.extend(canon::lower_args(
        &mut InCaller(c),
        &item.param_types()[1..],
        args,
    )?);
    let mut r: Vec<W> = f.ty(&*c).results().map(|t| zero(&t)).collect();
    f.call(&mut *c, &a, &mut r)?;
    not_thrown(c)?;
    canon::take_result(&mut InCaller(c), item.result.as_ref(), &r)
}

fn func_type(item: &Called) -> wasmtime::Result<&tsw::FuncType> {
    match item.params.first() {
        Some(tsw::Wit::Func(ft)) => Ok(ft),
        _ => Err(wasmtime::Error::msg(format!(
            "`{}` takes no function",
            item.name
        ))),
    }
}

fn point(x: i64, y: i64) -> Val {
    Val::Record(vec![("x".into(), Val::S64(x)), ("y".into(), Val::S64(y))])
}

fn spec_score(v: Option<&Val>) -> i64 {
    let Some(st) = v else {
        return 0;
    };
    let size = st.field("size").map_or(0, Val::s64);
    let code = st
        .field("code")
        .map_or(0, |s| s.text().encode_utf16().count());
    let urgent = matches!(st.field("urgent"), Some(Val::Bool(true)));
    let tag = match st.field("tag") {
        Some(Val::Option(Some(t))) => {
            i64::try_from(t.text().encode_utf16().count()).unwrap_or(0) * 100
        }
        _ => 7,
    };
    size + i64::try_from(code).unwrap_or(0) * 10 + if urgent { 1000 } else { 0 } + tag
}

fn behave(c: &mut Caller<'_, Host>, iface: &Interface, item: &Called, vals: Vec<Val>) -> Out {
    let name = item.name.as_str();
    let k = vals.first().map_or(0, Val::s64);
    Ok(Some(match name {
        "point" => point(k, modulo(i128::from(k), 1000) * 2),
        "rows" => rows(k),
        "total" => Val::S64(vals.first().map_or(0, total)),
        "half" => Val::Option((k % 2 == 0).then(|| Box::new(Val::S64(k / 2)))),
        "snap" => match vals.first() {
            Some(Val::F32(v)) => Val::F32(((f64::from(*v) * 4.0).floor() / 4.0) as f32),
            _ => Val::F32(0.0),
        },
        "orZero" => match vals.first() {
            Some(Val::Option(Some(v))) => (**v).clone(),
            _ => Val::S64(0),
        },
        "many" => Val::S64(
            vals.iter()
                .map(|r| r.field("id").map_or(0, Val::s64))
                .fold(0i64, i64::wrapping_add),
        ),
        "echoRows" => vals.into_iter().next().unwrap_or(Val::List(vec![])),
        "applyAt" => {
            let h = handle(vals.first());
            let f = func_type(item)?;
            let a = call_value(c, iface, f, h, &[point(3, 4)])?.map_or(0, |v| v.s64());
            let b = call_value(c, iface, f, h, &[point(-1, 9)])?.map_or(0, |v| v.s64());
            Val::S64(a ^ b)
        }
        "specOf" => {
            let h = handle(vals.first());
            let f = func_type(item)?;
            let mut sum = 0;
            for k in [1, 2] {
                sum += spec_score(call_value(c, iface, f, h, &[Val::S64(k)])?.as_ref());
            }
            Val::S64(sum)
        }
        "[result]loadRows" => c.data_mut().reply.take().unwrap_or(Val::List(vec![])),
        _ => return cell(c, name, vals),
    }))
}

fn cell(c: &mut Caller<'_, Host>, name: &str, vals: Vec<Val>) -> Out {
    let h = handle(vals.first());
    let host = c.data_mut();
    if name.starts_with("cell<") {
        let at = i64::try_from(host.anys.len())?;
        host.anys
            .push(vals.into_iter().next().unwrap_or(Val::S64(0)));
        return Ok(Some(Val::Handle(
            host.new_res(Kind::CellAny, at).cast_unsigned(),
        )));
    }
    if name.starts_with("[resource-drop]") {
        host.drop_res(Kind::CellAny, h);
        return Ok(None);
    }
    let at = usize::try_from(host.res(Kind::CellAny, h)).unwrap_or(0);
    if name.ends_with(".get") {
        return Ok(host.anys.get(at).cloned());
    }
    if let (Some(slot), Some(v)) = (host.anys.get_mut(at), vals.into_iter().nth(1)) {
        *slot = v;
    }
    Ok(None)
}
