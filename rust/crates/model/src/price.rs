//! What a model's tokens weigh for the usage limits, in dollars for a million: Anthropic's list prices. Measured on a day of readings, the
//! 5-hour limit goes up with these, not with the number of tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price { sent: f64, again: f64, written: f64, more_when_long: bool }
const fn p(sent: f64, again: f64, written: f64) -> Price { Price { sent, again, written, more_when_long: false } }

// From platform.claude.com/docs/en/about-claude/pricing, 24 December 2026. The newest of a family comes first, and stands for any newer one.
const LIST: &[(&str, u32, Price)] = &[
    ("fable", 52, p(8.0, 0.2, 40.0)), ("fable", 51, p(10.0, 0.25, 50.0)), ("fable", 50, p(10.0, 1.0, 50.0)),
    ("mythos", 52, p(8.0, 0.2, 40.0)), ("mythos", 51, p(10.0, 0.25, 50.0)), ("mythos", 50, p(10.0, 1.0, 50.0)),
    ("opus", 55, USUAL), ("opus", 45, p(5.0, 0.5, 25.0)), ("opus", 0, p(15.0, 1.5, 75.0)),
    ("sonnet", 55, p(2.0, 0.1, 10.0)), ("sonnet", 50, p(2.0, 0.2, 10.0)), ("sonnet", 0, p(3.0, 0.3, 15.0)),
    ("haiku", 55, Price { sent: 0.1, again: 0.01, written: 0.5, more_when_long: true }), ("haiku", 0, p(1.0, 0.1, 5.0)),
];
const USUAL: Price = p(4.0, 0.2, 20.0);

/// One or two digits that are not part of a longer number, and what is behind them.
fn number(s: &str) -> Option<(u32, &str)> {
    let end = s.bytes().take_while(u8::is_ascii_digit).count();
    if end == 0 || end > 2 { None } else { Some((s[..end].parse().ok()?, &s[end..])) }
}

impl Price {
    /// The price from a model's id, such as claude-opus-5-6. One it does not know counts as the usual model.
    pub fn of(model: &str) -> Price {
        for (at, _) in model.char_indices() {
            let rest = &model[at..];
            let Some(family) = ["fable", "mythos", "opus", "sonnet", "haiku"].into_iter().find(|f| rest.starts_with(f)) else { continue };
            let Some((major, rest)) = rest[family.len()..].strip_prefix('-').and_then(number) else { continue };
            let minor = rest.strip_prefix('-').and_then(number).map_or(0, |n| n.0);
            let version = major * 10 + minor;
            return LIST.iter().find(|l| l.0 == family && l.1 <= version).map_or(USUAL, |l| l.2);
        }
        USUAL
    }
    /// What a reply cost, in millionths of a dollar. To save text for reading it again costs a quarter more than to send it, or twice as much when it is kept for an hour.
    pub fn cost(&self, fresh: f64, saved: f64, saved_long: f64, read: f64, wrote: f64) -> f64 {
        let long = self.more_when_long && fresh + saved + saved_long + read > 100_000.0;
        (self.sent * (fresh + 1.25 * saved + 2.0 * saved_long) + self.again * read + self.written * wrote) * if long { 5.0 } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::Price;
    #[test]
    fn prices() {
        let m = |s: &str| (Price::of(s).cost(0.0, 0.0, 0.0, 0.0, 1e6) / 1e6).round();
        for (id, want) in [("claude-opus-4-1-20250805", 75.0), ("claude-opus-4-20250514", 75.0), ("claude-opus-4-5-20251101", 25.0), ("claude-opus-5", 25.0), ("claude-opus-7", 20.0), ("claude-sonnet-4-6", 15.0),
            ("claude-sonnet-5-6", 10.0), ("claude-haiku-4-5-20251001", 5.0), ("claude-fable-5-2", 40.0), ("claude-fable-5", 50.0), ("", 20.0), ("else", 20.0)] { assert_eq!(m(id), want, "{id}"); }
        let o = Price::of("claude-opus-5-6");
        assert!((o.cost(24.0, 0.0, 99368.0, 1178780.0, 8936.0) - 1209516.0).abs() < 1.0);
        assert_eq!(o.cost(0.0, 1000.0, 0.0, 0.0, 0.0), 5000.0);
        assert!((Price::of("claude-haiku-5-5").cost(0.0, 0.0, 0.0, 200000.0, 0.0) - 10000.0).abs() < 1e-6);
    }
}
