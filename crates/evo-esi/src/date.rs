//! HTTP dates (`Expires: Sat, 26 Dec 2026 15:30:51 GMT`) as seconds since the epoch, without a calendar crate.

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];

/// days from 1970-01-01 to a civil date (Howard Hinnant's algorithm)
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// the IMF-fixdate form, the one ESI sends; anything else is `None`
pub fn parse_http_date(s: &str) -> Option<u64> {
    let s = s.trim();
    let (day_name, rest) = s.split_once(", ")?;
    let mut p = rest.split(' ');
    let (d, mon, y, hms, zone) = (p.next()?, p.next()?, p.next()?, p.next()?, p.next()?);
    if p.next().is_some() || zone != "GMT" || d.len() != 2 || y.len() != 4 {
        return None;
    }
    let (d, y): (i64, i64) = (d.parse().ok()?, y.parse().ok()?);
    let m = MONTHS.iter().position(|x| *x == mon)? as i64 + 1;
    let mut t = hms.split(':');
    let (h, mi, sec): (i64, i64, i64) = (t.next()?.parse().ok()?, t.next()?.parse().ok()?, t.next()?.parse().ok()?);
    if t.next().is_some() || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 || hms.len() != 8 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    // the date has to be a real one: February 30th names no day
    if civil_from_days(days) != (y, m, d) || DAYS[days.rem_euclid(7) as usize] != day_name {
        return None;
    }
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + sec).ok()
}

/// the same form, for tests and for answers the stand-in server gives
pub fn http_date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!("{}, {d:02} {} {y} {:02}:{:02}:{:02} GMT", DAYS[days.rem_euclid(7) as usize], MONTHS[m as usize - 1], rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(parse_http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784_111_777), "the example of the RFC");
        assert_eq!(parse_http_date("Sat, 26 Dec 2026 15:30:51 GMT"), Some(1_798_299_051));
        assert_eq!(parse_http_date("Tue, 29 Feb 2028 12:00:00 GMT"), Some(1_835_438_400), "a leap day");
    }

    #[test]
    fn it_round_trips_every_day_of_a_few_years() {
        for secs in (0..4_000_000_000u64).step_by(86_399 * 7 + 13) {
            assert_eq!(parse_http_date(&http_date(secs)), Some(secs), "{}", http_date(secs));
        }
    }

    #[test]
    fn what_is_not_a_date_is_not() {
        for bad in [
            "",
            "now",
            "26 Dec 2026",
            "Sat, 26 Dec 2026 15:30:51",
            "Sat, 26 Dec 2026 15:30:51 UTC",
            "Sun, 26 Dec 2026 15:30:51 GMT",
            "Sat, 30 Feb 2026 15:30:51 GMT",
            "Sat, 26 Dex 2026 15:30:51 GMT",
            "Sat, 26 Dec 2026 25:30:51 GMT",
            "Sat, 26 Dec 2026 15:61:51 GMT",
            "Sat, 6 Dec 2026 15:30:51 GMT",
            "Sat, 26 Dec 2026 15:30 GMT",
            "Sat, 26 Dec 2026 15:30:51 GMT extra",
            "Saturday, 26-Dec-26 15:30:51 GMT",
        ] {
            assert_eq!(parse_http_date(bad), None, "{bad:?}");
        }
    }
}
