use tsw_host::{Answer, Cx, Engine, Error, Host, Record, Run, Val};

fn build(src: &str) -> tsw::Output {
    tsw::compile(src).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

#[test]
fn arithmetic_text_and_conversions_on_every_engine() {
    let out = build(
        r#"
export function addU8(a: u8, b: u8): u8 { return a + b; }
export function addI8(a: i8, b: i8): i8 { return a + b; }
export function mulU64(a: u64, b: u64): u64 { return a * b; }
export function textU64(a: u64): string { return `${a}`; }
export function textF32(a: f32): string { return `${a}`; }
export function textI16(a: i16): string { return `${a}`; }
export function tenth(): f32 { const x: f32 = 0.1; return x; }
export function lit(): string { const x: f32 = 0.1; return `${x}`; }
export function conv(x: f64): u8 { return toU8(x); }
export function shr(x: u32): u32 { return x >> 1; }
export function not8(x: u8): u8 { return ~x; }
export function div(a: u16, b: u16): u16 { return idiv(a, b); }
export function rem(a: i32, b: i32): i32 { return a % b; }
export function sq(x: f32): f32 { return Math.sqrt(x); }
export function bytes(n: i64): u8[] { const out: u8[] = []; for (let i = 0; i < n; i++) { out.push(toU8(i * 50)); } return out; }
export function total(xs: u8[]): i64 { return xs.reduce((a, x) => a + toI64(x), 0); }
export function cmp(a: u64, b: u64): boolean { return a < b; }
"#,
    );
    for e in Engine::ALL {
        let h = Host::<()>::new(*e);
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        assert_eq!(
            p.call::<(u8, u8), u8>("addU8", (100, 100)).unwrap(),
            200,
            "{e:?}"
        );
        assert!(p.call::<(u8, u8), u8>("addU8", (200, 100)).is_err());
        assert_eq!(p.call::<(i8, i8), i8>("addI8", (-100, -28)).unwrap(), -128);
        assert!(p.call::<(i8, i8), i8>("addI8", (-100, -29)).is_err());
        assert_eq!(
            p.call::<(u64, u64), u64>("mulU64", (1 << 32, (1 << 32) - 1))
                .unwrap(),
            (1u64 << 32) * ((1 << 32) - 1)
        );
        assert!(
            p.call::<(u64, u64), u64>("mulU64", (1 << 32, 1 << 32))
                .is_err()
        );
        assert_eq!(
            p.call::<(u64,), String>("textU64", (u64::MAX,)).unwrap(),
            u64::MAX.to_string()
        );
        assert_eq!(p.call::<(f32,), String>("textF32", (0.1,)).unwrap(), "0.1");
        assert_eq!(
            p.call::<(f32,), String>("textF32", (1.0e-10,)).unwrap(),
            "1e-10"
        );
        assert_eq!(
            p.call::<(f32,), String>("textF32", (16777216.0,)).unwrap(),
            "16777216"
        );
        assert_eq!(
            p.call::<(f32,), String>("textF32", (f32::MAX,)).unwrap(),
            "3.4028235e+38"
        );
        assert_eq!(
            p.call::<(f32,), String>("textF32", (f32::from_bits(1),))
                .unwrap(),
            "1e-45"
        );
        assert_eq!(
            p.call::<(i16,), String>("textI16", (-32768,)).unwrap(),
            "-32768"
        );
        assert_eq!(p.call::<(), f32>("tenth", ()).unwrap(), 0.1f32);
        assert_eq!(p.call::<(), String>("lit", ()).unwrap(), "0.1");
        assert_eq!(p.call::<(f64,), u8>("conv", (255.9,)).unwrap(), 255);
        assert!(p.call::<(f64,), u8>("conv", (256.0,)).is_err());
        assert!(p.call::<(f64,), u8>("conv", (-1.0,)).is_err());
        assert_eq!(p.call::<(f64,), u8>("conv", (-0.5,)).unwrap(), 0);
        assert_eq!(
            p.call::<(u32,), u32>("shr", (u32::MAX,)).unwrap(),
            u32::MAX >> 1
        );
        assert_eq!(p.call::<(u8,), u8>("not8", (5,)).unwrap(), 250);
        assert_eq!(p.call::<(u16, u16), u16>("div", (65535, 2)).unwrap(), 32767);
        assert_eq!(p.call::<(i32, i32), i32>("rem", (-7, 2)).unwrap(), -1);
        assert_eq!(p.call::<(f32,), f32>("sq", (2.0,)).unwrap(), 2f32.sqrt());
        let b = p.call::<(i64,), Vec<u8>>("bytes", (6,)).unwrap();
        assert_eq!(b, vec![0, 50, 100, 150, 200, 250]);
        assert_eq!(p.call::<(Vec<u8>,), i64>("total", (b,)).unwrap(), 750);
        assert!(p.call::<(u64, u64), bool>("cmp", (1, u64::MAX)).unwrap());
    }
}

#[derive(Record, Debug, PartialEq, Clone)]
struct Sample {
    level: u8,
    delta: i16,
    count: u32,
    stamp: u64,
    gain: f32,
    note: Option<i8>,
    bytes: Vec<u8>,
}

fn sample() -> Sample {
    Sample {
        level: 200,
        delta: -300,
        count: 4_000_000_000,
        stamp: u64::MAX - 1,
        gain: 0.25,
        note: Some(-7),
        bytes: vec![0, 1, 255],
    }
}

#[test]
fn every_type_crosses_in_records_lists_options_and_async_answers() {
    let out = build(
        r#"
type Sample = { level: u8; delta: i16; count: u32; stamp: u64; gain: f32; note: i8 | null; bytes: u8[] };
declare function read(): Sample;
declare function later(): Promise<u16 | null>;
export function bump(s: Sample): Sample {
  const b = s.bytes;
  b.push(toU8(b.length));
  return { ...s, level: s.level + 1, delta: s.delta * 2, gain: s.gain * 4, note: null, bytes: b };
}
export function host(): string {
  const s = read();
  return `${s.level} ${s.delta} ${s.count} ${s.stamp} ${s.gain} ${s.note ?? 0} ${s.bytes.length}`;
}
export async function wait(): Promise<u16> {
  const v = await later();
  return (v ?? 9) + 1;
}
"#,
    );
    for e in Engine::ALL {
        let mut h = Host::<()>::new(*e);
        h.func("read", |_: &mut Cx<'_, ()>| -> Result<Sample, Error> {
            Ok(sample())
        });
        h.func_async(
            "later",
            |cx: &mut Cx<'_, ()>| -> Result<Answer<Option<u16>>, Error> {
                Ok(Answer::Later(cx.defer()))
            },
        );
        let mut p = h.instantiate(&out, ()).expect("instantiate");
        let got = p.call::<(Sample,), Sample>("bump", (sample(),)).unwrap();
        assert_eq!(
            got,
            Sample {
                level: 201,
                delta: -600,
                gain: 1.0,
                note: None,
                bytes: vec![0, 1, 255, 3],
                ..sample()
            },
            "{e:?}"
        );
        assert_eq!(
            p.call::<(), String>("host", ()).unwrap(),
            format!("200 -300 4000000000 {} 0.25 -7 3", u64::MAX - 1),
            "{e:?}"
        );
        let Run::Waiting(t) = p.call_async::<(), u16>("wait", ()).unwrap() else {
            panic!("wait should wait on {e:?}");
        };
        assert_eq!(
            p.complete(t.waits()[0].ticket(), t, Some(41u16))
                .unwrap()
                .done(),
            Some(42),
            "{e:?}"
        );
        let Run::Waiting(t) = p.call_async::<(), u16>("wait", ()).unwrap() else {
            panic!("wait should wait on {e:?}");
        };
        assert_eq!(
            p.complete(t.waits()[0].ticket(), t, None::<u16>)
                .unwrap()
                .done(),
            Some(10),
            "{e:?}"
        );
        let v = p
            .call::<Vec<Val>, Option<Val>>(
                "bump",
                vec![Val::Record(vec![
                    ("level".into(), Val::U8(1)),
                    ("delta".into(), Val::S16(2)),
                    ("count".into(), Val::U32(3)),
                    ("stamp".into(), Val::U64(4)),
                    ("gain".into(), Val::F32(0.5)),
                    ("note".into(), Val::Option(Some(Box::new(Val::S8(-1))))),
                    ("bytes".into(), Val::List(vec![Val::U8(9)])),
                ])],
            )
            .unwrap();
        let Some(Val::Record(fs)) = v else {
            panic!("a record on {e:?}");
        };
        assert_eq!(fs[0], ("level".into(), Val::U8(2)), "{e:?}");
        assert_eq!(fs[1], ("delta".into(), Val::S16(4)), "{e:?}");
        assert_eq!(fs[4], ("gain".into(), Val::F32(2.0)), "{e:?}");
        assert!(
            p.call::<Vec<Val>, Option<Val>>("bump", vec![Val::S64(1)])
                .is_err(),
            "{e:?}"
        );
    }
}

#[test]
fn a_small_type_out_of_range_stops_where_it_happens() {
    let out = build(
        r#"
export function grow(s: u8, n: i64): u8 {
  let v = s;
  for (let i = 0; i < n; i++) {
    v *= 2;
  }
  return v;
}
"#,
    );
    for e in Engine::ALL {
        let mut p = Host::<()>::new(*e).instantiate(&out, ()).unwrap();
        assert_eq!(p.call::<(u8, i64), u8>("grow", (3, 6)).unwrap(), 192);
        match p.call::<(u8, i64), u8>("grow", (3, 7)) {
            Err(Error::Trap(t)) => {
                assert_eq!(
                    t.stop,
                    tsw_host::Stop::Guest(tsw::TrapKind::Overflow),
                    "{e:?}"
                );
                assert_eq!(t.site.as_ref().map(|s| s.line), Some(5), "{e:?}");
            }
            other => panic!("{other:?} on {e:?}"),
        }
    }
}
