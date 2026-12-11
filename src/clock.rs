//! Time helpers: "now", the timestamp formats mund writes, and "3d ago" style
//! relative times. Everything is local time; mund is a personal tool.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// Current local time.
///
/// Tests set `MUND_NOW` (an RFC 3339 timestamp) so output is deterministic.
pub fn now() -> ZonedDateTime {
    // `if let ... && let ...` chains two pattern matches; both must succeed.
    if let Ok(s) = std::env::var("MUND_NOW")
        && let Ok(ts) = s.parse::<Timestamp>()
    {
        return ts.to_zoned_datetime(TimeZone::system());
    }

    ZonedDateTime::now()
}

/// Log entry headings: `2026-12-10 15:42`.
pub fn log_stamp(z: &ZonedDateTime) -> String {
    z.strftime("%Y-%m-%d %H:%M").to_string()
}

/// The `updated:` frontmatter field: `2026-12-10T15:42:07-06:00`.
pub fn rfc3339(z: &ZonedDateTime) -> String {
    z.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// A plain date: `2026-12-10`. Used for `created:` and note filenames.
pub fn date(z: &ZonedDateTime) -> String {
    z.strftime("%Y-%m-%d").to_string()
}

/// Sortable and filename-safe: `2026-12-10-1542`. Used for captured thoughts.
pub fn file_stamp(z: &ZonedDateTime) -> String {
    z.strftime("%Y-%m-%d-%H%M").to_string()
}

/// Parses a log heading timestamp. Returns `None` if it doesn't look like one.
pub fn parse_log_stamp(s: &str) -> Option<DateTime> {
    // `.ok()` turns a `Result` into an `Option`, dropping the error details.
    DateTime::strptime("%Y-%m-%d %H:%M", s).ok()
}

/// Parses whatever a person might type into `updated:` by hand:
/// a full RFC 3339 timestamp, a datetime without offset, or just a date.
pub fn parse_loose(s: &str) -> Option<DateTime> {
    let s = s.trim();

    if let Ok(ts) = s.parse::<Timestamp>() {
        return Some(ts.to_zoned_datetime(TimeZone::system()).datetime());
    }

    if let Ok(dt) = s.parse::<DateTime>() {
        return Some(dt);
    }

    // A bare date counts as midnight that day.
    s.parse::<Date>()
        .ok()
        .map(|d| d.to_datetime(Time::midnight()))
}

/// Converts a file's modified time (from the OS) into local civil time.
pub fn from_system(t: std::time::SystemTime) -> Option<DateTime> {
    Timestamp::try_from(t)
        .ok()
        .map(|ts| ts.to_zoned_datetime(TimeZone::system()).datetime())
}

/// Human-friendly distance into the past: "today", "yesterday", "3d ago", "2w ago".
///
/// Counted in calendar days, which matches how people think about
/// "when did I last touch this" better than exact hours do.
pub fn relative(then: DateTime, now: &ZonedDateTime) -> String {
    let days = then
        .date()
        .until(now.date())
        .map(|span| span.get_days())
        .unwrap_or(0);

    // `match` arms with `if` guards are checked top to bottom.
    match days {
        d if d <= 0 => "today".into(),
        1 => "yesterday".into(),
        d if d < 14 => format!("{d}d ago"),
        d if d < 60 => format!("{}w ago", d / 7),
        d if d < 730 => format!("{}mo ago", d / 30),
        d => format!("{}y ago", d / 365),
    }
}
