use tsw_host::{Answer, Args, Cx, Engine, Error, GuestFn, Host, Kept, Program, Ret, Run, Stop};

const SRC: &str = r#"
declare function later(f: (at: i64, x: string) => string): void;
declare function ask(n: i64): Promise<i64>;
const EMPTY = new Array<string>(2);
function shown(xs: readonly (string | null)[]): string {
  return xs.map((x) => x ?? ".").join("");
}
export function hand(size: i64): void {
  const held = new Array<string>(size);
  held[1] = "b";
  later((at, x) => {
    const own = [...held, ...new Array<string>(1)];
    own[at] = x;
    return shown(own) + shown(EMPTY);
  });
}
export async function waits(n: i64): Promise<Array<i64 | null>> {
  const got = new Array<i64>(n);
  for (let i = 0; i < n; i += 2) got[i] = await ask(i);
  return got;
}
export function many(n: i64): i64 {
  let empty = 0;
  for (let i = 0; i < n; i++) {
    const row = new Array<string>(100);
    row[i % 100] = "x";
    empty += row.filter((x) => x === null).length;
  }
  return empty;
}
export function given(xs: Array<string | null>): Array<string | null> {
  const out: Array<string | null> = new Array(xs.length + 1);
  for (const [i, x] of xs.entries()) out[i + 1] = x;
  return out;
}
export function counted(n: number): i64 {
  const xs = new Array<i64>(n); // counted
  return xs.length;
}
"#;

const MEMORY: usize = 4 << 20;

type Held = Kept<(i64, String), String>;
type Data = Vec<Held>;

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64, String), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Data>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

fn finish<A: Args, R: Ret>(p: &mut Program<Data>, name: &str, args: A) -> Result<R, Error> {
    let mut run = p.call_async::<A, R>(name, args)?;
    let mut asked = 6_i64;
    loop {
        match run {
            Run::Done(got) => return Ok(got),
            Run::Waiting(task) => {
                asked += 1;
                p.compact().expect("compacts");
                run = p.complete(task.waits()[0].ticket(), task, asked)?;
            }
        }
    }
}

#[test]
fn a_kept_function_holds_the_places() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(i64,), ()>("hand", (4,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        let got: Vec<String> = [(2, "c"), (0, "a"), (2, "z")]
            .map(|(at, x)| {
                p.compact().expect("compacts");
                p.run(&kept[0], (at, x.to_owned())).expect("runs")
            })
            .into();
        assert_eq!(got, [".bc....", "ab.....", ".bz...."], "{e:?}");
    }
}

#[test]
fn places_stay_as_they_are_around_a_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: Vec<Option<i64>> = finish(&mut p, "waits", (5_i64,)).expect("runs");
        assert_eq!(got, [Some(7), None, Some(8), None, Some(9)], "{e:?}");
    }
}

#[test]
fn an_empty_place_is_none_at_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let given = vec![Some("a".to_owned()), None];
        let got: Vec<Option<String>> = p.call("given", (given,)).expect("runs");
        assert_eq!(got, [None, Some("a".to_owned()), None], "{e:?}");
    }
}

#[test]
fn lists_made_in_a_loop_leave_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("many", (1_000,)).expect("runs");
        assert_eq!(got, 99_000, "{e:?}");
    }
}

#[test]
fn a_count_that_is_none_stops_at_its_line() {
    let line = SRC.lines().position(|l| l.ends_with("// counted"));
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<(f64,), i64>("counted", (3.0,)).expect("runs"), 3);
        for n in [-1.0, 0.5, f64::NAN, 1e18] {
            let Err(Error::Trap(t)) = p.call::<_, i64>("counted", (n,)) else {
                panic!("{e:?}: no stop for {n}");
            };
            assert!(
                matches!(t.stop, Stop::Guest(_) | Stop::Memory),
                "{e:?} {n}: {t:?}"
            );
            let site = t.site.map(|s| s.line);
            let at = line.map(|l| l + 1).filter(|_| t.stop != Stop::Memory);
            assert_eq!(site, at, "{e:?} {n}");
        }
    }
}
