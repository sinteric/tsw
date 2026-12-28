use tsw::TrapKind;
use tsw_host::{Engine, Error, Host, Stop};

const SRC: &str = "type Size = \"small\" | \"large\";
type Cell = string | i64 | null;
type Shape = { kind: \"dot\"; x: i64 } | { kind: \"line\"; to: i64 };
class Box {
  n: i64 = 1;
}
class NotFound extends Error {}
interface Named {
  readonly name: string;
}
class Tag implements Named {
  readonly name: string = \"tag\";
}
const KEPT: { cell: Cell; shape: Shape } = { cell: \"small\", shape: { kind: \"dot\", x: 4 } };
const WORD = KEPT.cell as Size;

function lineTo(shape: Readonly<Shape>): i64 {
  return (shape as Readonly<{ kind: \"line\"; to: i64 }>).to;
}

export function text(n: i64): string {
  const v = [\"a\", n, null][n] ?? null;
  return v as string;
}
export function size(n: i64): string {
  const v = [\"small\", \"other\"][n] ?? \"none\";
  return v as Size;
}
export function part(n: i64): string {
  const v: Cell = [\"large\", \"other\", 7][n] ?? null;
  const s = v as Size | i64;
  return `${s}`;
}
export function level(n: i64): string {
  return `${(n + 1) as 1 | 3}`;
}
export function shape(n: i64): string {
  const all: Shape[] = [{ kind: \"dot\", x: 1 }, { kind: \"line\", to: 2 }];
  return `${(all[n]! as { kind: \"dot\"; x: i64 }).x}`;
}
export function made(n: i64): string {
  const all: (Box | string)[] = [new Box(), \"b\"];
  return `${(all[n]! as Box).n}`;
}
export function named(n: i64): string {
  const all: Named[] = [new Tag(), { name: \"plain\" }];
  return (all[n]! as Tag).name;
}
export function error(n: i64): string {
  try {
    throw n === 0 ? new NotFound(\"no\") : new Error(\"other\");
  } catch (e) {
    return (e as NotFound).message;
  }
}
export function fixed(n: i64): string {
  return n === 0 ? WORD : `${KEPT.cell as i64}`;
}
export function line(n: i64): string {
  return n === 0 ? `${KEPT.shape.kind}` : `${lineTo(KEPT.shape)}`;
}
";

fn line_of(text: &str) -> usize {
    SRC.lines()
        .position(|l| l.contains(text))
        .expect("the program has it")
        + 1
}

#[test]
fn a_value_of_another_type_than_said_stops_at_the_as() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    let cases = [
        ("text", "a", "v as string"),
        ("size", "small", "v as Size;"),
        ("part", "large", "v as Size | i64"),
        ("level", "1", "as 1 | 3"),
        ("shape", "1", "as { kind: \"dot\""),
        ("made", "1", "as Box"),
        ("named", "tag", "as Tag"),
        ("error", "no", "as NotFound"),
        ("fixed", "small", "KEPT.cell as i64"),
        ("line", "dot", "return (shape as"),
    ];
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        for (name, fits, at) in cases {
            let got: String = p.call(name, (0_i64,)).expect("runs");
            assert_eq!(got, fits, "{e:?} {name}");
            let Err(Error::Trap(trap)) = p.call::<_, String>(name, (1_i64,)) else {
                panic!("{e:?} {name} does not stop");
            };
            assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?} {name}");
            let site = trap.site.expect("a site");
            assert_eq!(site.line, line_of(at), "{e:?} {name}");
        }
        let nothing = p.call::<_, String>("text", (2_i64,));
        assert!(matches!(nothing, Err(Error::Trap(_))), "{e:?}");
        assert_eq!(p.call::<_, String>("part", (2_i64,)).expect("runs"), "7");
    }
}

#[test]
fn a_constant_said_to_be_of_a_type_is_made_once() {
    let src = "type Row = { v: string | i64 };
const ROW: Row = { v: 5 };
const ROWS = [{ n: ROW.v as i64 }, { n: 2 }];
export function run(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) sum += ROWS[i % 2]!.n;
  return sum;
}
";
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .max_memory(8 << 20)
            .instantiate(&out, ())
            .expect("instantiates");
        let sum: i64 = p.call("run", (1_000_000_i64,)).expect("runs");
        assert_eq!(sum, 3_500_000, "{e:?}");
    }
}
