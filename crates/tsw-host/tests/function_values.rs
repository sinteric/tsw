use tsw_host::{Answer, Async, Cx, Engine, Error, GuestFn, Host, Kept, Run, Ticket};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e}\n{src}"))
}

fn refused(src: &str) -> String {
    match tsw::compile(src) {
        Ok(_) => panic!("compiled, but should be refused:\n{src}"),
        Err(e) => e.to_string(),
    }
}

#[derive(Default)]
struct Data {
    kept: Vec<Kept<(i64,), i64>>,
    pending: Vec<Ticket>,
    doubled: u32,
}

fn host(e: Engine) -> Host<Data> {
    let mut h = Host::<Data>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), i64>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().kept.push(k);
            Ok(())
        },
    );
    h.func(
        "applyNow",
        |cx: &mut Cx<'_, Data>, f: GuestFn<(i64,), i64>, v: i64| -> Result<i64, Error> {
            cx.call(&f, (v,))
        },
    );
    h.func(
        "double",
        |cx: &mut Cx<'_, Data>, v: i64| -> Result<i64, Error> {
            cx.data_mut().doubled += 1;
            Ok(v * 2)
        },
    );
    h.func_async(
        "fetch",
        |cx: &mut Cx<'_, Data>, _v: i64| -> Result<Answer<i64>, Error> {
            let t = cx.defer();
            cx.data_mut().pending.push(t);
            Ok(Answer::Later(t))
        },
    );
    h
}

const DECLS: &str = "declare function later(f: (v: i64) => i64): void;
declare function applyNow(f: (v: i64) => i64, v: i64): i64;
declare function double(v: i64): i64;
declare function fetch(v: i64): Promise<i64>;
type Op = (v: i64) => i64;
";

fn run(src: &str, name: &str, arg: i64) -> Vec<i64> {
    let out = build(&format!("{DECLS}{src}"));
    Engine::ALL
        .iter()
        .map(|e| {
            let mut p = host(*e)
                .instantiate(&out, Data::default())
                .expect("instantiates");
            p.call::<(i64,), i64>(name, (arg,))
                .unwrap_or_else(|err| panic!("{e:?}: {err:?}"))
        })
        .collect()
}

#[test]
fn values_sit_in_records_lists_and_fields() {
    let src = "type Step = { name: string; op: Op; extra: Op | null };
class Calc {
  op: Op;
  constructor(op: Op) {
    this.op = op;
  }
  run(v: i64): i64 {
    return this.op(v);
  }
}
function inc(v: i64): i64 {
  return v + 1;
}
export function go(v: i64): i64 {
  const k: i64 = 10;
  const steps: Step[] = [
    { name: \"inc\", op: inc, extra: null },
    { name: \"host\", op: double, extra: (x) => x + k },
  ];
  let total: i64 = v;
  for (const s of steps) {
    total = s.op(total);
    const extra = s.extra;
    if (extra !== null) {
      total = extra(total);
    }
  }
  const c = new Calc((x) => x * 3);
  return c.run(total);
}
";
    for got in run(src, "go", 4) {
        assert_eq!(got, ((4 + 1) * 2 + 10) * 3);
    }
}

#[test]
fn a_function_returned_copies_its_consts() {
    let src = "function adder(n: i64): Op {
  return (v) => v + n;
}
export function go(v: i64): i64 {
  const fs: Op[] = [adder(1), adder(100)];
  let total: i64 = v;
  for (const f of fs) {
    total = f(total);
  }
  return total;
}
";
    for got in run(src, "go", 5) {
        assert_eq!(got, 106);
    }
}

#[test]
fn a_function_that_stays_shares_a_let() {
    let src = "function each(n: i64, f: (i: i64) => void): void {
  for (let i: i64 = 0; i < n; i++) {
    f(i);
  }
}
export function go(n: i64): i64 {
  let sum: i64 = 0;
  const add = (i: i64): void => {
    sum = sum + i;
  };
  each(n, add);
  each(n, (i) => {
    sum = sum + 1;
  });
  return sum;
}
";
    for got in run(src, "go", 5) {
        assert_eq!(got, 10 + 5);
    }
}

#[test]
fn a_value_in_a_variable_goes_to_the_host() {
    let src = "export function go(v: i64): i64 {
  const k: i64 = 7;
  const ops: Op[] = [(x) => x + k, double];
  const first = ops[0];
  if (first !== null) {
    later(first);
  }
  const second = ops[1];
  if (second !== null) {
    later(second);
    return applyNow(second, v);
  }
  return 0;
}
";
    let out = build(&format!("{DECLS}{src}"));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        assert_eq!(p.call::<(i64,), i64>("go", (3,)).expect("runs"), 6);
        let kept = p.data().kept.clone();
        let later: Vec<i64> = kept.iter().map(|k| p.run(k, (1,)).expect("runs")).collect();
        assert_eq!(later, vec![8, 2], "{e:?}");
        assert_eq!(p.data().doubled, 2, "{e:?}");
    }
}

#[test]
fn an_async_value_is_awaited() {
    let src = "type Job = () => Promise<i64>;
async function one(): Promise<i64> {
  const v = await fetch(1);
  return v;
}
export async function go(): Promise<i64> {
  const k: i64 = 10;
  const jobs: Job[] = [
    one,
    async () => {
      const v = await fetch(2);
      return v * k;
    },
  ];
  let seen: i64 = 0;
  let total: i64 = 0;
  for (const j of jobs) {
    const v = await j();
    total = total + v;
    seen = seen + 1;
  }
  return total + seen;
}
";
    let out = build(&format!("{DECLS}{src}"));
    for e in Engine::ALL {
        let mut p = host(*e)
            .instantiate(&out, Data::default())
            .expect("instantiates");
        let mut r = p.call_async::<(), i64>("go", ()).expect("starts");
        let mut answers = vec![5_i64, 6].into_iter();
        let got = loop {
            match r {
                Run::Done(v) => break v,
                Run::Waiting(task) => {
                    assert_eq!(task.waits()[0].import(), "fetch", "{e:?}");
                    p.data_mut().pending.clear();
                    r = p
                        .complete(
                            task.waits()[0].ticket(),
                            task,
                            answers.next().expect("two waits"),
                        )
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, 5 + 60 + 2, "{e:?}");
    }
}

#[test]
fn a_let_cannot_leave_its_call() {
    let msg = refused(&format!(
        "{DECLS}export function go(v: i64): i64 {{
  let count: i64 = v;
  const bump = (x: i64): i64 => {{
    count = count + x;
    return count;
  }};
  const ops: Op[] = [bump];
  return ops.length;
}}
"
    ));
    assert!(msg.contains("[local-function-stays]"), "{msg}");
    assert!(msg.contains("line "), "{msg}");
}

#[test]
fn a_nullable_value_is_checked_before_a_call() {
    let msg = refused(&format!(
        "{DECLS}export function go(v: i64): i64 {{
  const ops: Op[] = [double];
  return ops[0](v);
}}
"
    ));
    assert!(msg.contains("check it first"), "{msg}");
}

#[test]
fn an_async_value_in_a_variable_goes_to_the_host() {
    let src = "declare function keepJob(f: () => Promise<i64>): void;
declare function fetch(v: i64): Promise<i64>;
async function one(): Promise<i64> {
  const v = await fetch(1);
  return v + 1;
}
export function go(): void {
  const f: () => Promise<i64> = one;
  keepJob(f);
}
";
    let out = build(src);
    for e in Engine::ALL {
        let mut h = Host::<Vec<Kept<(), Async<i64>>>>::new(*e);
        h.func(
            "keepJob",
            |cx: &mut Cx<'_, Vec<Kept<(), Async<i64>>>>,
             f: GuestFn<(), Async<i64>>|
             -> Result<(), Error> {
                let k = cx.keep(&f)?;
                cx.data_mut().push(k);
                Ok(())
            },
        );
        h.func_async(
            "fetch",
            |cx: &mut Cx<'_, Vec<Kept<(), Async<i64>>>>, _v: i64| -> Result<Answer<i64>, Error> {
                Ok(Answer::Later(cx.defer()))
            },
        );
        let mut p = h.instantiate(&out, vec![]).expect("instantiates");
        p.call::<(), ()>("go", ()).expect("runs");
        let k = p.data()[0].clone();
        let Run::Waiting(task) = p.start(&k, ()).expect("starts") else {
            panic!("{e:?}: done before its wait");
        };
        assert_eq!(task.waits()[0].import(), "fetch", "{e:?}");
        let got = p
            .complete(task.waits()[0].ticket(), task, 41_i64)
            .expect("resumes");
        assert_eq!(got.done(), Some(42), "{e:?}");
    }
}
