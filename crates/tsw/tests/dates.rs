use tsw::{CompileError, DateKind, Field, Wit, World, compile, compile_for};

const HOST: [&str; 5] = [
    "Temporal.now",
    "Temporal.offset",
    "Temporal.timeZone",
    "Temporal.transition",
    "Temporal.zoneName",
];

fn first(src: &str) -> CompileError {
    match compile(src) {
        Err(e) => e,
        Ok(_) => panic!("compiled: {src}"),
    }
}

fn body(code: &str) -> String {
    format!(
        "export function f(s: string, n: i64): void {{ const d = Temporal.PlainDate.from(s); const t = Temporal.Now.instant(); {code} }}"
    )
}

fn imports(src: &str) -> Vec<String> {
    let out = compile(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
    let mut names: Vec<_> = out.interface.imports.into_iter().map(|i| i.name).collect();
    names.sort_unstable();
    names
}

#[test]
fn a_mistake_with_a_fix() {
    let cases = [
        (
            "dates-are-temporal",
            "const x = new Date();",
            "const x = Temporal.Now.instant();",
        ),
        (
            "dates-are-temporal",
            "const x: i64 = Date.now();",
            "const x: i64 = Temporal.Now.instant().epochMilliseconds;",
        ),
        (
            "comparable-values",
            "const x = d < d.add({ days: 1 });",
            "const x = Temporal.PlainDate.compare(d, d.add({ days: 1 })) < 0;",
        ),
        (
            "comparable-values",
            "const x = d === d.add({ days: n });",
            "const x = d.equals(d.add({ days: n }));",
        ),
        (
            "comparable-values",
            "const x = t !== t.add({ hours: n });",
            "const x = !t.equals(t.add({ hours: n }));",
        ),
        (
            "comparable-values",
            "const x = d.until(s) === d.since(s);",
            "const x = Temporal.Duration.compare(d.until(s), d.since(s)) === 0;",
        ),
        ("known-method", "const x = d.year();", "const x = d.year;"),
        (
            "known-method",
            "const x = d.dayOfWeek();",
            "const x = d.dayOfWeek;",
        ),
        (
            "callable-values",
            "const x = Temporal.PlainDate(n, 1, 1);",
            "const x = new Temporal.PlainDate(n, 1, 1);",
        ),
        (
            "no-detached-method",
            "const x = [d].sort(Temporal.PlainDate.compare);",
            "const x = [d].sort((a, b) => Temporal.PlainDate.compare(a, b));",
        ),
        (
            "new-for-classes",
            "const x: Temporal.PlainTime = { hour: n };",
            "const x: Temporal.PlainTime = Temporal.PlainTime.from({ hour: n });",
        ),
    ];
    for (rule, code, want) in cases {
        let src = body(code);
        let e = first(&src);
        assert_eq!(e.rule, Some(rule), "{}: {code}", e.msg);
        let fix = e.fix.unwrap_or_else(|| panic!("no fix: {code}"));
        let fixed = fix.apply(&src).expect("a span of the text");
        assert_eq!(fixed, body(want), "{code}");
        assert!(compile(&fixed).is_ok(), "{want}");
    }
}

#[test]
fn a_mistake_and_what_to_write() {
    let cases = [
        ("dates-are-temporal", "const x = new Date(s);", "`from`"),
        ("known-operator", "const x = d - d;", "`a.until(b)`"),
        (
            "string-plus-string",
            "const x = \"on \" + d;",
            "in a template",
        ),
        (
            "readonly-field-set-once",
            "d.year = n;",
            "`d.with({ year: ... })`",
        ),
        ("object-spread", "const x = { ...d };", "`x.with({ ... })`"),
        ("known-field", "const x = d.hour;", "has no field `hour`"),
        (
            "known-method",
            "const x = d.toLocaleString();",
            "the host writes a date for a language",
        ),
        (
            "known-name",
            "const x = Temporal.PlainYearMonth.from(s);",
            "with day 1",
        ),
        (
            "known-name",
            "const x = Temporal.Now.plainDate();",
            "plainDateISO",
        ),
        (
            "known-name",
            "const x = Temporal.PlainDate.parse(s);",
            "it has compare and from",
        ),
        (
            "callable-values",
            "const x = Temporal.Now();",
            "`Temporal.Now.instant()`",
        ),
        (
            "keys-are-values",
            "const x = new Map<Temporal.PlainDate, i64>();",
            "use its text",
        ),
        (
            "for-of-arrays",
            "for (const x of d) {}",
            "this is Temporal.PlainDate",
        ),
        (
            "known-literal",
            "const x = d.until(s, { largestUnit: \"hour\" });",
            "\"day\"",
        ),
        ("type-mismatch", "const x = d.add(n);", "`{ days: 1 }`"),
        (
            "type-mismatch",
            "const x = t.until(d);",
            "`Temporal.Instant`",
        ),
        ("known-field", "const x = d.add({ day: 1 });", "`day`"),
        (
            "type-mismatch",
            "const at = { year: n, month: n, day: n, calendar: s }; const x = Temporal.PlainDate.from(at);",
            "every date here is in the ISO calendar",
        ),
        (
            "type-mismatch",
            "const at = { year: n, month: n, day: n, timeZone: s }; const x = Temporal.Duration.from(s).total({ unit: \"day\", relativeTo: at });",
            "a date with a time zone is a `Temporal.ZonedDateTime`",
        ),
        (
            "object-spread",
            "const at = { month: n, monthCode: s }; const x = d.with({ ...at });",
            "a month is its number",
        ),
        (
            "every-field",
            "const x = Temporal.PlainDate.from({ year: n, month: 1 });",
            "`day`",
        ),
        (
            "comparable-values",
            "const x: Temporal.PlainDate | null = n > 0 ? d : null; const y = x === d;",
            "test for `null` first",
        ),
        (
            "destructure-names",
            "const { year, ...rest } = d;",
            "no fields to take",
        ),
    ];
    for (rule, code, says) in cases {
        let e = first(&body(code));
        assert_eq!(e.rule, Some(rule), "{}: {code}", e.msg);
        assert!(e.msg.contains(says), "{}: {code}", e.msg);
        assert!(e.line > 0 && e.file.is_none(), "{code}: {e:?}");
    }
}

#[test]
fn fields_that_a_date_does_not_need_are_left_alone() {
    let src = body(
        "const at = { year: n, month: n, day: n, timeZone: s, title: s }; const x = Temporal.PlainDate.from(at); const y = Temporal.ZonedDateTime.from({ ...at });",
    );
    assert!(compile(&src).is_ok());
}

#[test]
fn a_date_crosses_to_the_host_and_asks_it_nothing() {
    for kind in DateKind::ALL {
        let ty = format!("Temporal.{}", kind.name());
        let src = format!(
            "export function f(d: {ty}): {ty} {{ return d; }}\nexport function g(d: {ty}): string {{ return `${{d}}`; }}"
        );
        let out = compile(&src).unwrap_or_else(|e| panic!("{ty}: {e}"));
        let func = &out.interface.exports[0].func;
        assert_eq!(func.params[0].ty, Wit::Date(kind));
        assert_eq!(func.result, Some(Wit::Date(kind)));
        assert_eq!(imports(&src), [""; 0], "{ty}");
    }
}

#[test]
fn a_name_of_the_program_hides_it() {
    for src in [
        "const Temporal = 3;\nexport function f(): i64 { return Temporal; }",
        "type PlainDate = { a: i64 };\nexport function f(p: PlainDate): i64 { return p.a; }",
        "class Duration { a: i64 = 2; }\nexport function f(): i64 { return new Duration().a + Temporal.Duration.from(\"P1D\").days; }",
        "type Date = { a: i64 };\nexport function f(p: Date): i64 { return p.a; }",
    ] {
        assert!(compile(src).is_ok(), "{src}");
    }
}

#[test]
fn only_what_needs_the_host_asks_it() {
    let plain = "export function f(s: string): string { return Temporal.PlainDate.from(s).add({ days: 1 }).toString(); }";
    assert_eq!(imports(plain), [""; 0]);
    let now = "export function f(): i64 { return Temporal.Now.instant().epochMilliseconds; }";
    assert_eq!(imports(now), ["Temporal.now"]);
    let zoned = "export function f(s: string): string { const z = Temporal.ZonedDateTime.from(s); return `${Temporal.Now.plainDateISO()} ${z.getTimeZoneTransition(\"next\")}`; }";
    assert_eq!(
        imports(&zoned.replace(
            "${z.getTimeZoneTransition(\"next\")}",
            "${z.getTimeZoneTransition(\"next\") !== null}"
        )),
        HOST
    );
}

#[test]
fn a_world_without_a_clock_refuses_now() {
    let src =
        "\n  export function f(): i64 {\n  return Temporal.Now.instant().epochMilliseconds;\n}";
    let world = World {
        open_exports: true,
        ..World::default()
    };
    let e = compile_for(src, &world).err().expect("no clock");
    assert_eq!(e.rule, Some("host-from-world"), "{}", e.msg);
    assert!(e.msg.contains("`Temporal.now`"), "{}", e.msg);
    assert_eq!((e.line, e.col), (3, 10));
}

#[test]
fn the_host_functions_have_these_types() {
    let src = "export function f(s: string): boolean { return Temporal.ZonedDateTime.from(s).getTimeZoneTransition(\"next\") !== null; }";
    let out = compile(src).unwrap_or_else(|e| panic!("{e:?}"));
    let func = |name: &str| {
        let item = out.interface.import(name);
        &item.unwrap_or_else(|| panic!("no {name}")).func
    };
    let zone = || Field::new("zone", Wit::String);
    let seconds = || Field::new("seconds", Wit::S64);
    let option = |t: Wit| Some(Wit::Option(Box::new(t)));
    assert_eq!(func(HOST[1]).params, [zone(), seconds()]);
    assert_eq!(func(HOST[1]).result, Some(Wit::S64));
    let forward = Field::new("forward", Wit::Bool);
    assert_eq!(func(HOST[3]).params, [zone(), seconds(), forward]);
    assert_eq!(func(HOST[3]).result, option(Wit::S64));
    assert_eq!(func(HOST[4]).params, [zone()]);
    assert_eq!(func(HOST[4]).result, option(Wit::String));
}
