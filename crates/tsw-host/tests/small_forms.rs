use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Record, Run, Tagged};

const SRC: &str = r#"
type Row = { id: string; note?: string; tags?: string[]; size: number };
type Size = { u: "px"; of: i64; at: string } | { u: "em"; of: number; at: string };
declare function later(f: (n: i64) => string): void;
declare function ask(n: i64): Promise<i64>;
declare function best(r: Row): string;

function text(r: Readonly<Row>): string {
  return `${r.id} ${r.note ?? "-"} ${r.tags?.join("+") ?? "-"} ${r.size}`;
}

export function row(n: i64, note: string): Row {
  return { id: "r", size: n, ...(note && { note }), ...(n > 2 ? { tags: [note, "t"] } : {}) };
}

export function given(n: i64): string {
  return best({ id: "g", size: 1, ...(n > 2 && { note: `n${n}`, size: 0.5 }) });
}

export function arm(n: i64, note: string): void {
  const row: Row = { id: "k", size: n, ...(n > 2 && { note, tags: [note, "t"] }) };
  const pair = [row, [note, n]] as const;
  later((k) => {
    const { size } = { ...pair[0], ...(k > 2 && { size: 0.5 }) };
    return `${text({ ...pair[0], ...(k > 2 && { id: `${k}` }) })} ${size} ${pair[1][0]}${pair[1][1]}`;
  });
}

async function twice(f: () => Promise<i64>): Promise<i64> {
  return (await f()) + (await f());
}

export async function across(n: i64): Promise<string> {
  const all = new Map([1, 2].map((k) => [k, { id: `${k}`, size: k }] as const));
  const sum = await twice(() => ask(n));
  const more = await twice(() => twice(() => ask(sum)));
  const r: Row = { ...(all.get(2) ?? { id: "none", size: 0 }), ...(more > 9 && { note: `${await ask(n)}` }) };
  return `${sum} ${more} ${text(r)}`;
}

export function whole(s: Size): string {
  const { of, at } = s;
  const all = [of, 0.25];
  return `${of} ${of * 2} ${all.join()} ${at} ${s.of / 4}`;
}

class Query {
  #parts: string[] = [];
  where(part: string): this {
    this.#parts.push(part);
    return this;
  }
  text(): string {
    return this.#parts.join(" and ");
  }
}

export async function query(n: i64): Promise<string> {
  const q = new Query().where("a");
  await ask(n);
  return q.where(`b${n}`).where("c").text();
}

export function spin(n: i64): i64 {
  let all = 0;
  for (let i = 0; i < n; i++) {
    const r: Row = { id: "x", size: i, ...(i % 2 === 0 && { tags: [`${i}`], note: `${i}` }) };
    all += (r.tags?.length ?? 0) + (r.note === `${i}` ? 1 : 0);
  }
  return all;
}
"#;

#[derive(Record, Debug, Clone, PartialEq)]
struct Row {
    id: String,
    #[tsw(optional)]
    note: Option<String>,
    #[tsw(optional)]
    tags: Option<Vec<String>>,
    size: f64,
}

#[derive(Tagged, Debug, Clone, PartialEq)]
#[tsw(tag = "u")]
enum Size {
    Px { of: i64, at: String },
    Em { of: f64, at: String },
}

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
    h.func(
        "best",
        |_: &mut Cx<'_, Later>, r: Row| -> Result<String, Error> { Ok(format!("{r:?}")) },
    );
    h.func_async(
        "ask",
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<i64>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.instantiate(&out, vec![])
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn answered(p: &mut Program<Later>, mut run: Run<String>, answers: &[i64]) -> String {
    let mut answers = answers.iter();
    loop {
        match run {
            Run::Done(got) => return got,
            Run::Waiting(task) => {
                p.compact().expect("compacts");
                let next = *answers.next().expect("an answer for each question");
                run = p
                    .complete(task.waits()[0].ticket(), task, next)
                    .expect("resumes");
            }
        }
    }
}

#[test]
fn fields_added_only_sometimes_reach_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (n, note, want_note, want_tags) in [
            (1_i64, "", None, None),
            (1, "a", Some("a"), None),
            (3, "", None, Some(vec!["", "t"])),
            (3, "a", Some("a"), Some(vec!["a", "t"])),
        ] {
            let got = p.call::<_, Row>("row", (n, note.to_owned()));
            let want = Row {
                id: "r".to_owned(),
                note: want_note.map(str::to_owned),
                tags: want_tags.map(|t| t.into_iter().map(str::to_owned).collect()),
                size: if n == 1 { 1.0 } else { 3.0 },
            };
            assert_eq!(got.expect("row"), want, "{e:?}");
        }
        for (n, want) in [
            (
                1_i64,
                "Row { id: \"g\", note: None, tags: None, size: 1.0 }",
            ),
            (
                3,
                "Row { id: \"g\", note: Some(\"n3\"), tags: None, size: 0.5 }",
            ),
        ] {
            let got = p.call::<_, String>("given", (n,));
            assert_eq!(got.expect("given"), want, "{e:?}");
        }
    }
}

#[test]
fn a_kept_function_holds_a_constant_pair_and_spreads_it() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (n, one, three) in [
            (1_i64, "k - - 1 1 a1", "3 - - 1 0.5 a1"),
            (3, "k a a+t 3 3 a3", "3 a a+t 3 0.5 a3"),
        ] {
            p.call::<_, ()>("arm", (n, "a".to_owned())).expect("arm");
            let kept = p.data_mut().remove(0);
            for _ in 0..2 {
                p.compact().expect("compacts");
                assert_eq!(p.run(&kept, (1_i64,)).expect("runs"), one, "{e:?}");
                assert_eq!(p.run(&kept, (3_i64,)).expect("runs"), three, "{e:?}");
            }
        }
    }
}

#[test]
fn calls_passed_on_wait_for_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let run = p.call_async("across", (4_i64,)).expect("starts");
        let got = answered(&mut p, run, &[1, 2, 1, 1, 1, 1]);
        assert_eq!(got, "3 4 2 - - 2", "{e:?}");
        let run = p.call_async("across", (4_i64,)).expect("starts");
        let got = answered(&mut p, run, &[1, 2, 3, 3, 3, 3, 7]);
        assert_eq!(got, "3 12 2 7 - 2", "{e:?}");
        let run = p.call_async("query", (4_i64,)).expect("starts");
        assert_eq!(answered(&mut p, run, &[1]), "a and b4 and c", "{e:?}");
    }
}

#[test]
fn a_field_that_is_whole_in_one_kind_is_a_number() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for (size, want) in [
            (
                Size::Px {
                    of: 3,
                    at: "l".to_owned(),
                },
                "3 6 3,0.25 l 0.75",
            ),
            (
                Size::Em {
                    of: 1.5,
                    at: "r".to_owned(),
                },
                "1.5 3 1.5,0.25 r 0.375",
            ),
        ] {
            let got = p.call::<_, String>("whole", (size,));
            assert_eq!(got.expect("whole"), want, "{e:?}");
        }
        let past = Size::Px {
            of: (1 << 53) + 1,
            at: String::new(),
        };
        let got = p.call::<_, String>("whole", (past,));
        assert!(matches!(got, Err(Error::Trap(_))), "{e:?}: {got:?}");
    }
}

#[test]
fn a_loop_of_such_spreads_leaves_no_memory_behind() {
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..40 {
            let got = p.call::<_, i64>("spin", (5_000_i64,));
            assert_eq!(got.expect("spin"), 5_000, "{e:?}");
        }
    }
}
