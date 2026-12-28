use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run, Stop};

const SRC: &str = r#"
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;

const SHAPES: Record<string, (x: number) => number> = { floor: Math.floor, root: Math.sqrt };

class Desk {
  count = 0;
  seen: string[] = [];
  add = (n: i64): string => {
    this.count += n;
    this.seen.push(`${this}`);
    return this.seen.join(",");
  };
  most = (all: i64[]) => all.flatMap((n) => (n > this.count ? n : []));
  split = (n: i64) => idiv(12, this.count - n);

  constructor(readonly name: string) {}

  toString(): string {
    return `${this.name}${this.count}`;
  }
}

type Note = { id: i64; text?: string; tags: string[] };

export function arm(name: string): void {
  const desk = new Desk(name);
  desk.add(1);
  const text = `${desk}`;
  const notes: Note[] = [{ id: 1, text, tags: ["a", "b"] }, { id: 2, tags: ["c"] }];
  later((n) => {
    const all = notes.flatMap((x) => (x.id === n ? x.tags : (x.text ?? "none")));
    return `${text} ${all.join()} ${SHAPES["floor"]!(2.5)}`;
  });
}

export function changes(name: string, whole: boolean): void {
  const desk = new Desk(name);
  if (whole) later((n) => `${desk.name}${n}`);
  else later(desk.add);
}

export async function across(name: string, n: i64): Promise<string> {
  const desk = new Desk(name);
  const { add } = desk;
  const texts: string[] = [];
  const worker = async (): Promise<void> => {
    texts.push(add(await ask(texts.length)));
  };
  await Promise.all(Array.from({ length: n }, worker));
  const got = await Promise.all(Array.from([1, 2], (k) => ask(k)));
  const u: unknown = desk;
  return `${texts.join("/")} ${got.map(SHAPES["root"]!).join()} ${u} ${desk.most([5, 50]).join()}`;
}

export function spin(n: i64): i64 {
  let all = 0;
  for (let i = 0; i < n; i++) {
    const desk = new Desk("d");
    desk.add(i % 3);
    desk.add(1);
    all += desk.most([1, 2, 3, 4]).length + `${desk}`.length;
  }
  return all;
}

export function stops(n: i64): i64 {
  const { split } = new Desk("s");
  return split(n);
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
fn a_kept_function_holds_what_such_an_object_gave() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", ("d".to_owned(),)).expect("runs");
        let kept = p.data_mut().remove(0);
        for (n, want) in [(1_i64, "d1 a,b,none 2"), (2, "d1 d1,c 2")] {
            p.compact().expect("compacts");
            assert_eq!(p.run(&kept, (n,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn one_that_uses_its_object_stays_in_the_program() {
    for e in Engine::ALL {
        for whole in [false, true] {
            let mut p = program(*e);
            let given = p.call::<_, ()>("changes", ("d".to_owned(), whole));
            let Err(Error::Trap(trap)) = given else {
                panic!("{e:?} gives it to the host");
            };
            assert_eq!(trap.stop, Stop::Guest(TrapKind::Changes), "{e:?}");
        }
    }
}

#[test]
fn an_object_and_its_functions_are_moved_together() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run: Run<String> = p
            .call_async("across", ("m".to_owned(), 3_i64))
            .expect("starts");
        let mut answers = [10_i64, 20, 30, 16, 81].iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = *answers.next().expect("an answer for each question");
                    let waits = task.waits();
                    let ticket = waits.last().expect("it waits for one").ticket();
                    run = p.complete(ticket, task, next).expect("resumes");
                }
            }
        };
        assert_eq!(
            got, "m10/m10,m30/m10,m30,m60 9,4 m60 ",
            "{e:?}: the last question is answered first"
        );
    }
}

#[test]
fn a_loop_of_such_objects_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..20 {
            let got: i64 = p.call("spin", (1_500_i64,)).expect("runs");
            assert_eq!(got, 6_000, "{e:?}");
        }
    }
}

#[test]
fn a_stop_in_one_is_at_its_line() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(p.call::<_, i64>("stops", (4_i64,)).expect("runs"), -3);
        let Err(Error::Trap(trap)) = p.call::<_, i64>("stops", (0_i64,)) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
    }
}
