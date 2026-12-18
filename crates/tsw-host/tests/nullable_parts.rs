use tsw_host::{Cx, Engine, Enum, Error, Host, Program, Record};

#[derive(Record, Debug, PartialEq, Clone)]
struct Item {
    id: i64,
    price: Option<f64>,
    count: Option<i64>,
    done: Option<bool>,
    note: Option<String>,
}

#[derive(Enum, Debug, PartialEq, Clone, Copy)]
enum Tone {
    Quiet,
    Loud,
}

#[derive(Record, Debug, PartialEq, Clone)]
struct Size {
    width: Option<f64>,
    height: Option<f64>,
    tone: Option<Tone>,
}

const SRC: &str = r#"
type Tone = "quiet" | "loud";
type Size = { width: f64 | null; height: f64 | null; tone: Tone | null };
declare function resize(s: Size): void;
export function view(loud: boolean): void {
  resize({ width: 320, height: null, tone: null });
  resize({ width: null, height: 2.5, tone: loud ? "loud" : "quiet" });
}
export function tones(s: Size): (Tone | null)[] {
  return [s.tone, null, "quiet"];
}
type Item = { id: i64; price: f64 | null; count: i64 | null; done: boolean | null; note: string | null };
declare function stock(n: i64): (i64 | null)[];
declare function item(k: i64): Item;
declare function keep(xs: (f64 | null)[], it: Item): i64;
export function bump(it: Item): Item {
  const c = it.count;
  return { ...it, count: c === null ? 1 : c + 1, done: it.done === null ? false : null };
}
export function sum(n: i64): i64 {
  let s = 0;
  for (const x of stock(n)) {
    s = s * 10 + (x ?? 9);
  }
  const it = item(n);
  return s + (it.count ?? 0) * 1000 + keep([0.5, null, 2.0], it);
}
export function flags(n: i64): (boolean | null)[] {
  const out: (boolean | null)[] = [];
  for (let i = 0; i < n; i++) {
    out.push(i % 3 === 0 ? null : i % 3 === 1);
  }
  return out;
}
"#;

fn item(k: i64) -> Item {
    Item {
        id: k,
        price: None,
        count: if k > 2 { Some(k) } else { None },
        done: Some(true),
        note: None,
    }
}

fn program(e: Engine) -> Program<Vec<String>> {
    let out = tsw::compile(SRC).unwrap_or_else(|e| panic!("compile: {e:?}"));
    let mut h = Host::<Vec<String>>::new(e);
    h.func(
        "resize",
        |cx: &mut Cx<'_, Vec<String>>, s: Size| -> Result<(), Error> {
            cx.data_mut().push(format!("{s:?}"));
            Ok(())
        },
    );
    h.func(
        "stock",
        |_: &mut Cx<'_, Vec<String>>, n: i64| -> Result<Vec<Option<i64>>, Error> {
            Ok((0..n)
                .map(|i| if i % 2 == 0 { Some(i) } else { None })
                .collect())
        },
    );
    h.func(
        "item",
        |_: &mut Cx<'_, Vec<String>>, k: i64| -> Result<Item, Error> { Ok(item(k)) },
    );
    h.func(
        "keep",
        |cx: &mut Cx<'_, Vec<String>>, xs: Vec<Option<f64>>, it: Item| -> Result<i64, Error> {
            cx.data_mut().push(format!("{xs:?} {it:?}"));
            Ok(xs.iter().filter(|x| x.is_none()).count() as i64)
        },
    );
    h.instantiate(&out, vec![]).expect("instantiate")
}

#[test]
fn the_issue_example_crosses_on_every_engine() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(bool,), ()>("view", (true,)).expect("view");
        let sizes = std::mem::take(p.data_mut());
        assert_eq!(
            sizes,
            vec![
                format!(
                    "{:?}",
                    Size {
                        width: Some(320.0),
                        height: None,
                        tone: None
                    }
                ),
                format!(
                    "{:?}",
                    Size {
                        width: None,
                        height: Some(2.5),
                        tone: Some(Tone::Loud)
                    }
                ),
            ],
            "{e:?}"
        );
        let s = Size {
            width: None,
            height: None,
            tone: Some(Tone::Loud),
        };
        assert_eq!(
            p.call::<(Size,), Vec<Option<Tone>>>("tones", (s,))
                .expect("tones"),
            vec![Some(Tone::Loud), None, Some(Tone::Quiet)],
            "{e:?}"
        );
    }
}

#[test]
fn nullable_fields_and_elements_cross_on_every_engine() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let given = Item {
            id: 4,
            price: Some(1.25),
            count: None,
            done: None,
            note: Some("hi".to_owned()),
        };
        let back = p
            .call::<(Item,), Item>("bump", (given.clone(),))
            .expect("bump");
        assert_eq!(
            back,
            Item {
                count: Some(1),
                done: Some(false),
                ..given
            },
            "{e:?}"
        );
        let again = p.call::<(Item,), Item>("bump", (back,)).expect("bump");
        assert_eq!(again.count, Some(2), "{e:?}");
        assert_eq!(again.done, None, "{e:?}");
        assert_eq!(
            p.call::<(i64,), i64>("sum", (4,)).expect("sum"),
            929 + 4000 + 1,
            "{e:?}"
        );
        assert_eq!(
            p.data(),
            &vec![format!(
                "{:?} {:?}",
                vec![Some(0.5), None, Some(2.0)],
                item(4)
            )],
            "{e:?}"
        );
        assert_eq!(
            p.call::<(i64,), Vec<Option<bool>>>("flags", (5,))
                .expect("flags"),
            vec![None, Some(true), Some(false), None, Some(true)],
            "{e:?}"
        );
    }
}
