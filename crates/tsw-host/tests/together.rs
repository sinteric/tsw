use tsw_host::{Answer, Cx, Engine, Error, Host, Program, Run, Thrown, Ticket};

const SOURCE: &str = r#"
declare function load(n: i64): Promise<i64>;
async function twice(n: i64): Promise<i64> {
  const y = await load(n);
  console.log(`got ${n}`);
  return y * 2;
}
export async function both(a: i64): Promise<i64> {
  const [x, y] = await Promise.all([twice(a), load(a + 1)]);
  console.log("both");
  return x + y;
}
export async function each(a: i64): Promise<i64> {
  const xs = [a, a + 1, a + 2];
  const ys = await Promise.all(xs.map((x) => twice(x)));
  return ys.reduce((s, y) => s + y, 0);
}
export async function nested(a: i64): Promise<i64> {
  const [x, y] = await Promise.all([each(a), both(a + 10)]);
  return x * 1000 + y;
}
"#;

#[derive(Default)]
struct Data {
    asked: Vec<(i64, Ticket)>,
    said: Vec<String>,
    now: bool,
}

fn program(e: Engine, now: bool) -> Program<Data> {
    let mut h: Host<Data> = Host::new(e);
    h.namespace("console")
        .func("log", |cx: &mut Cx<'_, Data>, text: String| {
            cx.data_mut().said.push(text);
            Ok(())
        })
        .params(&["text"]);
    h.func_async("load", |cx: &mut Cx<'_, Data>, n: i64| {
        if cx.data().now {
            return match answer(n) {
                Ok(v) => Ok(Answer::Now(v)),
                Err(t) => Err(t.into()),
            };
        }
        let ticket = cx.defer();
        cx.data_mut().asked.push((n, ticket));
        Ok(Answer::Later(ticket))
    })
    .params(&["n"]);
    let out = tsw::compile(SOURCE).unwrap_or_else(|err| panic!("{err}"));
    let data = Data {
        now,
        ..Data::default()
    };
    h.instantiate(&out, data)
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn answer(n: i64) -> Result<i64, Thrown> {
    if n < 0 {
        return Err(Thrown::new(format!("no {n}")));
    }
    Ok(n * 10)
}

fn finished(
    p: &mut Program<Data>,
    (name, a): (&str, i64),
    pick: impl Fn(usize) -> usize,
) -> Result<i64, Error> {
    p.data_mut().said.clear();
    let mut run = p.call_async::<(i64,), i64>(name, (a,))?;
    loop {
        let task = match run {
            Run::Done(v) => return Ok(v),
            Run::Waiting(task) => task,
        };
        p.compact()?;
        assert_eq!(task.waits().len(), p.data().asked.len());
        let i = pick(task.waits().len());
        let (n, ticket) = p.data_mut().asked.remove(i);
        run = match answer(n) {
            Ok(v) => p.complete(ticket, task, v)?,
            Err(t) => p.refuse(ticket, task, t)?,
        };
    }
}

#[test]
fn every_call_begins_and_the_answers_come_in_any_order() {
    for e in Engine::ALL {
        for (name, want) in [
            ("both", 60 + 40),
            ("each", 60 + 80 + 100),
            ("nested", 240_400),
        ] {
            let mut p = program(*e, true);
            let got = finished(&mut p, (name, 3), |_| 0);
            let got = got.unwrap_or_else(|err| panic!("{e:?} {name} now: {err}"));
            assert_eq!(got, want, "{e:?} {name} now");
            for way in 0..3 {
                let mut p = program(*e, false);
                let pick = |n: usize| [0, n - 1, n / 2][way];
                let got = finished(&mut p, (name, 3), pick);
                let got = got.unwrap_or_else(|err| panic!("{e:?} {name} {way}: {err}"));
                assert_eq!(got, want, "{e:?} {name} {way}");
            }
        }
    }
}
