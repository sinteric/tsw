use tsw_host::{Answer, Cx, Engine, Enum, Error, Host, Program, Record, Tagged, Val};

#[derive(Tagged, Debug, Clone, PartialEq)]
enum Node {
    Add { n: i64, note: String },
    Sub { n: i64, note: String },
    Text { text: String },
}

#[derive(Enum, Debug, Clone, Copy, PartialEq)]
enum Sign {
    Add,
    Sub,
}

#[derive(Record, Debug, Clone, PartialEq)]
struct Bin {
    kind: Sign,
    n: i64,
    note: String,
}

const APP: &str = r#"
type Bin = { kind: "add" | "sub"; n: i64; note: string };
type Node = Bin | { kind: "text"; text: string };
declare function other(n: Node): Node;
declare function load(n: Node): Promise<Node>;

function flipped(b: Bin): Bin {
  return { ...b, kind: b.kind === "add" ? "sub" : "add" };
}

export function flip(n: Node): Node {
  return n.kind === "text" ? n : flipped(n);
}

export function one(b: Bin): Bin {
  return flipped(b);
}

export function whole(b: Bin): Node {
  return b;
}

export function kinds(all: Node[]): string {
  return all.map((n) => other(n)).map((n) => (n.kind === "text" ? n.text : `${n.kind}${n.n}${n.note}`)).join();
}

export async function fetch(n: Node): Promise<Node> {
  const next = await load(n);
  return flip(next);
}
"#;

fn program(e: Engine) -> Program<()> {
    let mut h = Host::<()>::new(e);
    h.func(
        "other",
        |_: &mut Cx<'_, ()>, n: Node| -> Result<Node, Error> {
            Ok(match n {
                Node::Add { n, note } => Node::Sub { n: n + 1, note },
                Node::Sub { n, note } => Node::Add { n: n - 1, note },
                Node::Text { text } => Node::Text {
                    text: format!("{text}!"),
                },
            })
        },
    );
    h.func_async(
        "load",
        |_: &mut Cx<'_, ()>, n: Node| -> Result<Answer<Node>, Error> { Ok(Answer::Now(n)) },
    );
    let out = tsw::compile(APP).unwrap_or_else(|err| panic!("{e:?}: {err:?}"));
    h.instantiate(&out, ())
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn add(n: i64) -> Node {
    Node::Add {
        n,
        note: "a".into(),
    }
}

fn sub(n: i64) -> Node {
    Node::Sub {
        n,
        note: "a".into(),
    }
}

#[test]
fn each_kind_of_a_member_is_a_case_at_the_host() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let text = Node::Text { text: "t".into() };
        for (given, want) in [
            (add(3), sub(3)),
            (sub(4), add(4)),
            (text.clone(), text.clone()),
        ] {
            let got = p.call::<(Node,), Node>("flip", (given.clone(),));
            assert_eq!(got.expect("flip"), want, "{e:?}");
            let run = p.call_async::<(Node,), Node>("fetch", (given,));
            let tsw_host::Run::Done(got) = run.expect("fetch") else {
                panic!("{e:?}: fetch waited");
            };
            assert_eq!(got, want, "{e:?}");
        }
        let got = p.call::<(Vec<Node>,), String>("kinds", (vec![add(1), sub(5), text],));
        assert_eq!(got.expect("kinds"), "sub2a,add4a,t!", "{e:?}");
        let bad = p.call::<Vec<Val>, Option<Val>>("flip", vec![Val::Tagged("mul".into(), vec![])]);
        assert!(matches!(bad, Err(Error::Type(_))), "{e:?}: {bad:?}");
    }
}

#[test]
fn the_member_alone_is_a_record_with_an_enum() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let bin = |kind| Bin {
            kind,
            n: 7,
            note: "a".into(),
        };
        let got = p.call::<(Bin,), Bin>("one", (bin(Sign::Add),));
        assert_eq!(got.expect("one"), bin(Sign::Sub), "{e:?}");
        let got = p.call::<(Bin,), Node>("whole", (bin(Sign::Sub),));
        assert_eq!(got.expect("whole"), sub(7), "{e:?}");
    }
}
