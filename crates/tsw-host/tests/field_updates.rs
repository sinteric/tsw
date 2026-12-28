use tsw::TrapKind;
use tsw_host::{Answer, Cx, Engine, Enum, Error, GuestFn, Host, Kept, Program, Record, Run, Stop};

const SRC: &str = r#"
type Doc = { title: string; size: number; tags: string[] };
type Right = "read" | "edit" | "share";
type Role = "guest" | "owner";
declare function later(f: (size: number) => Doc): void;
declare function ask(): Promise<Role>;

const RIGHTS: Record<Role, ReadonlySet<Right>> = {
  guest: new Set(["read"]),
  owner: new Set(["read", "edit", "share"]),
};

function put<K extends keyof Doc>(doc: Doc, key: K, value: Doc[K]): Doc {
  return { ...doc, [key]: value };
}

function groupBy<T, K extends string>(all: T[], key: (item: T) => K): Record<K, T[]> {
  const out = {} as Record<K, T[]>;
  for (const x of all) {
    (out[key(x)] ??= []).push(x);
  }
  return out;
}

export function arm(doc: Doc): void {
  const own = put({ ...doc, tags: [...doc.tags] }, "title", `${doc.title}!`);
  later((size) => put({ ...own, tags: [...own.tags, "k"] }, "size", size));
}

export async function across(doc: Doc): Promise<string> {
  let own = put(doc, "size", 0);
  let out = "";
  for (let i = 0; i < 2; i++) {
    const asked: Set<Right> = new Set(["share", "read"]);
    const role = await ask();
    own = put(own, "title", role);
    out += `${own.title} ${[...asked].filter((r) => RIGHTS[role].has(r)).join("+")}; `;
  }
  return `${out}${own.size}`;
}

export function grouped(n: i64): string {
  const all = groupBy([1, 2, 3, n], (x) => (x % 2 === 0 ? "even" : `odd${x}`));
  return Object.entries(all).map(([k, v]) => `${k}:${v.length}`).join();
}

export function stops(n: i64, doc: Doc): Doc {
  return put(doc, "size", idiv(1, n));
}

export function spin(n: i64): number {
  let doc: Doc = { title: "a", size: 0, tags: [] };
  for (let i = 0; i < n; i++) {
    doc = put(doc, "size", doc.size + 1);
  }
  return doc.size;
}
"#;

#[derive(Clone, Debug, PartialEq, Record)]
struct Doc {
    title: String,
    size: f64,
    tags: Vec<String>,
}

#[derive(Enum, Clone, Copy, Debug, PartialEq)]
enum Role {
    Guest,
    Owner,
}

type Later = Vec<Kept<(f64,), Doc>>;

fn doc() -> Doc {
    Doc {
        title: "d".to_owned(),
        size: 2.5,
        tags: vec!["t".to_owned()],
    }
}

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.max_memory(4 << 20);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(f64,), Doc>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>| -> Result<Answer<Role>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_kept_function_updates_the_object_that_it_holds() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("arm", (doc(),)).expect("runs");
        let kept = p.data_mut().remove(0);
        for size in [1.0, 7.25] {
            p.compact().expect("compacts");
            let want = Doc {
                title: "d!".to_owned(),
                size,
                tags: vec!["t".to_owned(), "k".to_owned()],
            };
            assert_eq!(p.run(&kept, (size,)).expect("runs"), want, "{e:?}");
        }
    }
}

#[test]
fn sets_and_updates_go_on_after_an_await() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run = p
            .call_async::<_, String>("across", (doc(),))
            .expect("starts");
        let mut answers = [Role::Guest, Role::Owner].into_iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = answers.next().expect("two questions");
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("resumes");
                }
            }
        };
        assert_eq!(got, "guest read; owner share+read; 0", "{e:?}");
    }
}

#[test]
fn groups_start_from_an_empty_record() {
    for e in Engine::ALL {
        let got: String = program(*e).call("grouped", (4_i64,)).expect("runs");
        assert_eq!(got, "odd1:1,even:2,odd3:1", "{e:?}");
    }
}

#[test]
fn a_value_that_stops_names_its_line_and_a_loop_of_updates_ends() {
    let line = SRC.lines().position(|l| l.contains("idiv("));
    let line = line.expect("the program has it") + 1;
    for e in Engine::ALL {
        let mut p = program(*e);
        let Err(Error::Trap(trap)) = p.call::<_, Doc>("stops", (0_i64, doc())) else {
            panic!("{e:?} does not stop");
        };
        assert_eq!(trap.stop, Stop::Guest(TrapKind::Divide), "{e:?}");
        assert_eq!(trap.site.expect("a site").line, line, "{e:?}");
        let got: f64 = p.call("spin", (20_000_i64,)).expect("fits the limit");
        assert_eq!(got.to_bits(), 20_000.0_f64.to_bits(), "{e:?}: {got}");
    }
}
