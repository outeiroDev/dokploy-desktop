//! Port de `formatDistanceToNow(date, { addSuffix: true })` de date-fns (locale en-US),
//! que Dokploy usa para as datas relativas ("about 4 hours ago").

use chrono::{DateTime, Datelike, Local, Utc};

const MINUTES_IN_DAY: f64 = 1440.;
const MINUTES_IN_MONTH: f64 = 43200.;

pub fn format_distance_to_now(date: DateTime<Utc>) -> String {
    format_distance(date, Utc::now())
}

/// `new Date(date).toLocaleString()` (locale en-US, hora local).
pub fn to_locale_string(date: DateTime<Utc>) -> String {
    date.with_timezone(&Local).format("%-m/%-d/%Y, %-I:%M:%S %p").to_string()
}

/// `format(date, "PPpp")` de date-fns (en-US): "Dec 4, 2026, 4:27:29 PM".
pub fn format_pppp(date: DateTime<Utc>) -> String {
    date.with_timezone(&Local).format("%b %-d, %Y, %-I:%M:%S %p").to_string()
}

pub fn format_distance(date: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let past = date <= now;
    let (earlier, later) = if past { (date, now) } else { (now, date) };
    let seconds = (later - earlier).num_milliseconds() as f64 / 1000.;
    let minutes = (seconds / 60.).round();

    let text = if minutes < 2. {
        if minutes == 0. {
            "less than a minute".to_string()
        } else {
            "1 minute".to_string()
        }
    } else if minutes < 45. {
        format!("{minutes} minutes")
    } else if minutes < 90. {
        "about 1 hour".to_string()
    } else if minutes < MINUTES_IN_DAY {
        plural("about ", (minutes / 60.).round(), "hour")
    } else if minutes < 2520. {
        "1 day".to_string()
    } else if minutes < MINUTES_IN_MONTH {
        plural("", (minutes / MINUTES_IN_DAY).round(), "day")
    } else if minutes < 2. * MINUTES_IN_MONTH {
        plural("about ", (minutes / MINUTES_IN_MONTH).round(), "month")
    } else {
        let months = difference_in_months(earlier, later);
        if months < 12 {
            plural("", (minutes / MINUTES_IN_MONTH).round(), "month")
        } else {
            let years = (months / 12) as f64;
            match months % 12 {
                0..3 => plural("about ", years, "year"),
                3..9 => plural("over ", years, "year"),
                _ => plural("almost ", years + 1., "year"),
            }
        }
    };

    if past { format!("{text} ago") } else { format!("in {text}") }
}

fn plural(prefix: &str, n: f64, unit: &str) -> String {
    if n == 1. {
        format!("{prefix}1 {unit}")
    } else {
        format!("{prefix}{n} {unit}s")
    }
}

/// `differenceInMonths`: meses de calendario completos.
fn difference_in_months(earlier: DateTime<Utc>, later: DateTime<Utc>) -> i32 {
    let mut months = (later.year() - earlier.year()) * 12 + later.month() as i32 - earlier.month() as i32;
    if (later.day(), later.time()) < (earlier.day(), earlier.time()) {
        months -= 1;
    }
    months.max(0)
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};

    use super::format_distance;

    #[test]
    fn like_date_fns() {
        let now = Utc.with_ymd_and_hms(2026, 12, 4, 16, 0, 0).unwrap();
        let ago = |d: Duration| format_distance(now - d, now);
        assert_eq!(ago(Duration::seconds(10)), "less than a minute ago");
        assert_eq!(ago(Duration::seconds(60)), "1 minute ago");
        assert_eq!(ago(Duration::minutes(30)), "30 minutes ago");
        assert_eq!(ago(Duration::minutes(60)), "about 1 hour ago");
        assert_eq!(ago(Duration::hours(4)), "about 4 hours ago");
        assert_eq!(ago(Duration::hours(30)), "1 day ago");
        assert_eq!(ago(Duration::days(5)), "5 days ago");
        assert_eq!(ago(Duration::days(40)), "about 1 month ago");
        assert_eq!(ago(Duration::days(100)), "3 months ago");
        assert_eq!(ago(Duration::days(400)), "about 1 year ago");
        assert_eq!(format_distance(now + Duration::hours(2), now), "in about 2 hours");
    }
}
