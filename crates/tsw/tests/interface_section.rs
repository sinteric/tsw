use tsw::{DateKind, Field, FuncType, Interface, Item, Kinds, MapKind, Wit, WorldType};
use wasm_encoder::{CustomSection, Encode, Section};

const SRC: &str = r#"
type Point = { x: i64; y: f64 };
type Color = "red" | "green" | "blue";
declare class Counter {
  bump(n: i64): i64;
}
declare function load(k: i64): Promise<string>;
declare function make(): Counter;
declare function pick(c: Color, p: Point, xs: i64[], o: string | null): boolean;
export function total(ps: Point[]): f64 {
  let t = 0.0;
  for (const p of ps) {
    t += p.y;
  }
  return t;
}
export async function fetch(k: i64): Promise<string> {
  return await load(k);
}
export function useAll(c: Color, n: i64, flag: boolean): i64 {
  const ctr = make();
  if (pick(c, { x: n, y: 1.5 }, [n], null) && flag) {
    return ctr.bump(n);
  }
  return 0;
}
"#;

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn named(ws: Vec<Wit>) -> Vec<Field> {
    let name = |(i, w)| Field::new(format!("arg{i}"), w);
    ws.into_iter().enumerate().map(name).collect()
}

fn trees() -> Vec<Wit> {
    let list = |w| Wit::List(Box::new(w));
    let leaf = Wit::Record(vec![Field::new("up", Wit::Option(Box::new(Wit::Node(0))))]);
    let part = Wit::Record(vec![
        Field::new("leaf", Wit::Node(0)),
        Field::new("blocks", list(Wit::Node(2))),
    ]);
    let block = Wit::Union(Kinds::new([Wit::String, Wit::Node(1)]));
    Wit::close_all(&[leaf, part, block]).expect("whole types")
}

fn every_wit() -> Interface {
    let rec = Wit::Record(vec![
        Field::new("a", Wit::S32),
        Field::optional("b", Wit::List(Box::new(Wit::U32))),
    ]);
    let map = |kind| Wit::Map(kind, Box::new(Wit::S64), Box::new(rec.clone()));
    Interface {
        imports: vec![Item {
            name: "[method]Counter.bump".to_owned(),
            func: FuncType {
                params: named(vec![
                    Wit::Handle("Counter".to_owned()),
                    Wit::F32,
                    Wit::Option(Box::new(rec.clone())),
                    Wit::Func(Box::new(FuncType {
                        params: vec![Field::new("row", rec.clone()), Field::new("at", Wit::U8)],
                        result: Some(Wit::String),
                        is_async: true,
                    })),
                    Wit::Func(Box::new(FuncType::new(vec![], None, false))),
                    Wit::Func(Box::new(FuncType::new(vec![], Some(Wit::Never), true))),
                    Wit::Tuple(vec![Wit::S64, Wit::Set(Box::new(Wit::String))]),
                    map(MapKind::Map),
                    map(MapKind::Record),
                    map(MapKind::Partial),
                    Wit::Tuple(DateKind::ALL.map(Wit::Date).to_vec()),
                    Wit::Union(Kinds::new([Wit::F64, Wit::String, rec.clone()])),
                    trees()[0].clone(),
                    trees()[1].clone(),
                    Wit::Option(Box::new(trees()[2].clone())),
                ]),
                result: None,
                is_async: true,
            },
            hosts: vec![],
        }],
        exports: vec![
            Item {
                name: "go".to_owned(),
                func: FuncType::new(
                    vec![
                        Wit::Enum(
                            Some("Color".to_owned()),
                            vec!["red".to_owned(), "blue".to_owned()],
                        ),
                        Wit::Tagged(
                            Some("Pick".to_owned()),
                            tsw::Tag::default(),
                            vec![
                                ("none".to_owned(), vec![]),
                                (
                                    "row".to_owned(),
                                    vec![Field::new("id", Wit::S64), Field::new("at", rec)],
                                ),
                            ],
                        ),
                        Wit::Tagged(
                            Some("Reply".to_owned()),
                            tsw::Tag::flag("ok"),
                            vec![
                                ("true".to_owned(), vec![Field::new("n", Wit::S64)]),
                                ("false".to_owned(), vec![]),
                            ],
                        ),
                        Wit::Enum(None, vec!["up".to_owned(), "down".to_owned()]),
                        Wit::Tagged(
                            None,
                            tsw::Tag::default(),
                            vec![("a".to_owned(), vec![Field::optional("n", Wit::S64)])],
                        ),
                        Wit::Decimal,
                        Wit::Places,
                    ],
                    Some(Wit::F64),
                    false,
                ),
                hosts: vec!["[method]Counter.bump".to_owned()],
            },
            Item {
                name: "n".to_owned(),
                func: FuncType::new(vec![], Some(Wit::S64), false),
                hosts: vec![],
            },
        ],
        types: vec![WorldType {
            name: "Pair".to_owned(),
            type_params: vec!["T".to_owned()],
            ty: Wit::Record(vec![
                Field::new("a", Wit::Handle("T".to_owned())),
                Field::new("b", Wit::S64),
            ]),
        }],
    }
}

fn without_section(wasm: &[u8]) -> Vec<u8> {
    let mut bare = wasm[..8].to_vec();
    for p in wasmparser::Parser::new(0).parse_all(wasm) {
        let p = p.expect("parse");
        if let wasmparser::Payload::CustomSection(c) = &p
            && c.name() == "tsw.interface"
        {
            continue;
        }
        if let Some((id, r)) = p.as_section() {
            let s = usize::try_from(r.start).expect("start");
            let e = usize::try_from(r.end).expect("end");
            bare.push(id);
            u32::try_from(e - s)
                .expect("section size")
                .encode(&mut bare);
            bare.extend_from_slice(&wasm[s..e]);
        }
    }
    bare
}

fn with_section(wasm: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = without_section(wasm);
    CustomSection {
        name: "tsw.interface".into(),
        data: data.into(),
    }
    .append_to(&mut out);
    out
}

fn section_data(wasm: &[u8]) -> Vec<u8> {
    for p in wasmparser::Parser::new(0).parse_all(wasm) {
        if let Ok(wasmparser::Payload::CustomSection(c)) = p
            && c.name() == "tsw.interface"
        {
            return c.data().to_vec();
        }
    }
    panic!("no tsw.interface section")
}

#[test]
fn the_compiler_writes_the_interface_into_the_module() {
    let out = build(SRC);
    assert_eq!(
        tsw::read_interface(&out.wasm).as_ref(),
        Some(&out.interface),
        "the section holds Output::interface"
    );
    for name in ["total", "fetch", "useAll"] {
        assert!(out.interface.export(name).is_some(), "export {name}");
    }
    for name in ["load", "make", "pick", "[method]Counter.bump"] {
        assert!(out.interface.import(name).is_some(), "import {name}");
    }
}

#[test]
fn stripping_the_sites_keeps_the_interface() {
    let out = build(SRC);
    let bare = tsw::strip_sites(&out.wasm);
    assert!(tsw::trap_sites(&bare).is_empty(), "the sites are gone");
    assert_eq!(
        tsw::read_interface(&bare).as_ref(),
        Some(&out.interface),
        "the interface stays"
    );
    assert_eq!(
        tsw::abi_version(&bare),
        Some(tsw::ABI_VERSION),
        "the version stays"
    );
}

#[test]
fn every_wit_type_reads_back_as_written() {
    let out = build("export function n(): i64 { return 1; }");
    let iface = every_wit();
    let wasm = tsw::write_interface(&out.wasm, &iface);
    let read = tsw::read_interface(&wasm).expect("reads");
    assert_eq!(
        format!("{read:?}"),
        format!("{iface:?}"),
        "the same interface, its parameter names too"
    );
    let again = tsw::write_interface(&wasm, &out.interface);
    assert_eq!(
        tsw::read_interface(&again).as_ref(),
        Some(&out.interface),
        "writing replaces the section"
    );
    assert_eq!(
        tsw::trap_sites(&again),
        out.sites,
        "writing keeps the other sections"
    );
}

#[test]
fn a_broken_section_reads_as_none() {
    let out = build("export function n(): i64 { return 1; }");
    let good = section_data(&tsw::write_interface(&out.wasm, &every_wit()));
    let mut cut = good.clone();
    cut.pop();
    let mut extra = good.clone();
    extra.push(0);
    let mut later = good.clone();
    later[0] = u8::try_from(tsw::INTERFACE_FORMAT + 1).expect("format");
    let format = u8::try_from(tsw::INTERFACE_FORMAT).expect("format");
    let mut huge = vec![format];
    u32::MAX.encode(&mut huge);
    let nested = |n: usize| {
        let mut d = vec![format, 1];
        "f".encode(&mut d);
        d.push(1);
        "xs".encode(&mut d);
        d.push(0);
        d.extend(std::iter::repeat_n(7, n));
        d.extend([0, 0, 0, 0, 0, 0]);
        d
    };
    let deep = nested(10_000);
    let taking = |types: &[Vec<u8>]| {
        let mut d = vec![format, 1];
        "f".encode(&mut d);
        types.len().encode(&mut d);
        for t in types {
            "x".encode(&mut d);
            d.push(0);
            d.extend(t);
        }
        d.extend([0, 0, 0, 0, 0]);
        d
    };
    let own = |k: u8, more: &[u8]| {
        let mut w = vec![30, k, 1, 22, 1 + u8::from(!more.is_empty()) * 2, 7, 31, 0];
        w.extend(more);
        w.push(0);
        w
    };
    let doubled = |n: u8| -> Vec<Vec<u8>> {
        let later = (1..n).map(|k| own(k, &[30, k - 1, 0, 30, k - 1, 0]));
        std::iter::once(own(0, &[])).chain(later).collect()
    };
    for (what, types) in [
        ("a tree", vec![own(0, &[])]),
        ("trees that hold a few others", doubled(10)),
    ] {
        let read = tsw::read_interface(&with_section(&out.wasm, &taking(&types)));
        assert!(read.is_some(), "{what}");
    }
    for (what, data) in [
        ("cut short", cut),
        ("a byte after the end", extra),
        ("a later format", later),
        ("a count past the data", huge),
        ("lists nested past the limit", deep),
        ("no bytes", vec![]),
        ("a type of a tree outside it", taking(&[vec![31, 0]])),
        ("a parameter that nothing holds", taking(&[vec![32]])),
        ("a tree that was never written", taking(&[vec![30, 1, 0]])),
        (
            "a tree past its last type",
            taking(&[vec![30, 0, 1, 22, 1, 7, 31, 0, 1]]),
        ),
        (
            "a type past the tree's last",
            taking(&[vec![30, 0, 1, 22, 1, 7, 31, 1, 0]]),
        ),
        (
            "a tree of no object",
            taking(&[vec![30, 0, 1, 7, 31, 0, 0]]),
        ),
        ("trees that double what they hold", taking(&doubled(60))),
    ] {
        let wasm = with_section(&out.wasm, &data);
        assert_eq!(tsw::read_interface(&wasm), None, "{what}");
    }
    let mut marked = nested(1);
    marked[8] = 1;
    let wasm = with_section(&out.wasm, &marked);
    assert_eq!(
        tsw::read_interface(&wasm),
        None,
        "a list that may be left out"
    );
    let shallow = tsw::read_interface(&with_section(&out.wasm, &nested(10)));
    assert!(shallow.is_some(), "lists nested within the limit read");
    let wasm = with_section(&out.wasm, &good);
    assert_eq!(
        tsw::read_interface(&wasm),
        Some(every_wit()),
        "the helper keeps a good section"
    );
}

#[test]
fn a_module_without_the_section_reads_as_none() {
    let out = build("export function n(): i64 { return 1; }");
    let bare = without_section(&out.wasm);
    assert_eq!(tsw::read_interface(&bare), None, "no section");
    assert_eq!(tsw::read_interface(b"not wasm"), None, "not a module");
}
