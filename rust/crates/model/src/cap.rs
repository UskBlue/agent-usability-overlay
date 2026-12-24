//! The most a chat or a project may use of the limit, as the person set it.
use crate::{time::Ms, Chat, Snapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cap { pub is_project: bool, /** The chat's id, or the project's. */ pub id: String, pub name: String, /** Percent of the whole limit. */ pub max: u8 }
impl Cap {
    pub fn is_for(&self, c: &Chat) -> bool { c.pc.is_none() && if self.is_project { c.project_id.as_deref() == Some(&self.id) } else { c.id == self.id } }
}

/// A chat that may not go on before `until`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop { pub chat: String, pub until: Ms, pub is_project: bool, pub max: u8, /** "5-hour" or "weekly". */ pub limit: String, pub helpers: Vec<String> }

/// Which chats have used what they may. One that is stopped stays so until the reset, even if the estimate goes down a little:
/// it moves with what the other chats use. A lot lower means that the limit itself was reset early.
pub fn stops(shot: &Snapshot, caps: &[Cap], before: &[Stop], now: Ms) -> Vec<Stop> {
    let Some((limit, until)) = shot.main_limit().and_then(|l| Some((l, l.resets_at?))).filter(|l| l.1 > now) else {
        // Nothing is known for now: what was stopped waits for its own time.
        return before.iter().filter(|s| s.until > now && caps.iter().any(|c| c.is_project == s.is_project && c.max == s.max)).cloned().collect();
    };
    let limit = if limit.kind == "five_hour" { "5-hour" } else { "weekly" };
    let mut all: Vec<Stop> = vec![];
    for cap in caps {
        let used = shot.share(shot.chats.iter().filter(|c| cap.is_for(c)), now).unwrap_or(0.0);
        for c in shot.chats.iter().filter(|c| cap.is_for(c)) {
            let was = before.iter().any(|s| s.chat == c.id && s.is_project == cap.is_project && s.max == cap.max && s.until > now);
            if used < if was { cap.max as f64 * 0.8 } else { cap.max as f64 } || all.iter().any(|s| s.chat == c.id) { continue; }
            all.push(Stop { chat: c.id.clone(), until, is_project: cap.is_project, max: cap.max, limit: limit.into(), helpers: c.helpers.clone() });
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
    fn cap(is_project: bool, id: &str, max: u8) -> Cap { Cap { is_project, id: id.into(), name: id.into(), max } }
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
