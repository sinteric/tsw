use std::collections::BTreeMap;

use tsw::TrapKind;
use tsw_host::{
    Answer, Choices, Cx, Dict, Engine, Error, Field, GuestFn, Host, Kept, MapKind, PartialDict,
    Program, Run, Stop, Val, Wit,
};

const SRC: &str = r#"
type Level = 1 | 2 | 3;
type Names = Record<Level, string>;
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
declare function renamed(names: Names, only: Partial<Names>): Names;

const NAMES: Names = { 1: "low", 2: "mid", 3: "high" };

class Trail<T> implements Named {
  readonly name: string;
  #first: T[] = [];
  #rest: T[] = [];
  constructor(name: string) {
    this.name = name;
  }
  add(x: T): this {
    (this.#first.length < 2 ? this.#first : this.#rest).push(x);
    return this;
  }
  *[Symbol.iterator](): Generator<T> {
    yield* this.#first;
    for (const x of this.#rest) {
      yield x;
    }
  }
}
type Named = { readonly name: string };

export function sent(text: string): string {
  return encodeURIComponent(text);
}
export function read(text: string): string {
  return decodeURIComponent(text);
}
export function based(text: string, base: i64): i64 | null {
  return parseI64(text, base);
}

export function swapped(names: Names, at: Level): Names {
  return renamed({ ...names, [at]: NAMES[at] }, { [at]: names[at] });
}
export function some(names: Partial<Names>): string {
  return Object.entries(names).map(([k, v]) => `${k}=${v}`).join();
}

export function arm(n: i64): void {
  const parts: string[] = [];
  const seen: Record<Level, i64> = { 1: n, 2: 0, 3: 0 };
  for (let i = 0; i < n; i++) {
    parts.push(encodeURIComponent(`${i}/`));
  }
  later((k) => {
    const trail = new Trail<string>("t");
    for (const part of parts) {
      trail.add(part);
    }
    trail.add(`k${k}`);
    const at = k > 2 ? 3 : 1;
    const now = { ...seen, [at]: seen[at] + k };
    return `${trail.name} ${[...trail].join()} ${Object.values(now).join()} ${NAMES[at]}`;
  });
}

export async function across(n: i64): Promise<string> {
  const trail = new Trail<i64>("a").add(1).add(2).add(3);
  const all: Record<Level, i64[]> = { 1: [], 2: [], 3: [] };
  let at: Level = 1;
  for (const x of trail) {
    all[at].push(await ask(x * n));
    at = at === 1 ? 2 : 3;
  }
  return JSON.stringify(all);
}

export function spin(n: i64): i64 {
  let sum = 0;
  const count: Record<Level, i64> = { 1: 0, 2: 0, 3: 0 };
  for (let i = 0; i < n; i++) {
    const trail = new Trail<i64>("s").add(i).add(1).add(2);
    for (const x of trail) {
      if (x === 2) {
        break;
      }
      sum += x > 0 ? 1 : 0;
    }
    const by: Partial<Names> = { [i % 2 === 0 ? 1 : 3]: encodeURIComponent(`${i} `) };
    count[by[1] == null ? 3 : 1] += 1;
    sum += decodeURIComponent(by[1] ?? "%41").length;
  }
  return sum - count[2];
}
"#;

type Later = Vec<Kept<(i64,), String>>;
type Names = Dict<BTreeMap<i64, String>>;

fn names<const N: usize>(of: [(i64, &str); N]) -> BTreeMap<i64, String> {
    of.into_iter().map(|(k, v)| (k, v.to_owned())).collect()
}

fn program(e: Engine, src: &str) -> Program<Later> {
    let out = tsw::compile(src).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.max_memory(4 << 20);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(i64,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func(
        "renamed",
        |_: &mut Cx<'_, Later>,
         all: Names,
         only: PartialDict<BTreeMap<i64, String>>|
         -> Result<Names, Error> {
            let mut all = all.0;
            all.extend(only.0.into_iter().map(|(k, v)| (k % 3 + 1, v)));
            Ok(Dict(all))
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![])
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn text_for_an_address_goes_out_and_comes_back() {
    for e in Engine::ALL {
        let mut p = program(*e, SRC);
        for (text, sent) in [
            ("a b&c=가", "a%20b%26c%3D%EA%B0%80"),
            ("", ""),
            ("-_.!~*'()", "-_.!~*'()"),
            ("😀\0", "%F0%9F%98%80%00"),
        ] {
            let got: String = p.call("sent", (text.to_owned(),)).expect("sent");
            assert_eq!(got, sent, "{e:?}");
            let got: String = p.call("read", (sent.to_owned(),)).expect("read");
            assert_eq!(got, text, "{e:?}");
        }
        for broken in ["%", "%4", "a%zz", "%EA%B0", "%FF", "%ED%A0%80", "%C0%80"] {
            let Err(Error::Thrown(t)) = p.call::<_, String>("read", (broken.to_owned(),)) else {
                panic!("{e:?}: {broken} is not text for an address");
            };
            assert_eq!((&*t.name, &*t.message), ("URIError", "URI malformed"));
            let at = t.site.as_ref().expect("a place");
            let at = &SRC[at.start..at.end];
            assert_eq!(at, "decodeURIComponent(text)", "{e:?}");
        }
    }
}

#[test]
fn a_number_is_read_in_every_base() {
    for e in Engine::ALL {
        let mut p = program(*e, SRC);
        let mut read =
            |text: &str, base: i64| p.call::<_, Option<i64>>("based", (text.to_owned(), base));
        for base in 2..=36_u32 {
            for text in [
                "0",
                "1",
                "-1",
                "+1",
                "10",
                "z",
                "Z",
                "9",
                "",
                "-",
                " 1",
                "1 ",
                "0x1",
                "1_0",
                "가",
                "7fffffffffffffff",
                "8000000000000000",
                "-8000000000000000",
                "-8000000000000001",
                "1y2p0ij32e8e7",
                "1y2p0ij32e8e8",
                "-1y2p0ij32e8e8",
                "-1y2p0ij32e8e9",
                "9223372036854775807",
                "9223372036854775808",
                "-9223372036854775808",
            ] {
                let got = read(text, i64::from(base)).expect("reads");
                assert_eq!(
                    got,
                    i64::from_str_radix(text, base).ok(),
                    "{e:?} {text} {base}"
                );
            }
        }
        for base in [-1, 0, 1, 37, i64::MAX] {
            let Err(Error::Trap(t)) = read("1", base) else {
                panic!("{e:?}: {base} is no base");
            };
            assert_eq!(t.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
            assert!(t.site.is_some(), "{e:?}");
        }
    }
}

#[test]
fn a_record_with_number_keys_crosses() {
    let all = || Dict(names([(1, "a"), (2, "b"), (3, "c")]));
    for e in Engine::ALL {
        let mut p = program(*e, SRC);
        for (at, want) in [
            (1_i64, [(1, "low"), (2, "a"), (3, "c")]),
            (2, [(1, "a"), (2, "mid"), (3, "b")]),
            (3, [(1, "c"), (2, "b"), (3, "high")]),
        ] {
            let got: Names = p.call("swapped", (all(), at)).expect("swapped");
            assert_eq!(got.0, names(want), "{e:?}");
        }
        for (some, want) in [
            (names([]), ""),
            (names([(3, "x"), (1, "y")]), "1=y,3=x"),
            (all().0, "1=a,2=b,3=c"),
        ] {
            let got: String = p.call("some", (PartialDict(some),)).expect("some");
            assert_eq!(got, want, "{e:?}");
        }
        for short in [names([]), names([(1, "a"), (3, "b")])] {
            let got = p.call::<_, Names>("swapped", (Dict(short), 1_i64));
            let Err(Error::Type(why)) = got else {
                panic!("{e:?}: a key is missing: {got:?}");
            };
            assert!(why.contains("has a value for every one of"), "{why}");
        }
        let other = names([(1, "a"), (2, "b"), (4, "c")]);
        let got = p.call::<_, Names>("swapped", (Dict(other), 1_i64));
        assert!(matches!(got, Err(Error::Type(_))), "{e:?}: {got:?}");
        let val = |keys: &[i64]| {
            let value = |k: &i64| (Val::S64(*k), Val::String(format!("v{k}")));
            Val::Map(keys.iter().map(value).collect())
        };
        let mut call =
            |keys| p.call::<Vec<Val>, Option<Val>>("swapped", vec![val(keys), Val::S64(2)]);
        let got = call(&[3, 1, 2]).expect("runs").expect("a record");
        let Val::Map(got) = got else {
            panic!("{e:?}: a record is a map: {got:?}");
        };
        assert_eq!(got.len(), 3, "{e:?}");
        assert!(got.contains(&(Val::S64(3), Val::String("v2".to_owned()))));
        for bad in [&[1, 2][..], &[1, 2, 4], &[1, 2, 2]] {
            let got = call(bad);
            assert!(matches!(got, Err(Error::Type(_))), "{e:?} {bad:?}: {got:?}");
        }
    }
}

#[test]
fn a_world_writes_a_record_with_number_keys() {
    let keys = Choices::new(&Wit::S64, [1.0, 2.0, 3.0]).expect("choices");
    let by = |kind| {
        Wit::Map(
            kind,
            Box::new(Wit::Choice(keys.clone())),
            Box::new(Wit::String),
        )
    };
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func_dyn(
            "names",
            vec![Field::new("some", by(MapKind::Partial))],
            Some(by(MapKind::Record)),
            |_, args| {
                let Some(Val::Map(some)) = args.into_iter().next() else {
                    panic!("a partial record is a map");
                };
                let last = some.last().map_or(Val::S64(0), |(k, _)| k.clone());
                let text = |k: i64| (Val::S64(k), Val::String(format!("{k} of {last:?}")));
                Ok(Some(Val::Map(vec![text(2), text(1), text(3)])))
            },
        );
        h.name_type("Level", Wit::Choice(keys.clone()));
        h.open_exports();
        let world = h.world().expect("a world");
        let text = world.declarations();
        assert!(
            text.contains(
                "declare function names(some: Readonly<Partial<Record<Level, string>>>): Record<Level, string>;"
            ),
            "{text}"
        );
        let again = tsw::World::from_declarations(&text).expect("reads back");
        assert_eq!(again.declarations(), text);
        let src = "export function run(l: Level): string {\n  const all = names({ [l]: \"x\" });\n  return `${all[l]} ${Object.keys(all).join()}`;\n}\n";
        let out = tsw::compile_for(src, &world).unwrap_or_else(|e| panic!("{e}"));
        let mut p = h.instantiate(&out, ()).expect("instantiates");
        let got: String = p.call("run", (3_i64,)).expect("runs");
        assert_eq!(got, "3 of S64(3) 1,2,3", "{e:?}");
    }
    let mut h = Host::<()>::new(Engine::Wasmi);
    let half = Choices::new(&Wit::F64, [0.5, 1.0]).expect("choices");
    let wit = Wit::Map(
        MapKind::Record,
        Box::new(Wit::Choice(half)),
        Box::new(Wit::Bool),
    );
    h.func_dyn("f", vec![Field::new("x", wit)], None, |_, _| Ok(None));
    let why = h.world().map(|_| ()).unwrap_err().to_string();
    assert!(why.contains("one of a union of whole numbers"), "{why}");
}

#[test]
fn a_kept_function_goes_over_its_own_object() {
    for e in Engine::ALL {
        let mut p = program(*e, SRC);
        p.call::<_, ()>("arm", (3_i64,)).expect("arm");
        let kept = p.data_mut().remove(0);
        for (k, want) in [
            (1_i64, "t 0%2F,1%2F,2%2F,k1 4,0,0 low"),
            (3, "t 0%2F,1%2F,2%2F,k3 3,0,3 high"),
            (2, "t 0%2F,1%2F,2%2F,k2 5,0,0 low"),
        ] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept, (k,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn a_loop_over_an_object_waits_for_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e, SRC);
        let mut run = p
            .call_async::<_, String>("across", (4_i64,))
            .expect("starts");
        let mut answer = 5_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    answer += 1;
                    let ticket = task.waits()[0].ticket();
                    run = p.complete(ticket, task, answer).expect("resumes");
                }
            }
        };
        assert_eq!(got, r#"{"1":[6],"2":[7],"3":[8]}"#, "{e:?}");
    }
}

#[test]
fn a_loop_of_them_leaves_no_memory_and_spends_its_budget() {
    for e in Engine::ALL {
        let mut p = program(*e, SRC);
        for _ in 0..40 {
            let got = p.call::<_, i64>("spin", (2_000_i64,)).expect("spin");
            assert_eq!(got, 9_442, "{e:?}");
        }
        p.set_budget(Some(500));
        let got = p.call::<_, i64>("spin", (2_000_i64,));
        let Err(Error::Trap(t)) = got else {
            panic!("{e:?}: the budget ends: {got:?}");
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
    }
}
