//! The last limits, and when the 5-hour one runs out at this pace. Worked out as in the C# version.
use overlay_model::{json, time::{self, Ms, HOUR, MINUTE}, FullAt, Limit};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Reading { at: Ms, percent: f64, resets: i64 }

#[derive(Default)]
pub struct Pace { file: Option<PathBuf>, pub limits: Vec<Limit>, pub limits_at: Ms, readings: Vec<Reading> }

impl Pace {
    pub fn load(file: PathBuf) -> Pace {
        let kept: Value = fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        let mut pace = Pace { file: Some(file), ..Default::default() };
        let at = json::num(&kept, "limitsAt") as Ms;
        // Later than now is from when the clock was wrong.
        if at <= 0 || at > time::now() + 10 * MINUTE { return pace; }
        pace.limits_at = at;
        pace.limits = json::items(&kept, "limits").iter().filter(|l| !json::str(l, "kind").is_empty()).map(|l| Limit { kind: json::str(l, "kind").into(), percent: json::num(l, "percentUsed"), resets_at: time::parse(json::str(l, "resetsAt")) }).collect();
        pace.readings = json::items(&kept, "readings").iter().map(|r| Reading { at: json::num(r, "at") as Ms, percent: json::num(r, "percent"), resets: json::num(r, "resets") as i64 }).collect();
        pace
    }

    /// Takes a new reading.
    pub fn note(&mut self, limits: Vec<Limit>, at: Ms) {
        (self.limits, self.limits_at) = (limits, at);
        if let Some((percent, resets)) = self.five().filter(|f| f.1 > at) {
            self.readings.retain(|r| r.at < at && r.at >= at - 6 * HOUR);
            self.readings.push(Reading { at, percent, resets: (resets + MINUTE / 2).div_euclid(MINUTE) });
        }
        let Some(file) = &self.file else { return };
        let kept = json!({ "limitsAt": at, "limits": self.limits.iter().map(|l| json!({ "kind": l.kind, "percentUsed": l.percent, "resetsAt": l.resets_at.map(time::text) })).collect::<Vec<_>>(),
            "readings": self.readings.iter().map(|r| json!({ "at": r.at, "percent": r.percent, "resets": r.resets })).collect::<Vec<_>>() });
        let _ = fs::write(file, kept.to_string());
    }
    fn five(&self) -> Option<(f64, Ms)> { self.limits.iter().find(|l| l.kind == "five_hour").and_then(|l| Some((l.percent, l.resets_at?))) }

    pub fn full_at(&self, now: Ms) -> FullAt {
        let Some((percent, resets)) = self.five().filter(|f| f.1 > now) else { return FullAt::Unknown };
        if now - self.limits_at > 30 * MINUTE { return FullAt::Unknown; }
        // The last hour tells the pace. Without enough of it, the whole window so far does.
        let minute = (resets + MINUTE / 2).div_euclid(MINUTE);
        let from = self.readings.iter().find(|r| (r.resets - minute).abs() < 5 && r.at >= self.limits_at - HOUR);
        let (mut spent, mut used) = from.map_or((0, 0.0), |r| (self.limits_at - r.at, percent - r.percent));
        if spent < 15 * MINUTE { spent = self.limits_at - (resets - 5 * HOUR); used = percent; }
        if spent < 15 * MINUTE { return FullAt::Unknown; }
        let left = if percent >= 100.0 { 0.0 } else if used <= 0.0 { f64::MAX } else { (100.0 - percent) * spent as f64 / used };
        if left < (resets - self.limits_at) as f64 { FullAt::At(self.limits_at + left as Ms) } else { FullAt::Lasts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn five(percent: f64, resets: Ms) -> Vec<Limit> { vec![Limit { kind: "five_hour".into(), percent, resets_at: Some(resets) }] }
    #[test]
    fn runs_out() {
        let now = time::now();
        let file = std::env::temp_dir().join(format!("agy-pace-{}.json", std::process::id()));
        let mut p = Pace::load(file.clone());
        assert_eq!(p.full_at(now), FullAt::Unknown);
        p.note(five(20.0, now + 3 * HOUR), now - 30 * MINUTE);
        p.note(five(50.0, now + 3 * HOUR), now);
        assert_eq!(p.full_at(now), FullAt::At(now + 50 * MINUTE));
        let kept = Pace::load(file.clone());
        assert_eq!((kept.full_at(now), &kept.limits, &kept.readings), (p.full_at(now), &p.limits, &p.readings));
        fs::remove_file(file).unwrap();
        // The whole window so far: 10% in 2 hours.
        let mut p = Pace::default();
        p.note(five(10.0, now + 3 * HOUR), now);
        assert_eq!(p.full_at(now), FullAt::Lasts);
        assert_eq!(p.full_at(now + 31 * MINUTE), FullAt::Unknown);
        p.note(five(100.0, now + 3 * HOUR), now);
        assert_eq!(p.full_at(now), FullAt::At(now));
        p.note(vec![], now);
        assert_eq!(p.full_at(now), FullAt::Unknown);
    }
}
