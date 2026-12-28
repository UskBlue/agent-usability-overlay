//! Starts a scheduled task of the person's own in Claude, over the address and with the token that Claude's page gave them for it. That is the
//! official way to start one from outside: https://platform.claude.com/docs/en/api/claude-code/routines-fire. The token can start that one task and
//! nothing else. It goes to this one address only, and is never put in words that show or are kept.
use crate::get::Url;
use serde_json::json;
use std::{fmt, time::Duration};

const HOST: &str = "api.anthropic.com";
const PATH: &str = "/v1/claude_code/routines/";
const END: &str = "/fire";
/// What the two begin with, for looking at what was copied.
pub const URL_START: &str = "https://api.anthropic.com/v1/claude_code/routines/trig_";
pub const TOKEN_START: &str = "sk-ant-oat01-";
/// No address or token is longer.
pub const MOST: usize = 400;
/// The task takes no longer words, in letters.
pub const MOST_WORDS: usize = 65_536;

/// A token. It never shows, not even in a report of a mistake.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);
impl fmt::Debug for Token { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("Token") } }
impl Token {
    /// Only one of exactly the right shape.
    pub fn parse(text: &str) -> Option<Token> {
        let text = text.trim();
        let rest = text.strip_prefix(TOKEN_START)?;
        ((20..=MOST).contains(&rest.len()) && rest.bytes().all(is_sign)).then(|| Token(text.into()))
    }
    /// For encrypting it, and nothing else.
    pub fn bare(&self) -> &[u8] { self.0.as_bytes() }
    pub fn from_bare(bytes: &[u8]) -> Option<Token> { Token::parse(std::str::from_utf8(bytes).ok()?) }
}
fn is_sign(b: u8) -> bool { b.is_ascii_alphanumeric() || b == b'-' || b == b'_' }

pub fn is_task(id: &str) -> bool { id.strip_prefix("trig_").is_some_and(|r| (10..=60).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphanumeric())) }
/// The task's id out of its Fire URL. Anything around it makes it none.
pub fn task(url: &str) -> Option<String> { url.trim().strip_prefix("https://")?.strip_prefix(HOST)?.strip_prefix(PATH)?.strip_suffix(END).filter(|id| is_task(id)).map(Into::into) }

/// Finds both in words that were pasted, such as the two under each other or Claude's own example with them filled in.
pub fn find(text: &str) -> (Option<String>, Option<Token>) {
    let words = || text.split(|c: char| c.is_whitespace() || "\"'`<>\\,;".contains(c));
    (words().find_map(task), words().find_map(Token::parse))
}

/// How far it got when no answer came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost { /** Nothing was sent. */ Before, /** The words may have arrived. */ After }
pub trait Poster: Send + Sync {
    /// Asks once, and gives the number of the answer.
    fn post(&self, url: &Url, headers: &str, body: &[u8], timeout: Duration) -> Result<u16, Lost>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fired {
    /// Claude took it.
    Sent,
    /// Claude does not know this task or token (any more).
    Refused,
    /// It did not go, but may later: no network, too many in this hour, or Claude is too busy.
    NotNow,
    /// Nobody can tell. Sending it again could do it twice.
    Unsure,
}

/// Sends once, and never again by itself: there is no way to tell Claude that two are the same.
pub fn fire(by: &dyn Poster, task: &str, token: &Token, words: &str) -> Fired {
    if !is_task(task) || words.trim().is_empty() || words.chars().count() > MOST_WORDS { return Fired::NotNow; }
    to(by, &Url { host: HOST.into(), port: 443, path: format!("{PATH}{task}{END}"), is_https: true }, token, words)
}
fn to(by: &dyn Poster, url: &Url, token: &Token, words: &str) -> Fired {
    let headers = format!("Authorization: Bearer {}\r\nContent-Type: application/json\r\nanthropic-version: 2023-06-01\r\nanthropic-beta: experimental-cc-routine-2026-04-01", token.0);
    match by.post(url, &headers, json!({ "text": words }).to_string().as_bytes(), Duration::from_secs(30)) {
        Ok(200..=299) => Fired::Sent,
        Ok(400 | 401 | 403 | 404) => Fired::Refused,
        Ok(429 | 503 | 529) | Err(Lost::Before) => Fired::NotNow,
        Ok(_) | Err(Lost::After) => Fired::Unsure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const TASK: &str = "trig_01ABCDEFGHJKLMNOPQRSTUVW";
    fn url() -> String { format!("https://api.anthropic.com/v1/claude_code/routines/{TASK}/fire") }
    fn made_up() -> String { format!("{TOKEN_START}made-up_{}", "x".repeat(40)) }

    #[test]
    fn only_these_shapes() {
        assert_eq!((task(&url()).as_deref(), task(&format!(" {}\n", url())).as_deref()), (Some(TASK), Some(TASK)));
        for bad in ["", TASK, "https://api.anthropic.com/v1/claude_code/routines/trig_/fire", "http://api.anthropic.com/v1/claude_code/routines/trig_01ABCDEFGHJKL/fire", "https://api.anthropic.com.evil.test/v1/claude_code/routines/trig_01ABCDEFGHJKL/fire",
            "https://evil.test/https://api.anthropic.com/v1/claude_code/routines/trig_01ABCDEFGHJKL/fire", "https://api.anthropic.com/v1/claude_code/routines/trig_01ABCDEFGHJKL/fire?x=1", "https://api.anthropic.com/v1/claude_code/routines/trig_01ABC/../x/fire"] { assert_eq!(task(bad), None, "{bad}"); }
        assert!(Token::parse(&made_up()).is_some() && url().starts_with(URL_START));
        for bad in ["", TOKEN_START, "sk-ant-api03-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &format!("{} and more", made_up()), &format!("{}\r\nX: y", made_up()), &format!("{TOKEN_START}{}", "x".repeat(MOST + 1))] { assert_eq!(Token::parse(bad), None, "{bad}"); }
    }

    #[test]
    fn both_in_one_paste() {
        let example = format!("curl -X POST {} \\\n  -H \"Authorization: Bearer {}\" \\\n  -d '{{\"text\": \"x\"}}'", url(), made_up());
        for text in [example, format!("{}\n{}", url(), made_up()), format!("{} {}", made_up(), url())] { assert_eq!(find(&text), (Some(TASK.into()), Token::parse(&made_up())), "{text}"); }
        assert_eq!((find("hello"), find(&url()).1), ((None, None), None));
    }

    #[test]
    fn a_token_never_shows() { assert!(!format!("{:?}", (find(&made_up()), Token::parse(&made_up()))).contains("made-up")); }

    struct Told(Result<u16, Lost>, Mutex<Vec<(Url, String, String)>>);
    impl Poster for Told { fn post(&self, url: &Url, headers: &str, body: &[u8], _: Duration) -> Result<u16, Lost> { self.1.lock().unwrap().push((url.clone(), headers.into(), String::from_utf8(body.into()).unwrap())); self.0 } }

    #[test]
    fn sent_once_and_only_there() {
        let token = Token::parse(&made_up()).unwrap();
        for (answer, end) in [(Ok(200), Fired::Sent), (Ok(401), Fired::Refused), (Ok(404), Fired::Refused), (Ok(429), Fired::NotNow), (Ok(503), Fired::NotNow), (Err(Lost::Before), Fired::NotNow), (Ok(500), Fired::Unsure), (Ok(302), Fired::Unsure), (Err(Lost::After), Fired::Unsure)] {
            let by = Told(answer, Mutex::default());
            assert_eq!(fire(&by, TASK, &token, "say \"hi\"\nnow"), end, "{answer:?}");
            let all = by.1.into_inner().unwrap();
            assert_eq!((all.len(), format!("https://{}{}", all[0].0.host, all[0].0.path), all[0].0.is_https), (1, url(), true));
            assert!(all[0].1.starts_with(&format!("Authorization: Bearer {}\r\n", made_up())) && all[0].2 == r#"{"text":"say \"hi\"\nnow"}"#);
        }
        let by = Told(Ok(200), Mutex::default());
        for (task, words) in [("trig_../x", "hi"), (TASK, " \n"), (TASK, &"é".repeat(MOST_WORDS + 1))] { assert_eq!(fire(&by, task, &token, words), Fired::NotNow); }
        assert!(by.1.lock().unwrap().is_empty());
    }

    /// Windows' own way, against a server on this PC. TLS itself is not in this.
    #[cfg(windows)]
    #[test]
    fn winhttp() {
        use crate::testing::*;
        use std::io::{Read, Write};
        let asked = std::sync::Arc::new(Mutex::new(vec![]));
        let log = asked.clone();
        let port = fake(move |mut c| {
            let (mut all, mut b) = (Vec::new(), [0; 4096]);
            while !String::from_utf8_lossy(&all).ends_with("end\"}") { match c.read(&mut b) { Ok(n @ 1..) => all.extend(&b[..n]), _ => break } }
            let all = String::from_utf8(all).unwrap();
            let _ = match all.split(' ').nth(1).unwrap() {
                "/no" => c.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n"),
                "/away" => c.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/x\r\nContent-Length: 0\r\n\r\n"),
                "/cut" => Ok(()),
                _ => c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}"),
            };
            log.lock().unwrap().push(all);
        });
        let token = Token::parse(&made_up()).unwrap();
        let go = |port, path: &str, words: &str| to(&crate::get::system(), &Url { host: "127.0.0.1".into(), port, path: path.into(), is_https: false }, &token, words);
        let long = format!("{}é end", "x".repeat(60_000));
        assert_eq!([go(port, "/yes", &long), go(port, "/no", "end"), go(port, "/away", "end"), go(port, "/cut", "end"), go(free(), "/yes", "end")], [Fired::Sent, Fired::Refused, Fired::Unsure, Fired::Unsure, Fired::NotNow]);
        let all = asked.lock().unwrap();
        assert!(all[0].starts_with("POST /yes HTTP/1.1\r\n") && all[0].contains(&format!("Authorization: Bearer {}\r\n", made_up())) && all[0].ends_with(&format!("{{\"text\":\"{long}\"}}")));
        assert_eq!(all.iter().filter(|a| a.contains("/cut")).count(), 1, "not a second time");
    }
}
