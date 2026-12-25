use tsw_host::{Cx, Engine, Error, GuestFn, Host, Kept, Program, Record};

const SRC: &str = r#"
type Shape = "box" | "ring";
type Part = { name: string; size: i64; shape: Shape; tags: string[] };
declare function later(f: () => string): void;
declare function count(p: Readonly<Part>): i64;
const NAMES = ["red", "green", "blue"] as const;
const PARTS: Part[] = [
  { name: "a", size: 3, shape: "box", tags: ["x", "y"] },
  { name: "b", size: 4, shape: "ring", tags: [] },
];
const PLAN = { name: "basic", seats: [1, 2, 3] } as const;
function junk(n: i64): i64 {
  const xs: string[] = [];
  for (let i = 0; i < n; i++) {
    xs.push(`${i}`);
  }
  return xs.length;
}
export function parts(): readonly Readonly<Part>[] {
  return PARTS;
}
export function given(): i64 {
  let t = 0;
  for (const p of PARTS) {
    t += count(p);
  }
  return t;
}
export function arm(n: i64): void {
  const mine = [`made ${n}`];
  const part = PARTS[1]!;
  const names = NAMES;
  later(() => `${mine.join()} ${part.name} ${part.shape} ${names.join("+")} ${PLAN.seats[2]} ${junk(50)}`);
}
export function total(n: i64): i64 {
  let t = 0;
  for (let i = 0; i < n; i++) {
    t += PARTS.length + PLAN.seats[0];
  }
  return t;
}
"#;

const MEMORY: usize = 4 << 20;

#[derive(Record, Clone, Debug, PartialEq)]
struct Part {
    name: String,
    size: i64,
    shape: Shape,
    tags: Vec<String>,
}

#[derive(tsw_host::Enum, Clone, Copy, Debug, PartialEq)]
enum Shape {
    Box,
    Ring,
}

type Later = Vec<Kept<(), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func(
        "count",
        |_: &mut Cx<'_, Later>, p: Part| -> Result<i64, Error> {
            Ok(p.size * 10 + p.tags.len() as i64)
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn parts() -> Vec<Part> {
    let part = |name: &str, size, shape, tags: &[&str]| Part {
        name: name.to_owned(),
        size,
        shape,
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
    };
    vec![
        part("a", 3, Shape::Box, &["x", "y"]),
        part("b", 4, Shape::Ring, &[]),
    ]
}

#[test]
fn a_constant_goes_to_the_host_as_it_is() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..3 {
            assert_eq!(
                p.call::<(), Vec<Part>>("parts", ()).expect("runs"),
                parts(),
                "{e:?}"
            );
            assert_eq!(p.call::<(), i64>("given", ()).expect("runs"), 72, "{e:?}");
        }
    }
}

#[test]
fn a_kept_function_reads_a_constant_after_a_compaction() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 0..200_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
            if n % 3 != 0 {
                p.data_mut().pop();
            }
        }
        let kept = std::mem::take(p.data_mut());
        for (i, k) in kept.iter().enumerate() {
            let want = format!("made {} b ring red+green+blue 3 50", i * 3);
            assert_eq!(p.run(k, ()).expect("runs"), want, "{e:?}");
        }
        assert_eq!(p.call::<(), Vec<Part>>("parts", ()).expect("runs"), parts());
    }
}

#[test]
fn a_constant_takes_no_memory_when_it_is_read() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("total", (1_000_000,)).expect("runs");
        assert_eq!(got, 3_000_000, "{e:?}");
    }
}
