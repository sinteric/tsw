use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Run, Stop};

const SRC: &str = r#"
declare function ask(n: i64): Promise<i64>;
interface Part {
  cost(n: i64): i64;
}
class Leaf implements Part {
  at: i64;
  constructor(at: i64) { this.at = at; }
  cost(n: i64) {
    return idiv(100, this.at - n);
  }
}
class Group implements Part {
  parts: Part[] = [];
  cost(n: i64): i64 {
    return this.parts.reduce((sum, p) => sum + p.cost(n), 0);
  }
}
function tree(deep: i64): Part {
  if (deep === 0) return new Leaf(10);
  const g = new Group();
  g.parts.push(tree(deep - 1), { cost: (n) => n }, tree(deep - 1));
  return g;
}
export function cost(deep: i64, n: i64): i64 {
  return tree(deep).cost(n);
}
interface Source {
  next(): Promise<i64>;
  left(): i64;
}
class Asking implements Source {
  asked: i64[] = [];
  async next() {
    const got = await ask(this.asked.length);
    this.asked.push(got);
    return got;
  }
  left() {
    return 5 - this.asked.length;
  }
}
async function all(s: Source): Promise<i64> {
  let sum = 0;
  while (s.left() > 0) {
    const got = await s.next();
    sum += got;
  }
  return sum;
}
export async function across(n: i64): Promise<string> {
  const a = new Asking();
  const first = await all(a);
  const { next } = { next: 3 };
  const own: Source = { next: async () => n, left: () => 0 };
  const second = await own.next();
  return `${first} ${second} ${next} ${a.asked.join(",")}`;
}
"#;

fn program(e: Engine, call_stack: bool) -> Program<()> {
    let options = tsw::Options {
        call_stack,
        ..tsw::Options::default()
    };
    let out = tsw::compile_with(SRC, &options).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<()>::new(e);
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, ()>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, ()).expect("instantiates")
}

#[test]
fn a_call_runs_the_method_of_the_class_that_made_the_object() {
    for e in Engine::ALL {
        let mut p = program(*e, false);
        assert_eq!(p.call::<_, i64>("cost", (0_i64, 0_i64)).unwrap(), 10);
        assert_eq!(p.call::<_, i64>("cost", (3_i64, 5_i64)).unwrap(), 195);
    }
}

#[test]
fn a_stop_in_a_method_names_the_calls_in_the_program() {
    for e in Engine::ALL {
        let mut p = program(*e, true);
        for _ in 0..2 {
            let got = p.call::<_, i64>("cost", (2_i64, 10_i64));
            let Err(Error::Trap(t)) = got else {
                panic!("{e:?}: {got:?}")
            };
            assert_eq!(t.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
            assert_eq!(t.site.expect("the module has its sites").line, 10, "{e:?}");
            let lines: Vec<usize> = t.stack.iter().map(|s| s.line).collect();
            assert_eq!(lines, [16, 16, 26], "{e:?}");
        }
    }
}

#[test]
fn methods_that_call_each_other_spend_the_budget() {
    for e in Engine::ALL {
        let mut p = program(*e, false);
        p.set_budget(Some(1000));
        p.call::<_, i64>("cost", (3_i64, 5_i64)).expect("runs");
        let left = p.budget_left().unwrap().expect("it was set");
        p.set_budget(Some(1000 - left));
        p.call::<_, i64>("cost", (3_i64, 5_i64))
            .expect("just enough");
        p.set_budget(Some(999 - left));
        let got = p.call::<_, i64>("cost", (3_i64, 5_i64));
        let Err(Error::Trap(t)) = got else {
            panic!("{e:?}: {got:?}")
        };
        assert_eq!(t.stop, Stop::Budget, "{e:?}");
        assert!(t.site.is_some_and(|s| s.line > 1), "{e:?}");
    }
}

#[test]
fn an_async_method_waits_for_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e, false);
        let mut run = p
            .call_async::<_, String>("across", (7_i64,))
            .expect("starts");
        let mut asked = 0_i64;
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    asked += 1;
                    p.compact().expect("compacts");
                    run = p
                        .complete(task.waits()[0].ticket(), task, asked * 10)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "150 7 3 10,20,30,40,50", "{e:?}");
    }
}
