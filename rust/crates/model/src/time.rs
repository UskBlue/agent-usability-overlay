//! Times are milliseconds since 1970, UTC. 0 stands for "never".
use std::time::{SystemTime, UNIX_EPOCH};
pub type Ms = i64;
pub const MINUTE: Ms = 60_000;
pub const HOUR: Ms = 3_600_000;
pub const DAY: Ms = 86_400_000;

pub fn of(t: SystemTime) -> Ms { match t.duration_since(UNIX_EPOCH) { Ok(d) => d.as_millis() as Ms, Err(e) => -(e.duration().as_millis() as Ms) } }
pub fn now() -> Ms { of(SystemTime::now()) }

fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// 2026-12-24T17:52:35.024Z, with any number of decimals, and Z, an offset or nothing (then it is UTC).
pub fn parse(s: &str) -> Option<Ms> {
    let b = s.trim().as_bytes();
    let n = |from: usize, len: usize| -> Option<i64> {
        let part = b.get(from..from + len)?;
        part.iter().try_fold(0i64, |sum, c| c.is_ascii_digit().then(|| sum * 10 + (c - b'0') as i64))
    };
    let (y, mo, d) = (n(0, 4)?, n(5, 2)?, n(8, 2)?);
    if b[4] != b'-' || b[7] != b'-' || !(1..=12).contains(&mo) || !(1..=31).contains(&d) { return None; }
    let mut ms = days(y, mo, d) * DAY;
    if b.len() == 10 { return Some(ms); }
    if !matches!(b[10], b'T' | b't' | b' ') || *b.get(13)? != b':' { return None; }
    let (h, mi) = (n(11, 2)?, n(14, 2)?);
    let (mut at, mut sec) = (16, 0);
    if b.get(16) == Some(&b':') { sec = n(17, 2)?; at = 19; }
    if h > 23 || mi > 59 || sec > 60 { return None; }
    ms += h * HOUR + mi * MINUTE + sec * 1000;
    if b.get(at) == Some(&b'.') {
        at += 1;
        let mut unit = 100;
        while let Some(c) = b.get(at).filter(|c| c.is_ascii_digit()) { ms += (c - b'0') as i64 * unit; unit /= 10; at += 1; }
    }
    match b.get(at) {
        None => Some(ms),
        Some(b'Z' | b'z') if at + 1 == b.len() => Some(ms),
        Some(sign @ (b'+' | b'-')) => {
            let oh = n(at + 1, 2)?;
            let om = if b.len() == at + 6 { n(at + 4, 2)? } else if b.len() == at + 5 { n(at + 3, 2)? } else if b.len() == at + 3 { 0 } else { return None };
            let off = oh * HOUR + om * MINUTE;
            Some(if *sign == b'+' { ms - off } else { ms + off })
        }
        _ => None,
    }
}

/// The way back: 2026-12-24T17:52:35.024Z.
pub fn text(ms: Ms) -> String {
    let (day, rest) = (ms.div_euclid(DAY), ms.rem_euclid(DAY));
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", rest / HOUR, rest / MINUTE % 60, rest / 1000 % 60, rest % 1000)
}

/// How long, in short: under 1m, 5m, 2h 10m, 3d 4h.
pub fn span(ms: Ms) -> String {
    if ms < MINUTE { "under 1m".into() } else if ms < HOUR { format!("{}m", ms / MINUTE) } else if ms < DAY { format!("{}h {}m", ms / HOUR, ms / MINUTE % 60) } else { format!("{}d {}h", ms / DAY, ms / HOUR % 24) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        assert_eq!(parse("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse("2026-12-24T18:52:35.024554600+01:00"), parse("2026-12-24T17:52:35.024Z"));
        assert_eq!(parse("2024-02-29"), Some(1_709_164_800_000));
        for bad in ["", "x", "2026", "2026-13-01", "2026-12-24T", "2026-12-24T10:00:00Zx", "2026-12-24T1é:00"] { assert_eq!(parse(bad), None, "{bad}"); }
        for ms in [0, -1, 951_782_400_000, 1_798_134_755_024, 4_102_444_799_999] { assert_eq!(parse(&text(ms)), Some(ms)); }
        assert_eq!([span(5), span(5 * MINUTE), span(2 * HOUR + 10 * MINUTE), span(3 * DAY + 4 * HOUR)].join(" "), "under 1m 5m 2h 10m 3d 4h");
    }
}
