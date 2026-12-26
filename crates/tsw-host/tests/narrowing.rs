use tsw::TrapKind;
use tsw_host::{Engine, Error, Host, Stop};

const SRC: &str =
    "type Item = { note: string | null; next: i64 | null; size: \"small\" | \"large\" };
function clear(it: Item): void {
  it.next = null;
  it.size = \"large\";
}
export function present(n: i64): i64 {
  const xs = [1, 2];
  return xs[n]! + 1;
}
export function behind(n: i64): i64 {
  const it: Item = { note: null, next: n, size: \"small\" };
  if (it.next === null) {
    return 0;
  }
  clear(it);
  return it.next;
}
export function literal(n: i64): string {
  const it: Item = { note: null, next: n, size: n > 0 ? \"small\" : \"large\" };
  if (it.size !== \"small\") {
    return \"other\";
  }
  clear(it);
  const only: \"small\" = it.size;
  return only;
}
export function place(n: i64): i64 {
  const xs: (i64 | null)[] = [n, null];
  if (xs[0] === null) {
    return 0;
  }
  const keep = xs[0];
  xs.reverse();
  return keep + xs[0];
}
";

fn refused(src: &str) -> tsw::CompileError {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled, but should be refused:\n{src}"),
        Err(e) => e,
    }
}

#[test]
fn a_value_that_is_not_what_a_test_said_stops_at_its_use() {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("{e}"));
    let stops = [
        ("present", 2_i64, 8),
        ("behind", 5, 16),
        ("literal", 5, 24),
        ("place", 5, 34),
    ];
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        assert_eq!(p.call::<_, i64>("present", (1_i64,)).expect("runs"), 3);
        assert_eq!(
            p.call::<_, String>("literal", (0_i64,)).expect("runs"),
            "other"
        );
        for (name, arg, line) in stops {
            let err = if name == "literal" {
                p.call::<_, String>(name, (arg,)).map(|_| ())
            } else {
                p.call::<_, i64>(name, (arg,)).map(|_| ())
            };
            let Err(Error::Trap(trap)) = err else {
                panic!("{e:?} {name}: {err:?}");
            };
            assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?} {name}");
            assert_eq!(trap.site.expect("a site").line, line, "{e:?} {name}");
        }
    }
}

#[test]
fn a_value_known_to_be_some_literals_refuses_another() {
    for (body, rule) in [
        (
            "const s = n > 0 ? \"a\" : \"b\"; return s === \"c\";",
            "known-literal",
        ),
        (
            "const ys = [n].map((x) => (x > 0 ? \"a\" : \"b\")); ys.push(\"c\"); return true;",
            "known-literal",
        ),
        (
            "const both = n && n > 2; return both ? true : false;",
            "one-type-both-sides",
        ),
        (
            "let s: string | null = null; return s == \"a\";",
            "strict-equality",
        ),
        ("const x: i64 = null ?? n; return x > 0;", "never-null"),
        ("return n === 1 || 2 ? true : false;", "boolean-conditions"),
    ] {
        let e = refused(&format!(
            "export function run(n: i64): boolean {{ {body} }}\n"
        ));
        assert_eq!(e.rule, Some(rule), "{body}: {e}");
    }
}

#[test]
fn a_field_that_a_call_put_another_object_in_stops_at_its_use() {
    let src = "interface Named {
  readonly name: string;
}
class Tag implements Named {
  readonly name: string = \"tag\";
  size: i64 = 3;
}
class Spot {
  held: Named = new Tag();
}
function change(s: Spot, n: i64): i64 {
  if (n > 2) s.held = { name: \"other\" };
  return n;
}
export function run(n: i64): string {
  const s = new Spot();
  if (s.held instanceof Tag) {
    const by = change(s, n);
    return `by ${by} ` + `size ${s.held.size}`;
  }
  return \"none\";
}
";
    let out = tsw::compile(src).unwrap_or_else(|e| panic!("{e}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        let got: String = p.call("run", (2_i64,)).expect("runs");
        assert_eq!(got, "by 2 size 3", "{e:?}");
        let Err(Error::Trap(trap)) = p.call::<_, String>("run", (3_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, 19, "{e:?}");
    }
}
