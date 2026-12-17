use tsw_host::{Engine, Error, Host, Record};

#[derive(Record, Debug, PartialEq, Clone)]
struct Row {
    id: i64,
    name: String,
    done: bool,
}

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

#[test]
fn calls_exports_on_every_engine() {
    let out = build(
        r#"
type Row = { id: i64; name: string; done: boolean };
declare function point(k: i64): i64;
export function add(a: i64, b: i64): i64 { return a + b + point(a); }
export function greet(s: string): string { return `hi ${s}`; }
export function rows(n: i64): Row[] {
  const out: Row[] = [];
  for (let i = 0; i < n; i++) { out.push({ id: i, name: `r${i}`, done: i % 2 === 0 }); }
  return out;
}
export function half(n: i64): i64 | null { return n % 2 === 0 ? idiv(n, 2) : null; }
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<i64>::new(*e);
        h.func(
            "point",
            |cx: &mut tsw_host::Cx<'_, i64>, k: i64| -> Result<i64, Error> {
                *cx.data_mut() += 1;
                Ok(k * 100)
            },
        );
        let mut p = h.instantiate(&out, 0).expect("instantiate");
        assert_eq!(
            p.call::<(i64, i64), i64>("add", (2, 3)).expect("add"),
            205,
            "{e:?}"
        );
        assert_eq!(*p.data(), 1, "{e:?}");
        assert_eq!(
            p.call::<(String,), String>("greet", ("세계".to_owned(),))
                .expect("greet"),
            "hi 세계",
            "{e:?}"
        );
        let rows = p.call::<(i64,), Vec<Row>>("rows", (3,)).expect("rows");
        assert_eq!(rows.len(), 3, "{e:?}");
        assert_eq!(
            rows[1],
            Row {
                id: 1,
                name: "r1".to_owned(),
                done: false
            },
            "{e:?}"
        );
        assert_eq!(
            p.call::<(i64,), Option<i64>>("half", (4,)).expect("half"),
            Some(2),
            "{e:?}"
        );
        assert_eq!(
            p.call::<(i64,), Option<i64>>("half", (3,)).expect("half"),
            None,
            "{e:?}"
        );
    }
}
