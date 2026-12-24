//! The most a chat or a project may use of the limit, as the person set it.
use crate::{time::Ms, Chat, Snapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cap { pub is_project: bool, /** The chat's id, or the project's. */ pub id: String, pub name: String, /** Percent of the whole limit, or 0. */ pub max: u8, /** Or so many tokens; 0 when it is a percent. */ pub tokens: i64 }
impl Cap {
    pub fn is_for(&self, c: &Chat) -> bool { c.pc.is_none() && if self.is_project { c.project_id.as_deref() == Some(&self.id) } else { c.id == self.id } }
    pub fn is_same(&self, other: &Cap) -> bool { self.is_project == other.is_project && self.id == other.id }
    pub fn is_set(&self) -> bool { self.max > 0 || self.tokens > 0 }
    /// How far it is: 1 at the max.
    pub fn part(&self, percent: f64, tokens: i64) -> f64 { if self.tokens > 0 { tokens as f64 / self.tokens as f64 } else if self.max > 0 { percent / self.max as f64 } else { 0.0 } }
    /// "25%" or "500k tokens".
    pub fn short(&self) -> String { amount(self.max, self.tokens) }
}
fn amount(max: u8, tokens: i64) -> String { if tokens > 0 { format!("{} tokens", short_tokens(tokens)) } else { format!("{max}%") } }

/// As short as it goes without losing anything: 500k, 1.5M, 1234567.
pub fn short_tokens(n: i64) -> String {
    match n { n if n >= 1_000_000 && n % 100_000 == 0 => format!("{}M", n as f64 / 1e6), n if n >= 1000 && n % 1000 == 0 => format!("{}k", n / 1000), n => n.to_string() }
}
/// What a person types for a number of tokens: 500k, 1.5M, 1,5 m, 250000 or 1 000 000. None for anything else, and for none at all.
pub fn parse_tokens(words: &str) -> Option<i64> {
    let w: String = words.trim().to_lowercase().trim_end_matches("tokens").chars().filter(|c| !c.is_whitespace()).collect();
    let (number, times) = match w.strip_suffix('k') { Some(n) => (n, 1e3), None => match w.strip_suffix('m') { Some(n) => (n, 1e6), None => (w.as_str(), 1.0) } };
    if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') { return None; }
    let n: f64 = if times > 1.0 { number.replace(',', ".").parse().ok()? } else {
        // Dots and commas only stand between groups of three.
        let mut parts = number.split(['.', ',']);
        let first = parts.next()?;
        if first.is_empty() || parts.clone().count() > 0 && first.len() > 3 || parts.any(|p| p.len() != 3) { return None; }
        number.replace(['.', ','], "").parse().ok()?
    };
    let n = (n * times).round();
    (1.0..=1e12).contains(&n).then_some(n as i64)
}

/// A chat that may not go on before `until`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop { pub chat: String, pub until: Ms, pub is_project: bool, pub max: u8, pub tokens: i64, /** "5-hour" or "weekly". */ pub limit: String, pub helpers: Vec<String> }
impl Stop {
    pub fn short(&self) -> String { amount(self.max, self.tokens) }
    /// "25% of the 5-hour limit" or "500k tokens".
    pub fn amount(&self) -> String { if self.tokens > 0 { self.short() } else { format!("{} of the {} limit", self.short(), self.limit) } }
    fn is_of(&self, cap: &Cap) -> bool { self.is_project == cap.is_project && self.max == cap.max && self.tokens == cap.tokens }
}

/// Which chats have used what they may. One that is stopped stays so until the reset, even if the estimate goes down a little:
/// it moves with what the other chats use. A lot lower means that the limit itself was reset early.
pub fn stops(shot: &Snapshot, caps: &[Cap], before: &[Stop], now: Ms) -> Vec<Stop> {
    let Some((limit, until)) = shot.main_limit().and_then(|l| Some((l, l.resets_at?))).filter(|l| l.1 > now) else {
        // Nothing is known for now: what was stopped waits for its own time.
        return before.iter().filter(|s| s.until > now && caps.iter().any(|c| s.is_of(c))).cloned().collect();
    };
    let limit = if limit.kind == "five_hour" { "5-hour" } else { "weekly" };
    let mut all: Vec<Stop> = vec![];
    for cap in caps {
        let mine = || shot.chats.iter().filter(|c| cap.is_for(c));
        let part = cap.part(shot.share(mine(), now).unwrap_or(0.0), shot.spent(mine(), now));
        for c in shot.chats.iter().filter(|c| cap.is_for(c)) {
            let was = before.iter().any(|s| s.chat == c.id && s.is_of(cap) && s.until > now);
            if part < if was { 0.8 } else { 1.0 } || all.iter().any(|s| s.chat == c.id) { continue; }
            all.push(Stop { chat: c.id.clone(), until, is_project: cap.is_project, max: cap.max, tokens: cap.tokens, limit: limit.into(), helpers: c.helpers.clone() });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{time::HOUR, App, Limit};
    const NOW: Ms = 1_000_000_000;
    fn shot(percent: f64, costs: &[(&str, &str, f64)]) -> Snapshot {
        let mut s = Snapshot::default();
        s.limits.push(Limit { kind: "five_hour".into(), percent, resets_at: Some(NOW + HOUR) });
        for (id, project, cost) in costs { s.chats.push(Chat { id: (*id).into(), project_id: Some((*project).into()), window_cost: *cost, ..Default::default() }); }
        s
    }
    fn cap(is_project: bool, id: &str, max: u8) -> Cap { Cap { is_project, id: id.into(), name: id.into(), max, tokens: 0 } }
    #[test]
    fn a_number_of_tokens() {
        let mut s = shot(50.0, &[("a", "P", 60.0), ("b", "P", 10.0)]);
        (s.chats[0].window_tokens, s.chats[1].window_tokens) = (400_000, 100_000);
        let of = |is_project, id: &str, tokens| Cap { tokens, ..cap(is_project, id, 0) };
        let who = |c: Cap| who(&stops(&s, &[c], &[], NOW));
        assert_eq!([who(of(false, "a", 400_000)), who(of(false, "a", 400_001)), who(of(true, "P", 500_000)), who(of(true, "P", 500_001))], ["a", "", "a,b", ""]);
        assert_eq!(stops(&s, &[of(false, "a", 400_000)], &[], NOW)[0].amount(), "400k tokens");
        for (w, n) in [("500k", 500_000), (" 1.5M ", 1_500_000), ("1,5 m", 1_500_000), ("250000", 250_000), ("1 000 000", 1_000_000), ("1,000,000", 1_000_000), ("300k tokens", 300_000)] { assert_eq!(parse_tokens(w), Some(n), "{w}"); }
        for w in ["", "0", "k", "-5k", "many", "1.5", "1.2.3k", "5e9", "99999999999999999999"] { assert_eq!(parse_tokens(w), None, "{w}"); }
        assert_eq!([short_tokens(500_000), short_tokens(1_500_000), short_tokens(2_000_000), short_tokens(1_234_567), short_tokens(900)], ["500k", "1.5M", "2M", "1234567", "900"]);
    }
    fn who(all: &[Stop]) -> String { all.iter().map(|s| s.chat.as_str()).collect::<Vec<_>>().join(",") }
    #[test]
    fn a_chat_and_a_project() {
        let s = shot(50.0, &[("a", "P", 60.0), ("b", "P", 10.0), ("c", "Q", 30.0)]);
        let of = |caps: &[Cap]| who(&stops(&s, caps, &[], NOW));
        assert_eq!([of(&[cap(false, "a", 30)]), of(&[cap(false, "a", 31)]), of(&[cap(true, "P", 35)]), of(&[cap(true, "P", 36)]), of(&[cap(true, "P", 10), cap(false, "a", 10)])], ["a", "", "a,b", "", "a,b"]);
        let mut far = s.clone();
        far.chats[0].pc = Some("Laptop".into());
        assert_eq!(who(&stops(&far, &[cap(false, "a", 1)], &[], NOW)), "", "a chat on another PC can't be stopped from here");
    }
    #[test]
    fn it_holds_until_the_reset() {
        let caps = [cap(false, "a", 25)];
        let first = stops(&shot(50.0, &[("a", "P", 50.0), ("b", "P", 50.0)]), &caps, &[], NOW);
        assert_eq!((who(&first).as_str(), first[0].until), ("a", NOW + HOUR));
        let less = shot(50.0, &[("a", "P", 48.0), ("b", "P", 52.0)]);
        assert_eq!((who(&stops(&less, &caps, &first, NOW)).as_str(), who(&stops(&less, &caps, &[], NOW)).as_str()), ("a", ""), "a little less changes nothing");
        assert_eq!(who(&stops(&less, &[cap(false, "a", 30)], &first, NOW)), "", "the max was raised");
        assert_eq!(who(&stops(&less, &[], &first, NOW)), "", "the max was taken off");
        assert_eq!(who(&stops(&shot(2.0, &[("a", "P", 50.0), ("b", "P", 50.0)]), &caps, &first, NOW)), "", "the limit was reset early");
        assert_eq!(who(&stops(&less, &caps, &first, NOW + HOUR)), "", "its time is over");
        assert_eq!(who(&stops(&Snapshot::default(), &caps, &first, NOW)), "a", "limits that can't be read for a moment free nothing");
    }
    #[test]
    fn an_app_with_only_a_weekly_limit() {
        let mut s = shot(40.0, &[("a", "P", 1.0)]);
        s.limits[0].kind = "seven_day".into();
        (s.chats[0].week_cost, s.week_cost) = (50.0, 100.0);
        assert!(stops(&s, &[cap(false, "a", 20)], &[], NOW).is_empty(), "Claude's weekly limit is not used for this");
        s.app = App::Antigravity;
        assert_eq!(stops(&s, &[cap(false, "a", 20)], &[], NOW)[0].limit, "weekly");
        assert!(stops(&s, &[cap(false, "a", 21)], &[], NOW).is_empty());
    }
}
