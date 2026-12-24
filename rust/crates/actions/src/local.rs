//! The time on the clock on the wall, which the names of save points and the notes have.
use overlay_model::time::{self, Ms};

/// Milliseconds since 1970 on the wall's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Local(pub Ms);

impl Local {
    pub fn of(at: Ms) -> Local { Local(at + offset(at)) }
    pub fn now() -> Local { Local::of(time::now()) }
    /// Back to UTC. In the hour that comes twice in autumn, it is one of the two.
    pub fn utc(self) -> Ms { self.0 - offset(self.0 - offset(self.0)) }
    /// year, month, day, hour, minute, second, millisecond
    pub fn parts(self) -> [i64; 7] {
        let t = time::text(self.0);
        let mut all = t.trim_start_matches('-').split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok());
        std::array::from_fn(|_| all.next().unwrap_or(0))
    }
    /// 2026-12-24 17.52.35.024
    pub fn stamp(self) -> String { let p = self.parts(); format!("{} {:02}.{:02}.{:02}.{:03}", self.day(), p[3], p[4], p[5], p[6]) }
    /// 2026-12-24
    pub fn day(self) -> String { let p = self.parts(); format!("{:04}-{:02}-{:02}", p[0], p[1], p[2]) }
    /// 17:52
    pub fn clock(self) -> String { let p = self.parts(); format!("{:02}:{:02}", p[3], p[4]) }
    /// The way back from stamp(); None for anything else.
    pub fn parse(s: &str) -> Option<Local> {
        let b = s.as_bytes();
        let is_right = b.len() == 23 && b.iter().enumerate().all(|(i, c)| match i { 4 | 7 => *c == b'-', 10 => *c == b' ', 13 | 16 | 19 => *c == b'.', _ => c.is_ascii_digit() });
        if !is_right { return None; }
        let made = Local(time::parse(&format!("{}T{}:{}:{}.{}Z", &s[..10], &s[11..13], &s[14..16], &s[17..19], &s[20..]))?);
        (made.stamp() == s).then_some(made)
    }
}

/// What the clock here is ahead of UTC at that moment.
#[cfg(windows)]
fn offset(at: Ms) -> Ms {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" { fn SystemTimeToTzSpecificLocalTimeEx(zone: *const c_void, utc: *const [u16; 8], local: *mut [u16; 8]) -> i32; }
    let p = Local(at).parts().map(|n| n as u16);
    let (utc, mut there) = ([p[0], p[1], 0, p[2], p[3], p[4], p[5], p[6]], [0u16; 8]);
    // SAFETY: a SYSTEMTIME is eight u16; no zone means the PC's own.
    if unsafe { SystemTimeToTzSpecificLocalTimeEx(std::ptr::null(), &utc, &mut there) } == 0 { return 0; }
    let [y, mo, _, d, h, mi, s, ms] = there;
    time::parse(&format!("{y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{ms:03}Z")).map_or(0, |t| t - at)
}

#[cfg(all(unix, target_pointer_width = "64"))]
fn offset(at: Ms) -> Ms {
    use std::ffi::{c_char, c_int, c_long};
    #[repr(C)]
    struct Tm { parts: [c_int; 9], ahead: c_long, zone: *const c_char }
    extern "C" { fn localtime_r(at: *const i64, to: *mut Tm) -> *mut Tm; fn tzset(); }
    let (secs, mut to) = (at.div_euclid(1000), Tm { parts: [0; 9], ahead: 0, zone: std::ptr::null() });
    // SAFETY: this is the layout of tm on 64-bit Linux and macOS, and both pointers are to live values.
    unsafe { tzset(); if localtime_r(&secs, &mut to).is_null() { return 0; } }
    to.ahead as Ms * 1000
}
#[cfg(not(any(windows, all(unix, target_pointer_width = "64"))))]
fn offset(_: Ms) -> Ms { 0 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stamps() {
        let l = Local::parse("2026-07-01 09.05.03.007").unwrap();
        assert_eq!(l.parts(), [2026, 7, 1, 9, 5, 3, 7]);
        assert_eq!((l.stamp().as_str(), l.day().as_str(), l.clock().as_str()), ("2026-07-01 09.05.03.007", "2026-07-01", "09:05"));
        for at in [l.0, 1_798_134_755_024, 951_782_400_000] { assert_eq!(Local::of(Local(at).utc()), Local(at)); }
        assert!(offset(time::now()).abs() <= 14 * time::HOUR);
        for bad in ["", "2026-07-01", "2026-02-31 09.05.03.007", "2026-07-01 09.05.03.0é", "2026-07-01 29.05.03.007"] { assert_eq!(Local::parse(bad), None, "{bad}"); }
    }
}
