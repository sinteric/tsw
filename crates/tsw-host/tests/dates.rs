use tsw_host::{Answer, Cx, Engine, Error, Host, Kept, Program, Run};

const SRC: &str = r#"
declare function load(n: i64): Promise<i64>;
declare function onTick(f: (n: i64) => string): void;
export function now(): string {
  return `${Temporal.Now.instant()} ${Temporal.Now.zonedDateTimeISO()} ${Temporal.Now.plainDateISO("Mars/Base")}`;
}
export function read(s: string): i64 {
  return Temporal.PlainDate.from(s).dayOfWeek;
}
export function readOr(s: string): string {
  try {
    return Temporal.PlainDate.from(s).toString();
  } catch (e) {
    return e instanceof Error ? e.name : "?";
  }
}
export async function around(): Promise<string> {
  const from = Temporal.Now.instant();
  const n = await load(1);
  return `${from.until(Temporal.Now.instant())} ${n}`;
}
export function keep(s: string): void {
  const day = Temporal.PlainDate.from(s);
  onTick((n) => day.add({ days: n }).toString());
}
export function dst(s: string): string {
  const z = Temporal.ZonedDateTime.from(s);
  return `${z.add({ days: 1 })} ${z.add({ hours: 24 })} ${z.getTimeZoneTransition("next")?.toString() ?? "never"} ${z.hoursInDay}`;
}
export function walk(count: i64): i64 {
  let day = Temporal.PlainDate.from("2000-01-01");
  const last = day.add({ days: count });
  let sundays = 0;
  while (Temporal.PlainDate.compare(day, last) < 0) {
    sundays += day.dayOfWeek === 7 ? 1 : 0;
    day = day.add({ days: 1 });
  }
  return sundays;
}
"#;

const CHANGE: i64 = 1_774_746_000;

type Tick = Kept<(i64,), String>;

#[derive(Default)]
struct World {
    now: i64,
    ticks: Vec<Tick>,
}

type At<'a> = Cx<'a, World>;

fn offset(seconds: i64) -> i64 {
    if seconds < CHANGE { 3600 } else { 7200 }
}

fn host(e: Engine) -> Host<World> {
    let mut h: Host<World> = Host::new(e);
    h.namespace("Temporal")
        .func("now", |cx: &mut At<'_>| Ok(cx.data().now))
        .func("time_zone", |_: &mut At<'_>| Ok("Mars/Base".to_owned()))
        .func("zone_name", |_: &mut At<'_>, zone: String| {
            Ok(zone
                .eq_ignore_ascii_case("mars/base")
                .then(|| "Mars/Base".to_owned()))
        })
        .params(&["zone"])
        .func("offset", |_: &mut At<'_>, _: String, seconds: i64| {
            Ok(offset(seconds))
        })
        .params(&["zone", "seconds"])
        .func(
            "transition",
            |_: &mut At<'_>, _: String, seconds: i64, forward: bool| {
                Ok((forward == (seconds < CHANGE)).then_some(CHANGE))
            },
        )
        .params(&["zone", "seconds", "forward"]);
    h.func_async("load", |cx: &mut At<'_>, _: i64| {
        Ok(Answer::<i64>::Later(cx.defer()))
    });
    h.func(
        "onTick",
        |cx: &mut At<'_>, f: tsw_host::GuestFn<(i64,), String>| {
            let kept = cx.keep(&f)?;
            cx.data_mut().ticks.push(kept);
            Ok(())
        },
    );
    h.open_exports();
    h
}

fn program(e: Engine) -> Program<World> {
    let h = host(e);
    let out = tsw::compile(SRC).unwrap_or_else(|err| panic!("{err:?}"));
    h.world().unwrap_or_else(|err| panic!("{err}"));
    let world = World {
        now: 1_000_000_000,
        ticks: vec![],
    };
    h.instantiate(&out, world)
        .unwrap_or_else(|err| panic!("{e:?}: {err}"))
}

fn text(p: &mut Program<World>, name: &str, s: &str) -> String {
    p.call::<_, String>(name, (s.to_owned(),))
        .unwrap_or_else(|e| panic!("{name}({s}): {e}"))
}

#[test]
fn the_host_gives_the_clock_and_the_time_zone() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let got = p.call::<_, String>("now", ()).expect("runs");
        let want = "1970-01-01T00:00:01Z 1970-01-01T01:00:01+01:00[Mars/Base] 1970-01-01";
        assert_eq!(got, want, "{e:?}");
        p.data_mut().now = 86_400_000_000_000;
        let got = p.call::<_, String>("now", ()).expect("runs");
        assert!(got.starts_with("1970-01-02T00:00:00Z "), "{e:?}: {got}");
    }
}

#[test]
fn a_day_across_a_change_of_the_clocks() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert_eq!(
            text(&mut p, "dst", "2026-03-28T12:00[mars/base]"),
            "2026-03-29T12:00:00+02:00[Mars/Base] 2026-03-29T13:00:00+02:00[Mars/Base] 2026-03-29T03:00:00+02:00[Mars/Base] 24"
        );
        assert_eq!(
            text(&mut p, "dst", "2026-03-29T12:00[Mars/Base]"),
            "2026-03-30T12:00:00+02:00[Mars/Base] 2026-03-30T12:00:00+02:00[Mars/Base] never 23"
        );
    }
}

#[test]
fn text_that_is_no_date_is_an_error() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert!(matches!(
            p.call::<_, i64>("read", ("2026-03-01".to_owned(),)),
            Ok(7)
        ));
        assert_eq!(text(&mut p, "readOr", "2026-02-30"), "RangeError");
        let Err(Error::Thrown(t)) = p.call::<_, i64>("read", ("soon".to_owned(),)) else {
            panic!("{e:?}: read it");
        };
        assert_eq!(t.name, "RangeError", "{e:?}");
        assert_eq!(t.message, "cannot read soon as a date or time", "{e:?}");
        let site = t.site.expect("a place in the program");
        assert_eq!((site.line, site.col), (8, 34), "{e:?}");
    }
}

#[test]
fn a_date_held_through_a_wait_and_in_a_kept_function() {
    for e in Engine::ALL {
        let mut p = program(*e);
        let Run::Waiting(task) = p.call_async::<_, String>("around", ()).expect("starts") else {
            panic!("{e:?}: nothing to wait for");
        };
        p.call::<_, ()>("keep", ("2026-12-31".to_owned(),))
            .expect("runs");
        p.compact().expect("compacts");
        p.data_mut().now += 90_500_000_000;
        let done = p
            .complete(task.waits()[0].ticket(), task, 5i64)
            .expect("goes on");
        assert!(matches!(&done, Run::Done(s) if s == "PT90.5S 5"), "{e:?}");
        let tick = p.data_mut().ticks.remove(0);
        let got = p.run(&tick, (1i64,)).expect("runs");
        assert_eq!(got, "2027-01-01", "{e:?}");
    }
}

#[test]
fn a_walk_over_the_days_of_a_century() {
    for e in Engine::ALL {
        let mut p = program(*e);
        assert!(matches!(p.call::<_, i64>("walk", (36_525i64,)), Ok(5218)));
    }
}
