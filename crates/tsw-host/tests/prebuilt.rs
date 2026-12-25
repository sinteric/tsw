use tsw::Wit;
use tsw_host::{Cx, Engine, Error, Host, Record};

const SRC: &str = r#"
type Pair = { a: i64; b: i64 };
declare function g(p: Pair): i64;
declare function len(s: string): i64;
export function f(n: i64): i64 {
  return g({ a: n, b: 2 }) + len("abc");
}
"#;

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Pair {
    a: i64,
    b: i64,
}

#[derive(Record, Debug, PartialEq, Clone, Copy)]
struct Other {
    x: i64,
    y: i64,
}

fn build() -> tsw::Output {
    tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn host(e: Engine) -> Host<()> {
    let mut h = Host::<()>::new(e);
    h.func("g", |_: &mut Cx<'_, ()>, p: Pair| -> Result<i64, Error> {
        Ok(p.a * p.b)
    });
    h.func(
        "len",
        |_: &mut Cx<'_, ()>, s: String| -> Result<i64, Error> {
            i64::try_from(s.len()).map_err(|_| Error::host("too long"))
        },
    );
    h
}

fn link_error(r: Result<tsw_host::Program<()>, Error>) -> String {
    match r {
        Err(Error::Link(m)) => m,
        Err(e) => panic!("expected a link error, got {e}"),
        Ok(_) => panic!("expected a link error, got a program"),
    }
}

#[test]
fn a_prebuilt_module_runs_from_its_bytes_alone() {
    let out = build();
    let full = out.wasm.clone();
    let bare = tsw::strip_sites(&out.wasm);
    drop(out);
    for e in Engine::ALL {
        for (what, wasm) in [("full", &full), ("stripped", &bare)] {
            let mut p = host(*e)
                .instantiate_wasm(wasm, ())
                .unwrap_or_else(|err| panic!("{e:?} {what}: {err}"));
            let r: i64 = p
                .call("f", (5i64,))
                .unwrap_or_else(|err| panic!("{e:?} {what}: {err}"));
            assert_eq!(r, 13, "{e:?} {what}");
        }
    }
}

#[test]
fn a_record_with_the_same_layout_and_other_fields_is_refused() {
    let out = build();
    for e in Engine::ALL {
        let mut h = host(*e);
        h.func("g", |_: &mut Cx<'_, ()>, p: Other| -> Result<i64, Error> {
            Ok(p.x * p.y)
        });
        let m = link_error(h.instantiate_wasm(&out.wasm, ()));
        assert!(m.contains("`g`"), "{e:?}: {m}");
    }
}

#[test]
fn a_section_that_names_another_type_than_the_host_gives_is_refused() {
    let out = build();
    let mut iface = out.interface.clone();
    let len = iface
        .imports
        .iter_mut()
        .find(|i| i.name == "len")
        .expect("len");
    assert_eq!(
        len.func.param_types(),
        vec![Wit::String],
        "len takes a string"
    );
    len.func.params[0].ty = Wit::List(Box::new(Wit::S64));
    let wasm = tsw::write_interface(&out.wasm, &iface);
    for e in Engine::ALL {
        let m = link_error(host(*e).instantiate_wasm(&wasm, ()));
        assert!(m.contains("`len`"), "{e:?}: {m}");
        let mut h = host(*e);
        h.func(
            "len",
            |_: &mut Cx<'_, ()>, xs: Vec<i64>| -> Result<i64, Error> {
                i64::try_from(xs.len()).map_err(|_| Error::host("too long"))
            },
        );
        assert!(
            h.instantiate_wasm(&wasm, ()).is_ok(),
            "{e:?}: the flat signature is the same, so a host that agrees links"
        );
    }
}

#[test]
fn a_module_without_a_readable_interface_is_refused() {
    let out = build();
    let mut wasm = tsw::write_interface(&out.wasm, &out.interface);
    let at = wasm.len() - 1;
    wasm[at] ^= 0xff;
    for e in Engine::ALL {
        let m = link_error(host(*e).instantiate_wasm(&wasm, ()));
        assert!(m.contains("tsw.interface"), "{e:?}: {m}");
    }
}
