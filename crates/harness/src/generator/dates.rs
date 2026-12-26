use std::fmt::Write as _;

use super::CELL;

struct Gen<'a> {
    bytes: &'a [u8],
    at: usize,
    out: String,
    fresh: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Date,
    Time,
    Both,
    Instant,
    Zoned,
    Length,
}

const KINDS: [Kind; 6] = [
    Kind::Date,
    Kind::Time,
    Kind::Both,
    Kind::Instant,
    Kind::Zoned,
    Kind::Length,
];

const HEAD: &str = r"function to(n: i64, count: i64): i64 {
  const rest = n % count;
  return rest < 0 ? rest + count : rest;
}

type Box<T> = { held: T; count: i64; last: T | null };

function boxed<T>(held: T, count: i64): Box<T> {
  return { held, count, last: count % 2 === 0 ? held : null };
}

";

impl Kind {
    fn class(self) -> &'static str {
        match self {
            Kind::Date => "Temporal.PlainDate",
            Kind::Time => "Temporal.PlainTime",
            Kind::Both => "Temporal.PlainDateTime",
            Kind::Instant => "Temporal.Instant",
            Kind::Zoned => "Temporal.ZonedDateTime",
            Kind::Length => "Temporal.Duration",
        }
    }

    fn local(self) -> &'static str {
        match self {
            Kind::Date => "date",
            Kind::Time => "time",
            Kind::Both => "both",
            Kind::Instant => "instant",
            Kind::Zoned => "zoned",
            Kind::Length => "length",
        }
    }

    fn texts(self) -> [&'static str; 3] {
        match self {
            Kind::Date => ["2026-01-31", "2024-02-29", "2025-12-31T23:59"],
            Kind::Time => ["09:30", "23:59:59.5", "2025-12-31T00:00:01"],
            Kind::Both => ["2026-03-08T02:30", "2024-02-29T00:00", "1999-12-31"],
            Kind::Instant => [
                "2026-03-08T06:59:59Z",
                "2025-11-02T01:30-05:00",
                "1970-01-01T00:00Z",
            ],
            Kind::Zoned => [
                "2026-03-07T02:30[America/New_York]",
                "2025-11-02T01:30-05:00[America/New_York]",
                "2026-01-31T00:00[+09:00]",
            ],
            Kind::Length => ["P1M3D", "PT26H61M", "-P1DT1H"],
        }
    }

    fn numbers(self) -> &'static [&'static str] {
        match self {
            Kind::Date => &[
                "year",
                "month",
                "day",
                "dayOfWeek",
                "dayOfYear",
                "daysInMonth",
            ],
            Kind::Time => &["hour", "minute", "second", "millisecond"],
            Kind::Both => &["year", "day", "hour", "minute", "daysInMonth", "daysInYear"],
            Kind::Instant => &["epochMilliseconds"],
            Kind::Zoned => &[
                "month",
                "hour",
                "daysInMonth",
                "offsetNanoseconds",
                "epochMilliseconds",
            ],
            Kind::Length => &["days", "hours", "minutes", "sign"],
        }
    }
}

pub fn generate_dates(bytes: &[u8]) -> String {
    let mut g = Gen {
        bytes,
        at: 0,
        out: format!("{HEAD}{CELL}"),
        fresh: 0,
    };
    for k in 0..=g.pick(2) {
        g.function(k);
    }
    g.out
}

impl Gen<'_> {
    fn pick(&mut self, n: usize) -> usize {
        let b = self.bytes.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        usize::from(b) % n.max(1)
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.pick(of.len())]
    }

    fn name(&mut self, prefix: &str) -> String {
        self.fresh += 1;
        format!("{prefix}{}", self.fresh)
    }

    fn line(&mut self, depth: usize, text: &str) {
        let _ = writeln!(self.out, "{}{text}", "  ".repeat(depth));
    }

    fn function(&mut self, k: usize) {
        let _ = writeln!(self.out, "export function f{k}(i: i64, j: i64): string {{");
        self.line(1, "let out = \"\";");
        for kind in KINDS {
            let text = self.one(&kind.texts());
            let (local, class) = (kind.local(), kind.class());
            self.line(1, &format!("let {local} = {class}.from(\"{text}\");"));
        }
        for _ in 0..3 + self.pick(8) {
            self.stmt("j", 1);
        }
        for kind in KINDS {
            self.line(1, &format!("out += ` ${{{}}}`;", kind.local()));
        }
        self.out.push_str("  return out;\n}\n\n");
    }

    fn length(&mut self, kind: Kind, n: &str) -> String {
        if kind != Kind::Length && self.pick(4) == 0 {
            return if kind == Kind::Instant {
                "{ minutes: length.minutes }".to_owned()
            } else {
                "length".to_owned()
            };
        }
        let units: &[&str] = match kind {
            Kind::Time | Kind::Instant | Kind::Length => &["hours", "minutes", "seconds"],
            _ => &["years", "months", "weeks", "days", "hours"],
        };
        let first = self.pick(units.len());
        let mut all = vec![format!("{}: to({n}, 40)", units[first])];
        if first + 1 < units.len() && self.pick(2) == 0 {
            all.push(format!("{}: {}", units[first + 1], self.pick(90)));
        }
        format!("{{ {} }}", all.join(", "))
    }

    fn with(&mut self, kind: Kind, n: &str) -> String {
        let fields: &[(&str, usize)] = match kind {
            Kind::Date => &[("month", 12), ("day", 31), ("year", 99)],
            Kind::Time => &[("hour", 24), ("minute", 60)],
            Kind::Both | Kind::Zoned => &[("day", 31), ("hour", 24), ("minute", 60)],
            Kind::Length | Kind::Instant => &[("hours", 60), ("minutes", 90)],
        };
        let (field, count) = self.one(fields);
        let from = usize::from(!matches!(field, "hour" | "minute"));
        format!("{{ {field}: {from} + to({n}, {count}) }}")
    }

    fn made(&mut self, kind: Kind, n: &str) -> String {
        let on = kind.local();
        match self.pick(7) {
            6 => format!("cell({on}).get()"),
            0 => {
                let text = self.one(&kind.texts());
                format!("{}.from(\"{text}\")", kind.class())
            }
            1 if kind != Kind::Instant => format!("{on}.with({})", self.with(kind, n)),
            1 | 2 => self.other(kind),
            3 => format!("{on}.subtract({})", self.length(kind, n)),
            _ => format!("{on}.add({})", self.length(kind, n)),
        }
    }

    fn other(&mut self, kind: Kind) -> String {
        let from: &[&str] = match kind {
            Kind::Date => &["both.toPlainDate()", "zoned.toPlainDate()"],
            Kind::Time => &["both.toPlainTime()", "zoned.toPlainTime()"],
            Kind::Both => &[
                "date.toPlainDateTime(time)",
                "date.toPlainDateTime()",
                "zoned.toPlainDateTime()",
            ],
            Kind::Instant => &["zoned.toInstant()", "Temporal.Now.instant()"],
            Kind::Zoned => &[
                "instant.toZonedDateTimeISO(\"America/New_York\")",
                "both.toZonedDateTime(\"America/New_York\")",
                "date.toZonedDateTime({ timeZone: \"America/New_York\", plainTime: time })",
                "zoned.withTimeZone(\"UTC\")",
                "zoned.startOfDay()",
            ],
            Kind::Length => &["length.negated()", "length.abs()", "time.until(\"12:00\")"],
        };
        self.one(from).to_owned()
    }

    fn like(&mut self, kind: Kind, n: &str) -> String {
        match (self.pick(4), kind) {
            (0, _) => format!("\"{}\"", self.one(&kind.texts())),
            (1, Kind::Date) => format!("{{ year: 2020, month: 1 + to({n}, 12), day: 9 }}"),
            (1, Kind::Time) => format!("{{ hour: to({n}, 24) }}"),
            (1, Kind::Both) => {
                format!("{{ year: 2021, month: 2, day: 1 + to({n}, 28), hour: 5 }}")
            }
            (2, Kind::Date) => "both".to_owned(),
            (2, Kind::Both) => "date".to_owned(),
            (2, Kind::Instant) => "zoned".to_owned(),
            _ => kind.local().to_owned(),
        }
    }

    fn apart(&mut self, kind: Kind, n: &str) -> String {
        let of = self.like(kind, n);
        let way = self.one(&["until", "since"]);
        let units: &[&str] = match kind {
            Kind::Date => &["year", "month", "week", "day"],
            Kind::Time | Kind::Instant => &["hour", "minute", "second"],
            _ => &["month", "day", "hour"],
        };
        let how = match self.pick(3) {
            0 => String::new(),
            1 => format!(", {{ largestUnit: \"{}\" }}", self.one(units)),
            _ => {
                let small = self.one(units);
                format!(
                    ", {{ largestUnit: \"{}\", smallestUnit: \"{small}\", roundingMode: \"halfExpand\" }}",
                    units[0]
                )
            }
        };
        format!("{}.{way}({of}{how})", kind.local())
    }

    fn read(&mut self, n: &str) -> String {
        let kind = self.one(&KINDS);
        let on = kind.local();
        match self.pick(5) {
            0 | 1 => format!("{on}.{}", self.one(kind.numbers())),
            2 if kind != Kind::Length => self.apart(kind, n),
            3 if kind != Kind::Length => format!("{on}.equals({})", self.like(kind, n)),
            4 if kind != Kind::Length => {
                let of = self.like(kind, n);
                format!("{}.compare({on}, {of})", kind.class())
            }
            _ => on.to_owned(),
        }
    }

    fn stmt(&mut self, n: &str, d: usize) {
        match self.pick(if d < 3 { 11 } else { 7 }) {
            0..=2 => {
                let kind = self.one(&KINDS);
                let made = self.made(kind, n);
                self.line(d, &format!("{} = {made};", kind.local()));
            }
            3..=5 => {
                let read = self.read(n);
                self.line(d, &format!("out += `|${{{read}}}`;"));
            }
            6 => self.fields(d),
            7 => self.list(n, d),
            8 => self.held(n, d),
            9 => {
                let i = self.name("i");
                let times = 2 + self.pick(5);
                self.line(d, &format!("for (let {i} = 0; {i} < {times}; {i}++) {{"));
                for _ in 0..1 + self.pick(2) {
                    self.stmt(&i, d + 1);
                }
                self.line(d, "}");
            }
            _ => {
                let kind = self.one(&KINDS[..5]);
                let of = self.like(kind, n);
                let class = kind.class();
                let test = format!("{class}.compare({}, {of}) < 0", kind.local());
                self.line(d, &format!("if ({test}) {{"));
                self.stmt(n, d + 1);
                self.line(d, "} else {");
                self.stmt(n, d + 1);
                self.line(d, "}");
            }
        }
    }

    fn fields(&mut self, d: usize) {
        let kind = self.one(&KINDS);
        let field = self.one(kind.numbers());
        let took = self.name("v");
        self.line(
            d,
            &format!("const {{ {field}: {took} }} = {};", kind.local()),
        );
        self.line(d, &format!("out += ` ${{{took}}}`;"));
    }

    fn list(&mut self, n: &str, d: usize) {
        let kind = self.one(&KINDS[..5]);
        let (xs, on, class) = (self.name("xs"), kind.local(), kind.class());
        let (a, b) = (self.made(kind, n), self.made(kind, "k"));
        self.line(d, &format!("const {xs} = [{on}, {a}];"));
        let more = format!("for (let k = 0; k < 4; k++) {xs}.push({b});");
        self.line(d, &more);
        let sorted = format!("{xs}.sort((a, b) => {class}.compare(a, b))");
        self.line(
            d,
            &format!("out += ` ${{{sorted}.map((x) => `${{x}}`).join()}}`;"),
        );
        let first = format!("{on} = {xs}[to({n}, 6)] ?? {on};");
        self.line(d, &first);
    }

    fn held(&mut self, n: &str, d: usize) {
        let kind = self.one(&KINDS);
        let (b, on) = (self.name("b"), kind.local());
        let field = self.one(kind.numbers());
        let made = format!("boxed({on}, {n})");
        let made = if self.pick(3) == 0 {
            format!("cell({made}).get()")
        } else {
            made
        };
        self.line(d, &format!("const {b} = {made};"));
        let made = self.made(kind, n);
        self.line(d, &format!("{on} = {made};"));
        self.line(
            d,
            &format!("out += ` ${{{b}.held}} ${{{b}.last?.{field} ?? -1}} ${{{b}.last?.toString() ?? \"none\"}}`;"),
        );
    }
}
