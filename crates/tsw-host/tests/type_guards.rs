use tsw::TrapKind;
use tsw_host::{Engine, Error, Host, Stop};

const SRC: &str = "type Row = { name: string };
type Shape = { kind: \"a\"; n: i64 } | { kind: \"b\"; s: string };
function lie(x: string | i64): x is string {
  return typeof x === \"string\" || x > 5;
}
function long(x: string | i64 | null): x is string {
  return typeof x === \"string\" && x.length > 2;
}
function big(s: Shape): s is Extract<Shape, { kind: \"a\" }> {
  return s.kind === \"a\" && s.n > 5;
}
function named(r: Row | null): r is Row {
  return r !== null && r.name !== \"\";
}
function none(x: string | i64 | null): x is null {
  return x === null || x === 5;
}
function same<T extends string | i64>(x: T): string {
  return long(x) ? \"long\" : `short ${x}`;
}

export function yes(n: i64): string {
  const x: string | i64 = n === 0 ? \"zero\" : n;
  return lie(x) ? x : `${x + 1}`;
}
export function kind(n: i64): string {
  const x: string | i64 | null = n === 0 ? 7 : \"ab\";
  if (long(x) || x === null) return \"\";
  return `${x + 1}`;
}
export function shape(n: i64): string {
  const s: Shape = n === 0 ? { kind: \"b\", s: \"b\" } : { kind: \"a\", n };
  if (big(s)) return \"big\";
  return s.s;
}
export function row(n: i64): string {
  const r: Row | null = n === 0 ? null : { name: \"\" };
  return named(r) ? r.name : `${r === null}`;
}
export function later(n: i64): string {
  const x: string | i64 | null = n === 0 ? 7 : \"ab\";
  if (long(x)) return \"\";
  const f = (): string => (x === null ? \"\" : `${x + 2}`);
  return f();
}
export function nothing(n: i64): string {
  const x: string | i64 | null = n === 0 ? null : n;
  return none(x) ? \"null\" : typeof x;
}
export function generic(n: i64): string {
  return `${same(\"ab\")} ${same(\"abc\")} ${same(n)}`;
}
export function place(x: number): string {
  const xs = [\"a\", \"b\", \"c\"];
  return xs[x] ?? \"none\";
}
export function put(x: number): string {
  const xs = [\"a\", \"b\"];
  xs[x] = \"c\";
  return xs.join();
}
export function part(x: number): string {
  return \"abcd\".slice(x);
}
export function count(x: number): string {
  return \"ab\".repeat(x);
}
export function most(n: i64): i64 {
  const xs = [1, 5, 3].filter((x) => x > n);
  return xs.reduce((a, b) => (a > b ? a : b));
}
export function last(n: i64): string {
  const xs = [\"a\", \"b\"].filter((_, i) => i >= n);
  return xs.reduceRight((a, b) => a + b);
}
export function range(n: i64): i64 {
  if (n > 3) {
    throw new RangeError(`no ${n}`);
  }
  return n;
}
";

fn line_of(text: &str) -> usize {
    SRC.lines()
        .position(|l| l.contains(text))
        .expect("the program has it")
        + 1
}

#[track_caller]
fn stops<R: std::fmt::Debug>(got: Result<R, Error>, kind: TrapKind, line: &str) {
    let Err(Error::Trap(t)) = got else {
        panic!("{line}: {got:?}");
    };
    assert_eq!(t.stop, Stop::Guest(kind), "{line}");
    let site = t.site.expect("a stop has its place");
    assert_eq!(site.line, line_of(line), "{line}");
}

#[test]
fn a_guard_that_is_wrong_stops_the_program() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        let cases = [
            ("yes", "zero", "|| x > 5"),
            ("nothing", "null", "|| x === 5"),
            ("kind", "8", "if (long(x) || x === null)"),
            ("shape", "b", "return s.s;"),
            ("later", "9", "const f = ()"),
        ];
        for (name, fine, line) in cases {
            let got: String = p.call(name, (0_i64,)).expect("the first is right");
            assert_eq!(got, fine, "{e:?} {name}");
            stops(
                p.call::<_, String>(name, (6_i64 - 1 + i64::from(name == "yes"),)),
                TrapKind::Assert,
                line,
            );
        }
        for (n, null) in [(0_i64, "true"), (1, "false")] {
            let got: String = p.call("row", (n,)).expect("asks the value itself");
            assert_eq!(got, null, "{e:?}");
        }
        let got: String = p.call("generic", (4_i64,)).expect("runs");
        assert_eq!(got, "short ab long short 4", "{e:?}");
    }
}

#[test]
fn a_place_or_a_count_that_is_not_whole_stops_the_program() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        let cases = [
            ("place", "b", "xs[x] ??"),
            ("put", "a,c", "xs[x] = "),
            ("part", "bcd", "slice(x)"),
            ("count", "ab", "repeat(x)"),
        ];
        for (name, fine, line) in cases {
            let got: String = p.call(name, (1.0_f64,)).expect("one is whole");
            assert_eq!(got, fine, "{e:?} {name}");
            for x in [0.5, f64::NAN] {
                stops(p.call::<_, String>(name, (x,)), TrapKind::Whole, line);
            }
        }
    }
}

#[test]
fn reduce_without_a_start_needs_an_element() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        assert_eq!(p.call::<_, i64>("most", (2_i64,)).expect("runs"), 5);
        assert_eq!(p.call::<_, String>("last", (0_i64,)).expect("runs"), "ba");
        stops(
            p.call::<_, i64>("most", (9_i64,)),
            TrapKind::Assert,
            "xs.reduce(",
        );
        stops(
            p.call::<_, String>("last", (9_i64,)),
            TrapKind::Assert,
            "xs.reduceRight(",
        );
        let Err(Error::Thrown(t)) = p.call::<_, i64>("range", (4_i64,)) else {
            panic!("throws");
        };
        assert_eq!((&*t.name, &*t.message), ("RangeError", "no 4"), "{e:?}");
    }
}
