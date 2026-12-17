//! `Time` and date/time helpers, mirroring `core/os/time.cpp`.

use crate::variant::{Dictionary, Variant};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MONTH_DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

pub fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn get_days_in_month(month: i64, leap_year: bool) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap_year {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// A civil date/time (`Time::DateTime`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateTime {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's algorithm,
/// which is exact for the proleptic Gregorian calendar.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (year, month, day) → days since 1970-01-01.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Unix timestamp → UTC date/time.
pub fn datetime_from_unix_time(seconds: i64) -> DateTime {
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    DateTime {
        year,
        month,
        day,
        hour: rem / 3600,
        minute: (rem % 3600) / 60,
        second: rem % 60,
    }
}

/// Date/time → Unix timestamp (UTC).
pub fn unix_time_from_datetime(dt: DateTime) -> i64 {
    days_from_civil(dt.year, dt.month, dt.day) * 86_400
        + dt.hour * 3600
        + dt.minute * 60
        + dt.second
}

/// 0 = Sunday … 6 = Saturday, matching `Time::Weekday`.
pub fn weekday_from_unix_time(seconds: i64) -> i64 {
    (seconds.div_euclid(86_400) + 4).rem_euclid(7)
}

pub fn get_ticks_usec() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

pub fn get_ticks_msec() -> u64 {
    get_ticks_usec() / 1000
}

pub fn get_unix_time_from_system() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Local time offset in seconds from UTC, via `localtime_r`.
pub fn local_offset_seconds(unix_seconds: i64) -> i64 {
    #[cfg(unix)]
    unsafe {
        let t = unix_seconds as libc::time_t;
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return 0;
        }
        #[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
        {
            tm.tm_gmtoff as i64
        }
        #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
        {
            0
        }
    }
    #[cfg(not(unix))]
    {
        let _ = unix_seconds;
        0
    }
}

pub fn local_datetime(unix_seconds: i64) -> DateTime {
    datetime_from_unix_time(unix_seconds + local_offset_seconds(unix_seconds))
}

fn pad(value: i64, width: usize) -> String {
    format!("{value:0width$}")
}

impl DateTime {
    pub fn to_dictionary(self) -> Dictionary {
        let dict = Dictionary::new();
        dict.insert(Variant::String(crate::string::GString::from_utf8("year")), Variant::Int(self.year));
        dict.insert(Variant::String(crate::string::GString::from_utf8("month")), Variant::Int(self.month));
        dict.insert(Variant::String(crate::string::GString::from_utf8("day")), Variant::Int(self.day));
        dict.insert(Variant::String(crate::string::GString::from_utf8("hour")), Variant::Int(self.hour));
        dict.insert(Variant::String(crate::string::GString::from_utf8("minute")), Variant::Int(self.minute));
        dict.insert(Variant::String(crate::string::GString::from_utf8("second")), Variant::Int(self.second));
        dict
    }

    pub fn from_dictionary(dict: &Dictionary) -> Option<Self> {
        let get = |key: &str| -> Option<i64> {
            dict.get(&Variant::String(crate::string::GString::from_utf8(key)))
                .map(|v| v.as_int())
        };
        Some(Self {
            year: get("year")?,
            month: get("month")?,
            day: get("day")?,
            hour: get("hour").unwrap_or(0),
            minute: get("minute").unwrap_or(0),
            second: get("second").unwrap_or(0),
        })
    }

    /// ISO 8601 `YYYY-MM-DDTHH:MM:SS`.
    pub fn to_iso8601(self) -> String {
        format!(
            "{}-{}-{}T{}:{}:{}",
            pad(self.year, 4),
            pad(self.month, 2),
            pad(self.day, 2),
            pad(self.hour, 2),
            pad(self.minute, 2),
            pad(self.second, 2)
        )
    }
}

/// Parses `YYYY-MM-DDTHH:MM:SS` (and the space-separated variant).
pub fn parse_iso8601(text: &str) -> Option<DateTime> {
    let text = text.trim();
    let mut parts = text.split(['T', ' ']);
    let date = parts.next()?;
    let time = parts.next().unwrap_or("00:00:00");
    let mut d = date.split('-');
    let year: i64 = d.next()?.parse().ok()?;
    let month: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    let mut t = time.split(':');
    let hour: i64 = t.next()?.parse().ok()?;
    let minute: i64 = t.next().unwrap_or("0").parse().ok()?;
    let second: i64 = t.next().unwrap_or("0").parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    Some(DateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

/// `Time.get_offset_string_from_offset_minutes`.
pub fn offset_string_from_minutes(minutes: i64) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let abs = minutes.abs();
    format!("{sign}{:02}:{:02}", abs / 60, abs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_conversions_roundtrip() {
        for days in [-1_000_000, -719_468, -1, 0, 1, 10_957, 19_723, 1_000_000] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days, "days {days} -> {y}-{m}-{d}");
        }
    }

    #[test]
    fn known_dates() {
        // 1970-01-01 00:00:00 UTC
        assert_eq!(
            datetime_from_unix_time(0),
            DateTime { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 }
        );
        // 2000-02-29 12:34:56 UTC
        assert_eq!(
            datetime_from_unix_time(951_827_696),
            DateTime { year: 2000, month: 2, day: 29, hour: 12, minute: 34, second: 56 }
        );
        assert_eq!(weekday_from_unix_time(0), 4, "1970-01-01 was a Thursday");
        assert_eq!(unix_time_from_datetime(DateTime { year: 2000, month: 2, day: 29, hour: 12, minute: 34, second: 56 }), 951_827_696);
    }

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(is_leap_year(2000));
        assert!(!is_leap_year(1900));
        assert!(is_leap_year(2024));
        assert_eq!(get_days_in_month(2, true), 29);
        assert_eq!(get_days_in_month(2, false), 28);
        assert_eq!(get_days_in_month(4, false), 30);
        assert_eq!(get_days_in_month(12, false), 31);
        assert_eq!(get_days_in_month(13, false), 0);
    }

    #[test]
    fn iso8601_roundtrip() {
        let dt = DateTime { year: 2026, month: 12, day: 17, hour: 7, minute: 5, second: 9 };
        assert_eq!(dt.to_iso8601(), "2026-12-17T07:05:09");
        assert_eq!(parse_iso8601("2026-12-17T07:05:09"), Some(dt));
        assert_eq!(parse_iso8601("2026-12-17 07:05:09"), Some(dt));
        assert_eq!(parse_iso8601("2026-13-17T07:05:09"), None);
        assert_eq!(parse_iso8601("garbage"), None);
    }

    #[test]
    fn dictionary_roundtrip() {
        let dt = DateTime { year: 1999, month: 3, day: 31, hour: 23, minute: 59, second: 1 };
        let dict = dt.to_dictionary();
        assert_eq!(DateTime::from_dictionary(&dict), Some(dt));
        assert_eq!(dict.get(&Variant::String(crate::string::GString::from_utf8("year"))), Some(Variant::Int(1999)));
    }

    #[test]
    fn offset_strings() {
        assert_eq!(offset_string_from_minutes(0), "+00:00");
        assert_eq!(offset_string_from_minutes(330), "+05:30");
        assert_eq!(offset_string_from_minutes(-480), "-08:00");
    }

    #[test]
    fn ticks_are_monotonic_enough() {
        let a = get_ticks_usec();
        let b = get_ticks_usec();
        assert!(b >= a);
        assert!(get_ticks_msec() > 0);
        assert!(get_unix_time_from_system() > 1_700_000_000.0);
    }
}
