use tsw_host::{Answer, Cx, Engine, Error, GuestFn, Host, Kept, Program, Record, Run};

const SRC: &str = r#"
type Part = { name: string; data: u8[]; more: u8[] | null };
declare function sent(bytes: readonly u8[]): u8[];
declare function later(f: (more: u8[]) => string): void;

export function read(bytes: u8[]): string | null {
  return parseUtf8(bytes);
}
export function written(text: string): u8[] {
  return toUtf8(text);
}
export function encoded(bytes: u8[], url: boolean): string {
  return url ? toBase64(bytes, { alphabet: "base64url", omitPadding: true }) : toBase64(bytes);
}
export function decoded(text: string): u8[] | null {
  return parseBase64(text);
}
export function through(text: string): string {
  return parseUtf8(sent(toUtf8(text))) ?? "not text";
}
export function part(p: Part): Part {
  return { name: `${p.name}!`, data: [...p.data, 255], more: p.more === null ? [] : null };
}
export function numbers(a: i16[], b: f64[], c: u64[], d: f32[]): f64[] {
  return [...a.map((x) => toF64(x)), ...b, ...c.map((x) => toF64(x)), ...d.map((x) => toF64(x))];
}
export function shorts(a: i16[]): i16[] {
  a.push(-32768);
  return a.slice(1);
}
export function arm(text: string): void {
  const head = toUtf8(text);
  later((more) => toBase64([...head, ...more]));
}
export async function across(text: string): Promise<string> {
  const bytes = toUtf8(text);
  await pause();
  return parseUtf8(bytes) ?? "";
}
declare function pause(): Promise<void>;
"#;

type Later = Vec<Kept<(Vec<u8>,), String>>;

#[derive(Record, Debug, Clone, PartialEq)]
struct Part {
    name: String,
    data: Vec<u8>,
    more: Option<Vec<u8>>,
}

fn program(e: Engine) -> Program<Later> {
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("compile: {err:?}"));
    let mut h = Host::<Later>::new(e);
    h.func(
        "sent",
        |_: &mut Cx<'_, Later>, mut bytes: Vec<u8>| -> Result<Vec<u8>, Error> {
            bytes.reverse();
            Ok(bytes)
        },
    );
    h.func(
        "later",
        |cx: &mut Cx<'_, Later>, f: GuestFn<(Vec<u8>,), String>| -> Result<(), Error> {
            let k = cx.keep(&f)?;
            cx.data_mut().push(k);
            Ok(())
        },
    );
    h.func_async(
        "pause",
        |cx: &mut Cx<'_, Later>| -> Result<Answer<()>, Error> { Ok(Answer::Later(cx.defer())) },
    );
    h.instantiate(&out, vec![]).expect("instantiates")
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % sides as u64).expect("small")
    }
}

#[test]
fn text_is_read_as_rust_reads_it() {
    let edges = [
        0, 65, 127, 128, 143, 144, 159, 160, 191, 192, 193, 194, 223, 224, 237, 239, 240, 244, 245,
        255,
    ];
    let mut dice = Dice(0x9e37_79b9);
    for e in Engine::ALL {
        let mut p = program(*e);
        for _ in 0..4000 {
            let bytes: Vec<u8> = (0..=dice.roll(12))
                .map(|_| edges[dice.roll(edges.len())])
                .collect();
            let want = String::from_utf8(bytes.clone()).ok();
            let got: Option<String> = p.call("read", (bytes.clone(),)).expect("runs");
            assert_eq!(got, want, "{e:?} {bytes:?}");
            if let Some(text) = want {
                let back: Vec<u8> = p.call("written", (text,)).expect("runs");
                assert_eq!(back, bytes, "{e:?}");
            }
        }
    }
}

#[test]
fn a_mark_at_the_start_is_left_out() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let mut read =
            |bytes: &[u8]| -> Option<String> { p.call("read", (bytes.to_vec(),)).expect("runs") };
        assert_eq!(read(b"\xef\xbb\xbfa").as_deref(), Some("a"));
        assert_eq!(read(b"\xef\xbb\xbf").as_deref(), Some(""));
        assert_eq!(read(b"a\xef\xbb\xbf").as_deref(), Some("a\u{feff}"));
        assert_eq!(read(b"\xef\xbb"), None);
        assert_eq!(read(b"").as_deref(), Some(""));
    }
}

#[test]
fn a_long_file_comes_back_as_it_was() {
    let file: Vec<u8> = (0..1_000_003u32)
        .map(|i| i.wrapping_mul(2_654_435_761).to_be_bytes()[0])
        .collect();
    for e in Engine::ALL {
        let mut p = program(*e);
        p.set_budget(Some(0));
        for url in [false, true] {
            let text: String = p.call("encoded", (file.clone(), url)).expect("runs");
            assert_eq!(text.len(), if url { 1_333_338 } else { 1_333_340 });
            assert_eq!(text.contains(['+', '/']), !url);
            let back: Option<Vec<u8>> = p.call("decoded", (text,)).expect("runs");
            assert!(back.as_deref() == Some(&file[..]), "{e:?}");
        }
    }
}

#[test]
fn bytes_cross_inside_other_values() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: String = p.call("through", ("abc".to_owned(),)).expect("runs");
        assert_eq!(got, "cba");
        let got: String = p.call("through", ("é".to_owned(),)).expect("runs");
        assert_eq!(got, "not text");
        let part = |data: &[u8], more: Option<&[u8]>, name: &str| Part {
            name: name.to_owned(),
            data: data.to_vec(),
            more: more.map(<[u8]>::to_vec),
        };
        for (given, want) in [
            (
                part(&[1, 2], None, "a"),
                part(&[1, 2, 255], Some(&[]), "a!"),
            ),
            (part(&[], Some(&[9]), "b"), part(&[255], None, "b!")),
        ] {
            let got: Part = p.call("part", (given,)).expect("runs");
            assert_eq!(got, want, "{e:?}");
        }
    }
}

#[test]
fn a_list_of_each_number_type_crosses_whole() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got: Vec<f64> = p
            .call(
                "numbers",
                (
                    vec![-300i16, 7],
                    vec![0.5f64, -1e300],
                    vec![1u64 << 40],
                    vec![0.25f32],
                ),
            )
            .expect("runs");
        assert_eq!(got, [-300.0, 7.0, 0.5, -1e300, 1_099_511_627_776.0, 0.25]);
        let got: Vec<i16> = p.call("shorts", (vec![1i16, -2],)).expect("runs");
        assert_eq!(got, [-2, i16::MIN]);
        let got: Vec<i16> = p.call("shorts", (Vec::<i16>::new(),)).expect("runs");
        assert!(got.is_empty());
    }
}

#[test]
fn bytes_live_on_in_a_kept_function_and_after_a_wait() {
    for e in Engine::ALL {
        let mut p = program(*e);
        p.call::<(String,), ()>("arm", ("ab".to_owned(),))
            .expect("runs");
        p.compact().expect("compacts");
        let kept = p.data_mut().remove(0);
        for (more, want) in [(vec![], "YWI="), (vec![255], "YWL/")] {
            assert_eq!(p.run(&kept, (more,)).expect("runs"), want, "{e:?}");
        }
        let run = p
            .call_async::<(String,), String>("across", ("안녕 😀".to_owned(),))
            .expect("starts");
        let Run::Waiting(task) = run else {
            panic!("it waits");
        };
        p.compact().expect("compacts");
        let Run::Done(got) = p
            .complete(task.waits()[0].ticket(), task, ())
            .expect("resumes")
        else {
            panic!("it ends");
        };
        assert_eq!(got, "안녕 😀", "{e:?}");
    }
}
