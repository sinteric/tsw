use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
type Row = { name: string; n: i64 };
type Held = { rows: Generator<Row> | null };
function* rows(n: i64, said: string[]): Generator<Row> {
  const names = new Map<i64, string>();
  try {
    for (let i = 0; i < n; i++) {
      names.set(i, `r${i}`);
      yield { name: names.get(i) ?? "", n: i };
    }
  } finally {
    said.push(`closed at ${names.size}`);
  }
}
function* forever(): Generator<i64> {
  let n = 0;
  while (true) {
    yield n;
    n += 1;
  }
}
function* checked(n: i64): Generator<i64> {
  yield 1;
  assert(n > 1);
  yield 2;
}
function* thrown(): Generator<i64> {
  yield 1;
  throw new Error("no more");
}
export async function across(n: i64): Promise<string> {
  const said: string[] = [];
  const held: Held = { rows: rows(n, said) };
  const other = rows(n, said);
  other.next();
  let sum = 0;
  if (held.rows !== null) {
    for (const r of held.rows) {
      const got = await ask(r.n);
      const next = other.next();
      said.push(`${r.name}=${got} ${next.done ? "end" : next.value.name}`);
      sum += got;
      if (r.n === 2) {
        break;
      }
    }
  }
  return `${said.join(", ")} ${sum}`;
}
export function arm(n: i64): void {
  const name = `n${n}`;
  function* own(k: i64): Generator<string> {
    for (let i = 0; i < k; i++) {
      yield `${name}.${i}`;
    }
  }
  later((k) => [...own(k)].join(" "));
}
export function first(n: i64): i64 {
  for (const x of forever()) {
    if (x >= n) {
      return x;
    }
  }
  return -1;
}
export function many(n: i64): i64 {
  let sum = 0;
  for (let i = 0; i < n; i++) {
    for (const x of forever()) {
      if (x > 3) {
        break;
      }
      sum += x;
    }
  }
  return sum;
}
export function stops(n: i64): i64 {
  let sum = 0;
  for (const x of checked(n)) {
    sum += x;
  }
  return sum;
}
export function throws(): i64 {
  let sum = 0;
  for (const x of thrown()) {
    sum += x;
  }
  return sum;
}
export function itself(): i64 {
  const held: { it: Generator<i64> | null } = { it: null };
  function* own(): Generator<i64> {
    yield 1;
    const again = held.it?.next();
    yield again?.done ? 2 : 3;
  }
  held.it = own();
  return [...held.it].length;
}
"#;

const DEEP: &str = "function* deep(): Generator<i64> {
  yield* deep();
}
export function sink(): i64 {
  return [...deep()].length;
}
";

const MEMORY: usize = 4 << 20;

type Later = Vec<Kept<(i64,), String>>;

fn program(e: Engine) -> Program<Later> {
    let options = tsw::Options {
        call_stack: true,
        ..tsw::Options::default()
    };
    let out = tsw::compile_with(SRC, &options).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(i64,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn line_of(text: &str) -> usize {
    let at = SRC.lines().position(|l| l.trim() == text);
    at.expect("a line of the program") + 1
}

#[test]
fn generators_go_on_after_an_await_and_a_compaction() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<(i64,), String>("across", (4,))
            .expect("starts");
        let mut asked = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    run = p
                        .complete(task.waits()[0].ticket(), task, asked * 100)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(
            got, "r0=100 r1, r1=200 r2, r2=300 r3, closed at 3 600",
            "{e:?}"
        );
    }
}

#[test]
fn a_kept_function_makes_its_own_generators() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for n in 0..20_i64 {
            p.call::<(i64,), ()>("arm", (n,)).expect("runs");
        }
        p.compact().expect("compacts");
        let kept = std::mem::take(p.data_mut());
        for (n, k) in kept.iter().enumerate() {
            for _ in 0..2 {
                let got = p.run(k, (3,)).expect("runs");
                assert_eq!(got, format!("n{n}.0 n{n}.1 n{n}.2"), "{e:?}");
            }
        }
    }
}

#[test]
fn a_generator_without_an_end_spends_the_budget_of_its_loops() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.set_budget(Some(10_000));
        assert_eq!(p.call::<(i64,), i64>("first", (100,)).expect("fits"), 100);
        let left = p.budget_left().expect("reads").expect("a budget is set");
        assert_eq!(10_000 - left, 303, "{e:?}");
        for (name, n) in [("first", 1_000_000), ("many", 1_000_000)] {
            let err = p.call::<(i64,), i64>(name, (n,)).unwrap_err();
            let Error::Trap(t) = err else {
                panic!("{e:?} {name}: {err:?}");
            };
            assert_eq!(t.stop, Stop::Budget, "{e:?} {name}");
        }
    }
}

#[test]
fn a_generator_inside_itself_without_an_end_spends_the_budget() {
    let out = tsw::compile(DEEP).unwrap_or_else(|err| panic!("compile: {err:?}"));
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e)
            .instantiate(&out, ())
            .expect("instantiates");
        p.set_budget(Some(100));
        let err = p.call::<(), i64>("sink", ()).unwrap_err();
        let Error::Trap(t) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
    }
}

#[test]
fn many_generators_and_many_values_keep_little_memory() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("first", (300_000,)).expect("runs");
        assert_eq!(got, 300_000, "{e:?}");
        let got = p.call::<(i64,), i64>("many", (10_000,)).expect("runs");
        assert_eq!(got, 60_000, "{e:?}");
    }
}

#[test]
fn a_stop_and_an_error_in_a_generator_name_their_places() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<(i64,), i64>("stops", (2,)).expect("runs"), 3);
        let err = p.call::<(i64,), i64>("stops", (1,)).unwrap_err();
        let Error::Trap(t) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert_eq!(t.stop, Stop::Guest(tsw::TrapKind::Assert), "{e:?}");
        let lines: Vec<usize> = t.stack.iter().map(|s| s.line).collect();
        assert_eq!(t.site.expect("a place").line, line_of("assert(n > 1);"));
        assert_eq!(
            lines.last(),
            Some(&line_of("for (const x of checked(n)) {")),
            "{e:?}"
        );
        let err = p.call::<(), i64>("throws", ()).unwrap_err();
        let Error::Thrown(t) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert_eq!(t.message, "no more", "{e:?}");
        let at = line_of("throw new Error(\"no more\");");
        assert_eq!(t.site.expect("a place").line, at, "{e:?}");
        assert_eq!(p.call::<(i64,), i64>("stops", (2,)).expect("runs"), 3);
    }
}

#[test]
fn a_generator_that_asks_itself_stops() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let err = p.call::<(), i64>("itself", ()).unwrap_err();
        let Error::Trap(t) = err else {
            panic!("{e:?}: {err:?}");
        };
        assert_eq!(t.stop, Stop::Guest(tsw::TrapKind::Assert), "{e:?}");
        let at = line_of("const again = held.it?.next();");
        assert_eq!(t.site.expect("a place").line, at, "{e:?}");
    }
}
