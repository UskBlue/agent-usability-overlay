//! The time of day where the person is, as their system writes it: 14:06 or 2:06 PM.
use overlay_model::time::Ms;

/// What the lists take for now. `short` turns a time into its short local form; the tests give their own.
#[derive(Clone, Copy)]
pub struct Clock { pub now: Ms, pub short: fn(Ms) -> String }
impl Clock { pub fn system() -> Clock { Clock { now: overlay_model::time::now(), short: short_time } } }

#[cfg(windows)]
pub fn short_time(at: Ms) -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn FileTimeToSystemTime(file: *const u64, out: *mut [u16; 8]) -> i32;
        fn SystemTimeToTzSpecificLocalTime(zone: *const u8, utc: *const [u16; 8], out: *mut [u16; 8]) -> i32;
        fn GetLocaleInfoEx(locale: *const u16, kind: u32, out: *mut u16, size: i32) -> i32;
        fn GetTimeFormatEx(locale: *const u16, flags: u32, time: *const [u16; 8], format: *const u16, out: *mut u16, size: i32) -> i32;
    }
    const SHORT_TIME: u32 = 0x79;
    let file = (at + 11_644_473_600_000).max(0) as u64 * 10_000;
    let (mut utc, mut local, mut format, mut out) = ([0u16; 8], [0u16; 8], [0u16; 80], [0u16; 80]);
    // SAFETY: every pointer is to a buffer of the size that is told, and null stands for the person's own settings.
    let n = unsafe {
        if FileTimeToSystemTime(&file, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 { return String::new(); }
        let has_format = GetLocaleInfoEx(std::ptr::null(), SHORT_TIME, format.as_mut_ptr(), 80) > 0;
        GetTimeFormatEx(std::ptr::null(), 0, &local, if has_format { format.as_ptr() } else { std::ptr::null() }, out.as_mut_ptr(), 80)
    };
    String::from_utf16_lossy(&out[..(n - 1).max(0) as usize])
}

#[cfg(unix)]
pub fn short_time(at: Ms) -> String {
    // Seconds, minutes and hours come first in it everywhere; the rest is only room enough.
    #[repr(C, align(8))]
    struct Tm { sec: i32, min: i32, hour: i32, rest: [i32; 29] }
    extern "C" { fn localtime_r(at: *const i64, out: *mut Tm) -> *mut Tm; }
    let (secs, mut tm) = (at.div_euclid(1000), Tm { sec: 0, min: 0, hour: 0, rest: [0; 29] });
    // SAFETY: both point to what the C library asks for, and `Tm` is larger than its own.
    if unsafe { localtime_r(&secs, &mut tm) }.is_null() { return String::new(); }
    let _ = (tm.sec, tm.rest);
    format!("{:02}:{:02}", tm.hour, tm.min)
}

#[cfg(test)]
#[test]
fn time_of_day() {
    let (a, b) = (short_time(1_798_134_755_024), short_time(1_798_134_755_024 + 60_000));
    assert!(a != b && a.chars().any(|c| c.is_ascii_digit()) && a.len() < 20, "{a} {b}");
}
