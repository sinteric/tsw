use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::canon::{Read, Val};

pub(crate) const NOW: i64 = 1_772_964_123_456_789_012;
pub(crate) const ZONE: &str = "America/New_York";

fn zone(name: &str) -> Option<TimeZone> {
    TimeZone::get(name).ok()
}

fn offset(name: &str, seconds: i64) -> Option<i64> {
    let at = Timestamp::from_second(seconds).ok()?;
    Some(i64::from(zone(name)?.to_offset(at).seconds()))
}

fn transition(name: &str, seconds: i64, forward: bool) -> Option<i64> {
    let zone = zone(name)?;
    let at = Timestamp::from_second(seconds).ok()?;
    let before = |t: Timestamp| {
        let last = Timestamp::from_second(t.as_second() - 1).ok()?;
        Some(zone.to_offset(last))
    };
    let changes = |t: &Timestamp| before(*t).is_some_and(|b| b != zone.to_offset(*t));
    let found = if forward {
        zone.following(at).map(|t| t.timestamp()).find(changes)
    } else {
        zone.preceding(at).map(|t| t.timestamp()).find(changes)
    };
    found.map(Timestamp::as_second)
}

pub(crate) fn answer(name: &str, vals: &[Val]) -> Option<Val> {
    let some = |x: Option<i64>| Val::Option(x.map(|x| Box::new(Val::S64(x))));
    let text = vals.first().map_or("", Val::text);
    let seconds = vals.get(1).map_or(0, Val::s64);
    Some(match name {
        "now" => Val::S64(NOW),
        "timeZone" => Val::String(ZONE.to_owned()),
        "zoneName" => Val::Option(
            zone(text)
                .and_then(|z| Some(Box::new(Val::String(z.iana_name()?.to_owned())))),
        ),
        "offset" => Val::S64(offset(text, seconds)?),
        "transition" => {
            let forward = matches!(vals.get(2), Some(Val::Bool(true)));
            some(transition(text, seconds, forward))
        }
        _ => return None,
    })
}
