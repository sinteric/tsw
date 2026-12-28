use jiff::civil::{Date, DateTime, Time};
use jiff::tz::{Offset, TimeZone};
use jiff::{SignedDuration, Span, SpanFieldwise, Timestamp, ZonedDateTime};
use tsw::{Class, DateKind, Kind, Wit};

use crate::abi::{Reader, Writer, not_wit};
use crate::error::Error;
use crate::val::Value;

const DAY: i64 = 86_400_000_000_000;
const EPOCH: Date = Date::constant(1970, 1, 1);

static COUNT: [Wit; 1] = [Wit::S64];
static MOMENT: [Wit; 2] = [Wit::S64, Wit::S64];
static ZONED: [Wit; 4] = [Wit::String, Wit::S64, Wit::S64, Wit::S64];
static COUNTS: [Wit; 10] = [const { Wit::S64 }; 10];

pub(crate) fn date_parts(kind: DateKind) -> &'static [Wit] {
    match kind {
        DateKind::PlainDate | DateKind::PlainTime => &COUNT,
        DateKind::PlainDateTime | DateKind::Instant => &MOMENT,
        DateKind::ZonedDateTime => &ZONED,
        DateKind::Duration => &COUNTS,
    }
}

fn past(what: &str, e: &jiff::Error) -> Error {
    Error::ty(format!("{what} that `jiff` does not hold: {e}"))
}

fn date_at(days: i64) -> Result<Date, Error> {
    SignedDuration::try_from_hours(days.saturating_mul(24))
        .map_or_else(
            || EPOCH.checked_add(SignedDuration::MAX),
            |d| EPOCH.checked_add(d),
        )
        .map_err(|e| past("a date", &e))
}

fn days_of(d: Date) -> i64 {
    d.duration_since(EPOCH).as_hours() / 24
}

fn in_a_day(ns: i64) -> Result<(), Error> {
    if (0..DAY).contains(&ns) {
        return Ok(());
    }
    Err(Error::ty(format!("{ns} nanoseconds is no time of a day")))
}

fn time_at(ns: i64) -> Result<Time, Error> {
    in_a_day(ns)?;
    Time::midnight()
        .checked_add(SignedDuration::from_nanos(ns))
        .map_err(|e| past("a time", &e))
}

fn ns_of(t: Time) -> Result<i64, Error> {
    i64::try_from(t.duration_since(Time::midnight()).as_nanos())
        .map_err(|_| Error::ty("a time out of range"))
}

fn instant_at(days: i64, ns: i64) -> Result<Timestamp, Error> {
    in_a_day(ns)?;
    Timestamp::from_nanosecond(i128::from(days) * i128::from(DAY) + i128::from(ns))
        .map_err(|e| past("an instant", &e))
}

fn instant_parts(t: Timestamp) -> Result<(i64, i64), Error> {
    let ns = t.as_nanosecond();
    let day = i128::from(DAY);
    let days = i64::try_from(ns.div_euclid(day));
    let rest = i64::try_from(ns.rem_euclid(day));
    days.ok()
        .zip(rest.ok())
        .ok_or_else(|| Error::ty("an instant out of range"))
}

fn zone_at(id: &str) -> Result<TimeZone, Error> {
    let unknown = || Error::ty(format!("`jiff` knows no time zone {id}"));
    let sign = match id.as_bytes().first() {
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return TimeZone::get(id).map_err(|_| unknown()),
    };
    let (hours, minutes) = id[1..].split_once(':').ok_or_else(unknown)?;
    let part = |s: &str| s.parse::<i32>().map_err(|_| unknown());
    let seconds = sign * (part(hours)? * 3600 + part(minutes)? * 60);
    Offset::from_seconds(seconds)
        .map(TimeZone::fixed)
        .map_err(|_| unknown())
}

fn zone_id(z: &ZonedDateTime) -> Result<String, Error> {
    if let Some(name) = z.time_zone().iana_name() {
        return Ok(name.to_owned());
    }
    let seconds = match z.time_zone().to_fixed_offset() {
        Ok(offset) if offset.seconds() % 60 == 0 => offset.seconds(),
        _ => {
            return Err(Error::ty(format!(
                "the time zone of {z} has neither a name nor an offset of whole minutes"
            )));
        }
    };
    let minutes = seconds.abs() / 60;
    let sign = if seconds < 0 { '-' } else { '+' };
    Ok(format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60))
}

fn span_of(c: [i64; 10]) -> Result<Span, Error> {
    let [
        years,
        months,
        weeks,
        days,
        hours,
        minutes,
        seconds,
        milliseconds,
        microseconds,
        nanoseconds,
    ] = c;
    Span::new()
        .try_years(years)
        .and_then(|s| s.try_months(months))
        .and_then(|s| s.try_weeks(weeks))
        .and_then(|s| s.try_days(days))
        .and_then(|s| s.try_hours(hours))
        .and_then(|s| s.try_minutes(minutes))
        .and_then(|s| s.try_seconds(seconds))
        .and_then(|s| s.try_milliseconds(milliseconds))
        .and_then(|s| s.try_microseconds(microseconds))
        .and_then(|s| s.try_nanoseconds(nanoseconds))
        .map_err(|e| past("a duration", &e))
}

fn counts(s: &Span) -> [i64; 10] {
    [
        i64::from(s.get_years()),
        i64::from(s.get_months()),
        i64::from(s.get_weeks()),
        i64::from(s.get_days()),
        i64::from(s.get_hours()),
        s.get_minutes(),
        s.get_seconds(),
        s.get_milliseconds(),
        s.get_microseconds(),
        s.get_nanoseconds(),
    ]
}

fn is(w: &Wit, kind: DateKind) -> Result<(), Error> {
    match w {
        Wit::Date(k) if *k == kind => Ok(()),
        w => Err(not_wit(kind.name(), w)),
    }
}

impl Reader<'_, '_> {
    fn date_parts<const N: usize>(
        &mut self,
        w: &Wit,
        kind: DateKind,
    ) -> Result<(String, [i64; N]), Error> {
        is(w, kind)?;
        let mut text = String::new();
        let mut counts = Vec::with_capacity(N);
        self.parts(date_parts(kind), |w, r| {
            match w {
                Wit::String => text = r.string(w)?,
                w => counts.push(r.s64(w)?),
            }
            Ok(())
        })?;
        let counts = <[i64; N]>::try_from(counts);
        Ok((
            text,
            counts.map_err(|_| Error::ty("a date of another length"))?,
        ))
    }

    pub fn plain_date(&mut self, w: &Wit) -> Result<Date, Error> {
        let (_, [days]) = self.date_parts(w, DateKind::PlainDate)?;
        date_at(days)
    }

    pub fn plain_time(&mut self, w: &Wit) -> Result<Time, Error> {
        let (_, [ns]) = self.date_parts(w, DateKind::PlainTime)?;
        time_at(ns)
    }

    pub fn plain_date_time(&mut self, w: &Wit) -> Result<DateTime, Error> {
        let (_, [days, ns]) = self.date_parts(w, DateKind::PlainDateTime)?;
        Ok(date_at(days)?.to_datetime(time_at(ns)?))
    }

    pub fn instant(&mut self, w: &Wit) -> Result<Timestamp, Error> {
        let (_, [days, ns]) = self.date_parts(w, DateKind::Instant)?;
        instant_at(days, ns)
    }

    pub fn zoned_date_time(&mut self, w: &Wit) -> Result<ZonedDateTime, Error> {
        let (zone, [days, ns, _]) = self.date_parts(w, DateKind::ZonedDateTime)?;
        Ok(instant_at(days, ns)?.to_zoned_datetime(zone_at(&zone)?))
    }

    pub fn duration(&mut self, w: &Wit) -> Result<Span, Error> {
        let (_, counts) = self.date_parts(w, DateKind::Duration)?;
        span_of(counts)
    }
}

impl Writer<'_> {
    fn date_parts(
        &mut self,
        w: &Wit,
        kind: DateKind,
        zone: &str,
        counts: &[i64],
    ) -> Result<(), Error> {
        is(w, kind)?;
        let mut counts = counts.iter();
        self.parts(date_parts(kind), |w, wr| match w {
            Wit::String => wr.string(w, zone),
            w => wr.s64(w, counts.next().copied().unwrap_or_default()),
        })
    }

    pub fn plain_date(&mut self, w: &Wit, d: Date) -> Result<(), Error> {
        self.date_parts(w, DateKind::PlainDate, "", &[days_of(d)])
    }

    pub fn plain_time(&mut self, w: &Wit, t: Time) -> Result<(), Error> {
        self.date_parts(w, DateKind::PlainTime, "", &[ns_of(t)?])
    }

    pub fn plain_date_time(&mut self, w: &Wit, t: DateTime) -> Result<(), Error> {
        let parts = [days_of(t.date()), ns_of(t.time())?];
        self.date_parts(w, DateKind::PlainDateTime, "", &parts)
    }

    pub fn instant(&mut self, w: &Wit, t: Timestamp) -> Result<(), Error> {
        let (days, ns) = instant_parts(t)?;
        self.date_parts(w, DateKind::Instant, "", &[days, ns])
    }

    pub fn zoned_date_time(&mut self, w: &Wit, z: &ZonedDateTime) -> Result<(), Error> {
        let (days, ns) = instant_parts(z.timestamp())?;
        let parts = [days, ns, i64::from(z.offset().seconds())];
        self.date_parts(w, DateKind::ZonedDateTime, &zone_id(z)?, &parts)
    }

    pub fn duration(&mut self, w: &Wit, s: &Span) -> Result<(), Error> {
        self.date_parts(w, DateKind::Duration, "", &counts(s))
    }
}

macro_rules! date {
    ($t:ty, $kind:ident, $m:ident, | $x:ident | $given:expr, | $y:ident | $made:expr) => {
        impl Value for $t {
            fn wit() -> Wit {
                Wit::Date(DateKind::$kind)
            }

            fn takes(kind: &Kind<'_>) -> bool {
                kind.class() == Class::Date(DateKind::$kind)
            }

            fn lift(r: &mut Reader<'_, '_>, w: &Wit) -> Result<Self, Error> {
                r.$m(w).map(|$y| $made)
            }

            fn lower(&self, w: &Wit, wr: &mut Writer<'_>) -> Result<(), Error> {
                let $x = self;
                wr.$m(w, $given)
            }
        }
    };
}

date!(Date, PlainDate, plain_date, |x| *x, |y| y);
date!(Time, PlainTime, plain_time, |x| *x, |y| y);
date!(DateTime, PlainDateTime, plain_date_time, |x| *x, |y| y);
date!(Timestamp, Instant, instant, |x| *x, |y| y);
date!(ZonedDateTime, ZonedDateTime, zoned_date_time, |x| x, |y| y);
date!(Span, Duration, duration, |x| x, |y| y);
date!(SpanFieldwise, Duration, duration, |x| &x.0, |y| y
    .fieldwise());
