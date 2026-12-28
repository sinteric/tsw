use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Run};

const SRC: &str = r#"
declare function later(f: (more: string) => string): void;
declare function load(n: i64): Promise<string>;
export function built(n: i64): i64 {
  let out = "";
  for (let i = 0; i < n; i += 1) {
    if (out.length > 0 && !out.endsWith("\n")) out += "\n";
    out += `row ${i}`;
  }
  return out.length;
}
export function kept(n: i64): void {
  let out = "";
  for (let i = 0; i < n; i += 1) out += "ab";
  const whole = out;
  out += "!";
  later((more) => `${whole.length} ${whole.slice(-3)}${more}`);
}
export async function waits(n: i64): Promise<string> {
  let out = "";
  const seen: string[] = [];
  for (let i = 0; i < n; i += 1) {
    out += "<";
    out += `${i}`;
    seen.push(out);
    const word = await load(i);
    out += word;
    out += ">";
  }
  return `${out} ${seen.join(" ")}`;
}
"#;
const MEMORY: usize = 6 << 20;

type Later = Vec<Kept<(String,), String>>;

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(String,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "load",
        |cx: &mut Cx<'_, Later>, _: i64| -> Result<Answer<String>, Error> {
            Ok(Answer::Later(cx.defer()))
        },
    );
    h.max_memory(MEMORY);
    h.instantiate(&out, vec![]).expect("instantiates")
}

#[test]
fn a_long_text_takes_memory_in_step_with_its_length() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let n = 30_000_i64;
        let want: usize = (0..n).map(|i| format!("row {i}\n").len()).sum();
        let got: i64 = p.call("built", (n,)).expect("it stays within the limit");
        assert_eq!(got, want as i64 - 1, "{e:?}");
    }
}

#[test]
fn a_kept_function_holds_the_text_as_it_was() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<_, ()>("kept", (1000_i64,)).expect("it runs");
        let f = p.data_mut().remove(0);
        for _ in 0..3 {
            let got: String = p.run(&f, ("?".to_owned(),)).expect("it runs");
            assert_eq!(got, "2000 bab?", "{e:?}");
            p.compact().expect("compacts");
        }
    }
}

#[test]
fn a_text_grows_on_after_a_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut run: Run<String> = p.call_async("waits", (3_i64,)).expect("starts");
        let mut answers = ["a", "", "가"].iter();
        let got = loop {
            match run {
                Run::Done(got) => break got,
                Run::Waiting(task) => {
                    p.compact().expect("compacts");
                    let next = (*answers.next().expect("an answer for each wait")).to_owned();
                    run = p
                        .complete(task.waits()[0].ticket(), task, next)
                        .expect("goes on");
                }
            }
        };
        assert_eq!(got, "<0a><1><2가> <0 <0a><1 <0a><1><2", "{e:?}");
    }
}
