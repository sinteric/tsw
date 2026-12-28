use tsw_host::{Answer, Args, Cx, Engine, Error, GuestFn, Host, Kept, Program, Ret, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
function* count(log: string[]): Generator<i64> {
  try {
    for (let i = 1; ; i++) yield i;
  } finally {
    log.push("end");
  }
}
export function hand(size: i64): void {
  const before = new Map<string, i64>([["a", 7], ["b", 8]]);
  later((n) => {
    const recent = new Map(before);
    for (let i = 1; i <= n; i++) {
      recent.set(`k${i}`, i);
      const [oldest] = recent.keys();
      if (recent.size > size && oldest != null) recent.delete(oldest);
    }
    const [[key, value] = ["none", 0]] = recent;
    return `${key} ${value} ${recent.size}`;
  });
}
export async function waits(text: string): Promise<string> {
  const log: string[] = [];
  const keys = new Set([...text]).values();
  const [a = "-"] = keys;
  const [first, second] = count(log);
  const got = await ask(second ?? 0);
  const [b = "-", c = "-"] = text;
  const left = keys.next().value;
  return `${a}${b}${c}${left ?? "."} ${first ?? 0} ${got} ${log.join()}`;
}
export function many(n: i64): i64 {
  const all = new Map<i64, i64>();
  for (let i = 0; i < 1000; i++) all.set(i, i);
  let sum = 0;
  for (let i = 0; i < n; i++) {
    const [first] = all;
    sum += (first?.[1] ?? 0) + (all.values().next().value ?? 0) + 1;
  }
  return sum;
}
export function rounded(x: number, digits: i64): string {
  return x.toFixed(
    digits); // rounded
}
"#;

const MEMORY: usize = 4 << 20;

type Data = Vec<Kept<(i64,), String>>;

fn program(e: Engine) -> Program<Data> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), String>| -> Result<(), Error> {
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
fn a_kept_function_drops_the_oldest_key() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(i64,), ()>("hand", (2,)).expect("runs");
        let kept = std::mem::take(p.data_mut());
        let got: Vec<String> = (1..=5)
            .map(|n| {
                p.compact().expect("compacts");
                p.run(&kept[0], (n,)).expect("runs")
            })
            .collect();
        assert_eq!(
            got,
            ["b 8 2", "k1 1 2", "k2 2 2", "k3 3 2", "k4 4 2"],
            "{e:?}"
        );
    }
}

#[test]
fn a_walk_goes_on_after_a_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = finish(&mut p, "waits", ("가나다".to_owned(),)).expect("runs");
        assert_eq!(got, "가가나나 1 7 end", "{e:?}");
    }
}

#[test]
fn the_first_of_a_large_map_costs_one_step() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<(i64,), i64>("many", (10_000,)).expect("runs");
        assert_eq!(got, 10_000, "{e:?}");
    }
}

#[test]
fn a_count_of_digits_out_of_range_stops_at_its_line() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = p.call("rounded", (2.345, 1_i64)).expect("runs");
        assert_eq!(got, "2.3", "{e:?}");
        for digits in [-1_i64, 29, i64::MIN, i64::MAX] {
            let Err(Error::Trap(t)) = p.call::<_, String>("rounded", (2.345, digits)) else {
                panic!("{e:?}: no stop for {digits}");
            };
            assert_eq!(t.stop, Stop::Guest(tsw::TrapKind::Assert), "{e:?} {digits}");
            let line = SRC.lines().position(|l| l.ends_with("x.toFixed("));
            let site = t.site.expect("a place");
            assert_eq!(Some(site.line), line.map(|l| l + 1), "{e:?} {digits}");
        }
    }
}
