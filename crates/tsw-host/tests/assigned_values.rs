use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

type Row = { name: string; n: i64; next: Row | null };

export function arm(name: string): void {
  const held: Row = { name, n: 4, next: null };
  const all = [1, 2, 3];
  later((n) => {
    const row = { ...held };
    const xs = [...all];
    let at: Row;
    const old = row.n++;
    const made = (row.next ??= { name: `${name}${n}`, n, next: null });
    const x = (xs[0] = (at = made).n + n) + xs[1]++;
    return `${old} ${made.name} ${x} ${xs.join()} ${at.n--} ${made.n} ${row.n}`;
  });
}

export async function across(name: string): Promise<string> {
  const row: Row = { name, n: 1, next: null };
  const xs = [0, 0, 0];
  let i = 0;
  let got: i64;
  const parts = [`${name}${i++}`, `${(xs[i++] = await ask(i))}`, `${(row.n = await ask(row.n++))}`];
  while ((got = await ask(i--)) > 0) {
    parts.push(`${name}${got}`);
  }
  const made = (row.next = { name: `${name}!`, n: (i = await ask(9)), next: null });
  return `${parts.join()} ${xs.join()} ${row.n} ${made.name} ${row.next.n} ${i}`;
}

export function spin(n: i64): i64 {
  let all = 0;
  while (n-- > 0) {
    let at: Row | null;
    let head: Row | null = { name: `row ${n}`, n, next: null };
    head.next = { name: "last", n: 1, next: null };
    while ((at = head) !== null) {
      all += at.n;
      head = at.next;
    }
  }
  return all;
}

export function past(n: i64): i64 {
  const xs = [1, 2];
  return (xs[n++] = n) + n;
}

export function over(n: u8): u8 {
  return n++;
}

export async function row(n: i64): Promise<string> {
  const xs = [0, 0, 0];
  let a = 0;
  let last: Row = { name: "", n: 0, next: null };
  const first = last;
  xs[a++] = xs[a++] = a = await ask(n);
  last = last.next = { name: `row ${n}`, n: await ask(a), next: null };
  return `${xs.join()} ${a} ${first.next?.n ?? 0} ${last.name} ${last.n}`;
}

export function counted(name: string): i64 {
  const counts: Record<string, i64> = { a: 1 };
  counts[name]! += 2;
  return counts[name] ?? 0;
}
"#;

type Later = Vec<Kept<(i64,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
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
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_sets_and_reads_its_own() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", ("k".to_owned(),)).expect("runs");
        let kept = p.data_mut().remove(0);
        for (n, want) in [
            (5_i64, "4 k5 12 10,3,3 5 4 5"),
            (7, "4 k7 16 14,3,3 7 6 5"),
            (0, "4 k0 2 0,3,3 0 -1 5"),
        ] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept, (n,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn places_and_values_wait_with_the_rest() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..100 {
            let mut run: Run<String> = p.call_async("across", ("a".to_owned(),)).expect("starts");
            let mut answers = [40_i64, 5, 8, 6, 0, 12].iter();
            let got = loop {
                match run {
                    Run::Done(got) => break got,
                    Run::Waiting(task) => {
                        p.compact().expect("compacts");
                        let next = *answers.next().expect("an answer for each question");
                        run = p
                            .complete(task.waits()[0].ticket(), task, next)
                            .expect("goes on");
                    }
                }
            };
            assert_eq!(got, "a0,40,5,a8,a6 0,40,0 5 a! 12 12", "{e:?}");
        }
    }
}

#[test]
fn a_loop_that_sets_in_its_test_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let all: i64 = p.call("spin", (5_000_i64,)).expect("runs");
            assert_eq!(all, 12_502_500, "{e:?}");
        }
    }
}

#[test]
fn a_change_that_stops_names_its_place() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<_, i64>("past", (1_i64,)).expect("runs"), 4);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("past", (2_i64,)) else {
            panic!("a place past the end stops the program");
        };
        let site = trap.site.expect("it has a place");
        assert_eq!(&SRC[site.start..site.end], "xs[n++] = n", "{e:?}");
        assert_eq!(p.call::<_, u8>("over", (7_u8,)).expect("runs"), 7);
        let Err(Error::Trap(trap)) = p.call::<_, u8>("over", (255_u8,)) else {
            panic!("a number past its type stops the program");
        };
        let site = trap.site.expect("it has a place");
        assert_eq!(&SRC[site.start..site.end], "n++", "{e:?}");
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Overflow), "{e:?}");
    }
}

#[test]
fn changes_in_a_row_wait_with_the_rest() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run: Run<String> = p.call_async("row", (3_i64,)).expect("starts");
        for answer in [7_i64, 9] {
            let Run::Waiting(task) = run else {
                panic!("it asks twice");
            };
            p.compact().expect("compacts");
            let ticket = task.waits()[0].ticket();
            run = p.complete(ticket, task, answer).expect("goes on");
        }
        let Run::Done(got) = run else {
            panic!("it has both answers");
        };
        assert_eq!(got, "7,7,0 7 9 row 3 9", "{e:?}");
    }
}

#[test]
fn a_change_of_what_is_not_there_names_its_place() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let there = p.call::<_, i64>("counted", ("a".to_owned(),));
        assert_eq!(there.expect("runs"), 3, "{e:?}");
        let Err(Error::Trap(trap)) = p.call::<_, i64>("counted", ("b".to_owned(),)) else {
            panic!("a count that is not there stops the program");
        };
        let site = trap.site.expect("it has a place");
        assert_eq!(&SRC[site.start..site.end], "counts[name]! += 2", "{e:?}");
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Assert), "{e:?}");
    }
}
