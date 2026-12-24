use super::*;
use crate::testing::*;
use std::{io::{Cursor, Write}, sync::Mutex, time::Instant};

/// Gives set answers, and writes down what it was asked.
struct Told { say: Mutex<Vec<(u16, Option<&'static str>, Vec<u8>)>>, asked: Mutex<Vec<String>> }
impl Transport for Told {
    fn ask(&self, url: &Url, _: Duration, _: bool) -> Result<Reply, GetError> {
        self.asked.lock().unwrap().push(format!("{}{}", url.host, url.path));
        let (status, to, body) = self.say.lock().unwrap().remove(0);
        Ok(Reply { status, size: None, location: to.map(Into::into), body: Box::new(Cursor::new(body)) })
    }
}
fn told(say: Vec<(u16, Option<&'static str>, Vec<u8>)>) -> Told { Told { say: Mutex::new(say), asked: Mutex::default() } }
fn limits(most: usize, over: Over) -> Limits { Limits { most, over, timeout: Duration::from_secs(2) } }

#[test]
fn only_github() {
    for good in ["https://github.com/a/b", "HTTPS://GitHub.com/a", "https://codeload.github.com/a/b/zip/HEAD"] { assert!(Url::parse(good).is_some(), "{good}"); }
    for bad in ["", "http://github.com/a", "https://github.com", "https://github.com.evil.test/a", "https://evil.test/github.com/", "https://me@github.com/a", "https://github.com:444/a", "https://github.com/a b", "https://github.com/a\r\nX: y", "https://github.com/é", "file:///c:/x", "//github.com/a"] {
        assert_eq!(Url::parse(bad), None, "{bad}");
    }
    let go = |to: Option<&'static str>| { let t = told(vec![(302, to, vec![]), (200, None, b"ok".to_vec())]); (get(&t, "https://github.com/a", limits(9, Over::Refuse), false), t.asked.into_inner().unwrap().join(" ")) };
    assert_eq!(go(Some("https://objects.githubusercontent.com/x?y=1")), (Ok(b"ok".to_vec()), "github.com/a objects.githubusercontent.com/x?y=1".into()));
    assert_eq!(go(Some("/b")).1, "github.com/a github.com/b");
    for bad in [None, Some("https://evil.test/"), Some("http://github.com/a"), Some("//evil.test/a"), Some("http://127.0.0.1:1/a")] { assert_eq!(go(bad), (Err(GetError::NotAllowed), "github.com/a".into()), "{bad:?}"); }
    let round = told((0..9).map(|_| (301, Some("/a"), vec![])).collect());
    assert_eq!(get(&round, "https://github.com/a", limits(9, Over::Cut), false), Err(GetError::Unreachable));
    assert_eq!(round.asked.lock().unwrap().len(), 6, "not round and round for ever");
}

#[test]
fn never_too_much() {
    let go = |n: usize, over| get(&told(vec![(200, None, vec![7; n])]), "https://github.com/a", limits(10, over), false).map(|b| b.len());
    assert_eq!([go(10, Over::Refuse), go(11, Over::Refuse), go(11, Over::Cut), go(0, Over::Refuse)], [Ok(10), Err(GetError::TooBig), Ok(10), Ok(0)]);
    assert_eq!(get(&told(vec![(404, None, vec![])]), "https://github.com/a", limits(10, Over::Cut), false), Err(GetError::Status(404)));
}

/// Windows' own reader, against a server on this PC. TLS itself is not in this.
#[cfg(windows)]
#[test]
fn winhttp() {
    let asked = std::sync::Arc::new(Mutex::new(String::new()));
    let log = asked.clone();
    let port = fake(move |mut c| {
        let (mut head, mut b) = (Vec::new(), [0; 1]);
        while !head.ends_with(b"\r\n\r\n") && c.read(&mut b).is_ok_and(|n| n > 0) { head.push(b[0]); }
        let head = String::from_utf8(head).unwrap();
        let _ = match head.split(' ').nth(1).unwrap() {
            "/big" => c.write_all(&[b"HTTP/1.1 200 OK\r\nContent-Length: 500000\r\n\r\n".to_vec(), vec![b'x'; 500_000]].concat()),
            "/cut" => c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\nabc"),
            "/away" => c.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://evil.test/\r\nContent-Length: 0\r\n\r\n"),
            "/none" => c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"),
            "/mute" => { sleep(6000); Ok(()) }
            "/half" => { let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\nabc"); sleep(6000); Ok(()) }
            _ => c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"),
        };
        log.lock().unwrap().push_str(&head);
    });
    let go = |path: &str, most| get(&system(), &format!("http://127.0.0.1:{port}/{path}"), limits(most, Over::Refuse), true);
    assert_eq!(go("a%20b?c=d", 10), Ok(b"ok".to_vec()));
    let head = asked.lock().unwrap().clone();
    assert!(head.starts_with("GET /a%20b?c=d HTTP/1.1\r\n") && head.contains("User-Agent: sync-button\r\n") && head.contains("Cache-Control: no-cache\r\n"), "{head}");
    assert_eq!(go("big", 500_000).map(|b| b.len()), Ok(500_000));
    assert_eq!([go("big", 499_999), go("cut", 999), go("away", 9), go("none", 9)], [Err(GetError::TooBig), Err(GetError::CutOff), Err(GetError::NotAllowed), Err(GetError::Status(404))]);
    let clock = Instant::now();
    assert_eq!([go("mute", 9), go("half", 999)], [Err(GetError::Unreachable), Err(GetError::CutOff)]);
    assert!(clock.elapsed().as_secs() < 9, "nothing waits for ever");
    assert_eq!(get(&system(), &format!("http://127.0.0.1:{}/", free()), limits(9, Over::Cut), false), Err(GetError::Unreachable));
}
