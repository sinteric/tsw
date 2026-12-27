use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Run};

const ENGINES: [Engine; 2] = [Engine::Wasmi, Engine::Wasmtime];

const SRC: &str = r#"
export function show(n: i64, note: string | null): void {
  console.log("n is", n, note);
  if (n > 2) {
    console.error(new Error("too many"));
  }
}
export async function wait(n: i64): Promise<i64> {
  console.log("before");
  const v = await load(n);
  console.log("after", v);
  return v;
}
"#;

type Lines = Vec<String>;

fn host(e: Engine) -> Host<Lines> {
    let mut h: Host<Lines> = Host::new(e);
    h.namespace("console")
        .func("log", |cx: &mut Cx<'_, Lines>, text: String| {
            cx.data_mut().push(text);
            Ok(())
        })
        .params(&["text"])
        .func("error", |cx: &mut Cx<'_, Lines>, text: String| {
            cx.data_mut().push(format!("! {text}"));
            Ok(())
        })
        .params(&["text"]);
    h.func_async("load", |cx: &mut Cx<'_, Lines>, _: i64| {
        Ok(Answer::<i64>::Later(cx.defer()))
    });
    h.open_exports();
    h
}

fn program(e: Engine) -> Program<Lines> {
    let h = host(e);
    let world = h.world().unwrap_or_else(|err| panic!("{err}"));
    let out = tsw::compile_for(SRC, &world).unwrap_or_else(|err| panic!("{err:?}"));
    h.instantiate(&out, vec![])
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

#[test]
fn the_host_gets_each_line_as_text() {
    for e in ENGINES {
        let mut p = program(e);
        p.call::<_, ()>("show", (1i64, None::<String>))
            .expect("runs");
        p.call::<_, ()>("show", (3i64, Some("가나".to_owned())))
            .expect("runs");
        assert_eq!(
            *p.data(),
            ["n is 1 null", "n is 3 가나", "! Error: too many"]
        );
    }
}

#[test]
fn lines_come_before_and_after_a_wait() {
    for e in ENGINES {
        let mut p = program(e);
        let Run::Waiting(task) = p.call_async::<_, i64>("wait", (4i64,)).expect("starts") else {
            panic!("{e:?}: nothing to wait for");
        };
        assert_eq!(*p.data(), ["before"]);
        assert!(matches!(
            p.complete(task.waits()[0].ticket(), task, 7i64),
            Ok(Run::Done(7))
        ));
        assert_eq!(*p.data(), ["before", "after 7"]);
    }
}

#[test]
fn a_host_without_a_console_does_not_link() {
    let out = tsw::compile("export function f(): void { console.log(1); }").expect("compiles");
    for e in ENGINES {
        let h: Host<()> = Host::new(e);
        match h.instantiate(&out, ()) {
            Err(Error::Link(m)) => assert!(m.contains("console.log"), "{e:?}: {m}"),
            _ => panic!("{e:?}: linked"),
        }
    }
}
