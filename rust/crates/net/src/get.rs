//! Reads one thing over HTTPS. Only GitHub's own addresses, also after a redirect, never more than asked for, and nothing waits for ever.
//! What does the talking is a `Transport`: Windows' own WinHTTP here, so no TLS code has to be shipped and kept safe.
use std::{io::Read, time::Duration};

/// GitHub's, and where it sends downloads on to.
const HOSTS: &[&str] = &["github.com", "raw.githubusercontent.com", "codeload.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];
const MOST_REDIRECTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetError { NotAllowed, Unreachable, Status(u16), CutOff, TooBig }

/// What to do with more than `most` bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over { Cut, Refuse }
#[derive(Debug, Clone, Copy)]
pub struct Limits { pub most: usize, pub over: Over, pub timeout: Duration }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url { pub host: String, pub port: u16, pub path: String, pub is_https: bool }
/// `size`: how long the body is, as far as told.
pub struct Reply { pub status: u16, pub size: Option<u64>, pub location: Option<String>, pub body: Box<dyn Read> }

pub trait Transport: Send + Sync {
    /// One question, without following redirects. `timeout` is for connecting, and for each wait after that. `is_fresh`: not from a cache on the way.
    fn ask(&self, url: &Url, timeout: Duration, is_fresh: bool) -> Result<Reply, GetError>;
}

impl Url {
    /// None for whatever is not plain https on one of GitHub's addresses.
    pub fn parse(url: &str) -> Option<Url> {
        #[cfg(test)]
        if let Some(rest) = url.strip_prefix("http://127.0.0.1:") {
            let (port, path) = rest.split_once('/')?;
            return Some(Url { host: "127.0.0.1".into(), port: port.parse().ok()?, path: format!("/{path}"), is_https: false });
        }
        let rest = url.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).map(|_| &url[8..])?;
        let (host, path) = rest.split_once('/')?;
        let host = host.to_ascii_lowercase();
        let is_good = HOSTS.contains(&host.as_str()) && path.bytes().all(|b| b.is_ascii_graphic() && !b"\\#\"<>^`{|}".contains(&b));
        is_good.then(|| Url { host, port: 443, path: format!("/{path}"), is_https: true })
    }
    fn next(&self, to: &str) -> Option<Url> {
        if to.starts_with('/') && !to.starts_with("//") && self.is_https { Url::parse(&format!("https://{}{to}", self.host)) } else { Url::parse(to).filter(|u| u.is_https >= self.is_https) }
    }
}

pub fn get(by: &dyn Transport, url: &str, limits: Limits, is_fresh: bool) -> Result<Vec<u8>, GetError> {
    let mut at = Url::parse(url).ok_or(GetError::NotAllowed)?;
    for _ in 0..=MOST_REDIRECTS {
        let reply = by.ask(&at, limits.timeout, is_fresh)?;
        if matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
            at = reply.location.and_then(|to| at.next(&to)).ok_or(GetError::NotAllowed)?;
            continue;
        }
        if !(200..300).contains(&reply.status) { return Err(GetError::Status(reply.status)); }
        let (mut all, size) = (Vec::new(), reply.size);
        reply.body.take(limits.most as u64 + 1).read_to_end(&mut all).map_err(|_| GetError::CutOff)?;
        if all.len() <= limits.most && size.is_some_and(|s| all.len() as u64 != s) { return Err(GetError::CutOff); } // Windows does not tell.
        if all.len() > limits.most { if limits.over == Over::Refuse { return Err(GetError::TooBig); } all.truncate(limits.most); }
        return Ok(all);
    }
    Err(GetError::Unreachable)
}

/// This system's own way. NET.md tells what Linux still needs.
#[cfg(windows)]
pub fn system() -> impl Transport + crate::fire::Poster { win::WinHttp }
#[cfg(not(windows))]
pub fn system() -> impl Transport + crate::fire::Poster { Missing }
#[cfg(not(windows))]
struct Missing;
#[cfg(not(windows))]
impl Transport for Missing { fn ask(&self, _: &Url, _: Duration, _: bool) -> Result<Reply, GetError> { Err(GetError::Unreachable) } }
#[cfg(not(windows))]
impl crate::fire::Poster for Missing { fn post(&self, _: &Url, _: &str, _: &[u8], _: Duration) -> Result<u16, crate::fire::Lost> { Err(crate::fire::Lost::Before) } }

#[cfg(windows)]
pub(crate) fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> { use std::os::windows::ffi::OsStrExt; s.as_ref().encode_wide().chain([0]).collect() }

#[cfg(windows)]
mod win {
    use super::*;
    use std::{ffi::c_void, io, ptr::{null, null_mut}};
    use windows_sys::Win32::Networking::WinHttp::*;

    pub struct WinHttp;
    struct Handle(*mut c_void);
    impl Handle { fn new(h: *mut c_void) -> Result<Handle, GetError> { if h.is_null() { Err(GetError::Unreachable) } else { Ok(Handle(h)) } } }
    impl Drop for Handle { fn drop(&mut self) { unsafe { WinHttpCloseHandle(self.0); } } }
    /// Closed in this order.
    struct Body { ask: Handle, _to: Handle, _session: Handle }

    fn set(h: &Handle, option: u32, value: u32) -> bool { unsafe { WinHttpSetOption(h.0, option, (&value as *const u32).cast(), 4) != 0 } }
    fn header(h: &Handle, which: u32) -> Option<String> {
        let mut room = vec![0u16; 8192];
        let mut size = room.len() as u32 * 2;
        let ok = unsafe { WinHttpQueryHeaders(h.0, which, null(), room.as_mut_ptr().cast(), &mut size, null_mut()) };
        (ok != 0).then(|| String::from_utf16_lossy(&room[..size as usize / 2]))
    }

    fn need(ok: bool) -> Result<(), GetError> { if ok { Ok(()) } else { Err(GetError::Unreachable) } }
    /// Ready to be sent. Never follows a redirect, and neither keeps cookies nor signs in by itself.
    fn open(url: &Url, verb: &str, timeout: Duration) -> Result<Body, GetError> {
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        unsafe {
            let session = Handle::new(WinHttpOpen(wide("sync-button").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
            need(WinHttpSetTimeouts(session.0, ms, ms, ms, ms) != 0)?;
            // Older versions of Windows do not know 1.3.
            need(set(&session, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3) || set(&session, WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2))?;
            let to = Handle::new(WinHttpConnect(session.0, wide(&url.host).as_ptr(), url.port, 0))?;
            let ask = Handle::new(WinHttpOpenRequest(to.0, wide(verb).as_ptr(), wide(&url.path).as_ptr(), null(), null(), null(), WINHTTP_FLAG_ESCAPE_DISABLE | if url.is_https { WINHTTP_FLAG_SECURE } else { 0 }))?;
            need(set(&ask, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION))?;
            Ok(Body { ask, _to: to, _session: session })
        }
    }
    fn status(ask: &Handle) -> Result<u16, GetError> { header(ask, WINHTTP_QUERY_STATUS_CODE).and_then(|s| s.parse().ok()).ok_or(GetError::Unreachable) }

    impl Transport for WinHttp {
        fn ask(&self, url: &Url, timeout: Duration, is_fresh: bool) -> Result<Reply, GetError> {
            let line = open(url, "GET", timeout)?;
            let more = wide("Cache-Control: no-cache");
            unsafe {
                need(WinHttpSendRequest(line.ask.0, if is_fresh { more.as_ptr() } else { null() }, if is_fresh { more.len() as u32 - 1 } else { 0 }, null(), 0, 0, 0) != 0)?;
                need(WinHttpReceiveResponse(line.ask.0, null_mut()) != 0)?;
            }
            Ok(Reply { status: status(&line.ask)?, size: header(&line.ask, WINHTTP_QUERY_CONTENT_LENGTH).and_then(|s| s.trim().parse().ok()), location: header(&line.ask, WINHTTP_QUERY_LOCATION), body: Box::new(line) })
        }
    }
    impl crate::fire::Poster for WinHttp {
        fn post(&self, url: &Url, headers: &str, body: &[u8], timeout: Duration) -> Result<u16, crate::fire::Lost> {
            use crate::fire::Lost;
            let line = open(url, "POST", timeout).map_err(|_| Lost::Before)?;
            let headers = wide(headers);
            unsafe {
                // The words go after the headers have arrived: until then nothing can have been started.
                if WinHttpSendRequest(line.ask.0, headers.as_ptr(), headers.len() as u32 - 1, null(), 0, body.len() as u32, 0) == 0 { return Err(Lost::Before); }
                let mut sent = 0;
                while sent < body.len() {
                    let mut n = 0;
                    if WinHttpWriteData(line.ask.0, body[sent..].as_ptr().cast(), (body.len() - sent) as u32, &mut n) == 0 || n == 0 { return Err(Lost::After); }
                    sent += n as usize;
                }
                if WinHttpReceiveResponse(line.ask.0, null_mut()) == 0 { return Err(Lost::After); }
            }
            status(&line.ask).map_err(|_| Lost::After)
        }
    }
    impl Read for Body {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            let mut n = 0;
            if unsafe { WinHttpReadData(self.ask.0, b.as_mut_ptr().cast(), b.len().min(1 << 20) as u32, &mut n) } == 0 { return Err(io::ErrorKind::ConnectionAborted.into()); }
            Ok(n as usize)
        }
    }
}

#[cfg(test)]
#[path = "get_tests.rs"]
mod tests;
