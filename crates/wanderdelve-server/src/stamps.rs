//! Moments as the save file and Rails keep them: RFC 3339 in UTC, as Go's time.Time marshals,
//! 2027-01-02T03:04:05.5Z.

use wanderdelve_combat::Time;

const DAY: i64 = 86_400;

/// Now, stamped.
pub fn now() -> String {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    stamp(Time(i64::try_from(since.as_nanos()).unwrap_or(i64::MAX)))
}

/// A moment as RFC 3339 in UTC, with as many places of a second as it needs.
pub fn stamp(t: Time) -> String {
    let (secs, nanos) = (t.0.div_euclid(1_000_000_000), t.0.rem_euclid(1_000_000_000));
    let (y, m, d) = civil_from_days(secs.div_euclid(DAY));
    let s = secs.rem_euclid(DAY);
    let mut out = format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        s / 3600,
        s / 60 % 60,
        s % 60
    );
    if nanos > 0 {
        out += format!(".{nanos:09}").trim_end_matches('0');
    }
    out + "Z"
}

/// The moment an RFC 3339 stamp names, with any offset, or None for one it can't read.
pub fn parse_stamp(s: &str) -> Option<Time> {
    let b = s.as_bytes();
    let num = |from: usize, len: usize| -> Option<i64> {
        let part = s.get(from..from + len)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b't' | b' ') {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (h, mi, sec) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    let mut at = 19;
    let mut nanos = 0i64;
    if b.get(at) == Some(&b'.') {
        let digits = s[at + 1..].bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let frac = &s[at + 1..at + 1 + digits.min(9)];
        nanos = frac.parse::<i64>().ok()? * 10i64.pow(9 - frac.len() as u32);
        at += 1 + digits;
    }
    let offset = match b.get(at)? {
        b'Z' | b'z' if at + 1 == b.len() => 0,
        sign @ (b'+' | b'-') if at + 6 == b.len() => {
            let off = num(at + 1, 2)? * 3600 + num(at + 4, 2)? * 60;
            if *sign == b'+' { off } else { -off }
        }
        _ => return None,
    };
    let secs = days_from_civil(y, mo, d) * DAY + h * 3600 + mi * 60 + sec - offset;
    Some(Time(secs * 1_000_000_000 + nanos))
}

/// The proleptic Gregorian date of a count of days since 1970-01-01 (Howard Hinnant's
/// civil_from_days).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The days since 1970-01-01 of a proleptic Gregorian date (days_from_civil).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_come_back_as_they_went() {
        let t = Time(1_798_772_645_500_000_000);
        assert_eq!(stamp(t), "2027-01-01T03:04:05.5Z");
        assert_eq!(parse_stamp(&stamp(t)), Some(t));
        assert_eq!(stamp(Time(0)), "1970-01-01T00:00:00Z");
        assert_eq!(
            parse_stamp("2027-01-01T05:04:05.5+02:00"),
            Some(t),
            "an offset counts"
        );
        assert_eq!(
            parse_stamp("2000-02-29T00:00:00Z"),
            Some(Time(951_782_400_000_000_000))
        );
        assert_eq!(parse_stamp("yesterday"), None);
        assert_eq!(parse_stamp("2027-01-01T03:04:05"), None);
    }
}
