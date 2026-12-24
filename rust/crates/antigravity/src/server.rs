//! The local server of the running app: plain HTTP to 127.0.0.1 and nowhere else.
use overlay_model::{json, one_line, time::{self, Ms}, Trouble};
use serde_json::{json, Value};
use std::{fmt, fs, io::{self, BufRead, BufReader, Read, Write}, net::{Ipv4Addr, SocketAddr, TcpStream}, path::Path, time::{Duration, Instant}};

const MOST: u64 = 16 * 1024 * 1024;
const CONNECT: Duration = Duration::from_millis(300);

/// The app's key for its server. It can't be printed.
#[derive(Clone, PartialEq)]
pub struct Token(String);
impl Token { pub(crate) fn secret(&self) -> &str { &self.0 } }
impl fmt::Debug for Token { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("Token(hidden)") } }

#[derive(Debug, Clone, PartialEq)]
pub struct Server { pub port: u16, token: Token }

/// A call that is ready to be sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Call { pub method: &'static str, pub body: Value }

pub const LIST: &str = "product.v1.ConversationService/ListConversations";
pub const GET: &str = "product.v1.ConversationService/GetConversation";
pub const CREATE: &str = "product.v1.ConversationService/CreateConversation";
pub const QUOTA: &str = "exa.language_server_pb.LanguageServerService/RetrieveUserQuotaSummary";

/// Each read gets only the time that is left of the whole call.
struct Timed { stream: TcpStream, until: Instant }
impl Read for Timed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err(io::ErrorKind::TimedOut.into()); }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buf)
    }
}

impl Server {
    pub fn new(port: u16, token: &str) -> Option<Server> {
        // Anything else could break out of its header.
        (port != 0 && !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic())).then(|| Server { port, token: Token(token.to_string()) })
    }
    /// The servers that left a note, the newest first. A note can stay behind when the app was stopped hard, so there can be more than one.
    pub fn find(gemini: &Path) -> Vec<Server> {
        let Ok(dir) = fs::read_dir(gemini.join("antigravity").join("daemon")) else { return Vec::new() };
        let mut notes: Vec<_> = dir.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p))).collect();
        notes.sort_by(|a, b| b.cmp(a));
        notes.iter().take(3).filter_map(|(_, p)| {
            let note: Value = serde_json::from_slice(&fs::read(p).ok()?).ok()?;
            Server::new(note.get("httpPort")?.as_u64()?.try_into().ok()?, json::str(&note, "csrfToken"))
        }).collect()
    }
    pub(crate) fn token(&self) -> &Token { &self.token }

    pub fn send(&self, call: &Call, timeout: Duration) -> Result<Value, Trouble> {
        let bytes = self.post(call, timeout).map_err(|e| Trouble::new(format!("Antigravity did not answer: {e}")))?;
        serde_json::from_slice(&bytes).map_err(|_| Trouble::new("Antigravity gave an answer that can't be read"))
    }

    fn post(&self, call: &Call, timeout: Duration) -> io::Result<Vec<u8>> {
        let odd = |words: &str| io::Error::new(io::ErrorKind::InvalidData, words.to_string());
        let until = Instant::now() + timeout;
        let mut stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), CONNECT.min(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.set_nodelay(true)?;
        let body = call.body.to_string();
        let head = format!("POST /{} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nConnect-Protocol-Version: 1\r\nx-antigravity-csrf-token: {}\r\nContent-Length: {}\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n", call.method, self.port, self.token.secret(), body.len());
        stream.write_all((head + &body).as_bytes())?;

        let mut from = BufReader::new(Timed { stream, until }.take(MOST));
        let line = |from: &mut BufReader<_>| -> io::Result<String> {
            let mut s = Vec::new();
            Read::take(from, 64 * 1024).read_until(b'\n', &mut s)?;
            if s.pop() != Some(b'\n') { return Err(odd("it broke off")); }
            Ok(String::from_utf8_lossy(&s).trim_end().to_string())
        };
        let first = line(&mut from)?;
        let status = first.strip_prefix("HTTP/1.").and_then(|s| s.split(' ').nth(1)).and_then(|s| s.parse::<u16>().ok()).ok_or_else(|| odd("not HTTP"))?;
        let (mut length, mut is_chunked) = (None, false);
        loop {
            let header = line(&mut from)?;
            if header.is_empty() { break; }
            let Some((name, value)) = header.split_once(':') else { continue };
            if name.eq_ignore_ascii_case("content-length") { length = Some(value.trim().parse::<u64>().map_err(|_| odd("odd length"))?); }
            if name.eq_ignore_ascii_case("transfer-encoding") { is_chunked = value.to_ascii_lowercase().contains("chunked"); }
        }
        // What a refusal says is not passed on: it is the server's text.
        if status != 200 { return Err(odd(&format!("status {status}"))); }
        let mut out = Vec::new();
        if is_chunked {
            loop {
                let size = line(&mut from)?;
                let size = u64::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).map_err(|_| odd("odd piece"))?;
                if size == 0 { break; }
                if Read::take(&mut from, size).read_to_end(&mut out)? as u64 != size { return Err(odd("it broke off")); }
                if !line(&mut from)?.is_empty() { return Err(odd("odd piece")); }
            }
        } else if let Some(length) = length {
            if Read::take(&mut from, length).read_to_end(&mut out)? as u64 != length { return Err(odd("it broke off")); }
        } else {
            from.read_to_end(&mut out)?;
        }
        Ok(out)
    }

    /// One page of the chats, the last changed first, and the key of the next page.
    pub fn list(&self, page: &str, timeout: Duration) -> Result<(Vec<Conversation>, String), Trouble> {
        let mut body = json!({ "pageSize": 100 });
        if !page.is_empty() { body["pageToken"] = page.into(); }
        let answer = self.send(&Call { method: LIST, body }, timeout)?;
        // No chats at all is an empty object: protobuf leaves out what is empty.
        if !answer.is_object() { return Err(Trouble::new("Antigravity gave an odd list of chats")); }
        Ok((json::items(&answer, "conversations").iter().filter_map(Conversation::of).collect(), json::str(&answer, "nextPageToken").to_string()))
    }
    /// Also tells of archived chats and those an agent started, which the list leaves out.
    pub fn get(&self, id: &str, timeout: Duration) -> Result<Conversation, Trouble> {
        let answer = self.send(&Call { method: GET, body: json!({ "conversationId": id }) }, timeout)?;
        Conversation::of(answer.get("conversation").unwrap_or(&answer)).filter(|c| c.id == id).ok_or_else(|| Trouble::new("Antigravity does not know this chat"))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conversation { pub id: String, pub title: String, pub project: String, /// The chat it was started for by an agent, or empty.
    pub parent: String, pub is_running: bool, pub at: Ms, /// In the usual list: not archived, and not started by an agent.
    pub is_listed: bool }
impl Conversation {
    fn of(v: &Value) -> Option<Conversation> {
        let none = Value::Null;
        let part = |key: &str| v.get(key).unwrap_or(&none);
        let (meta, notes, state) = (part("metadata"), part("annotations"), part("state"));
        let id = json::str(v, "id").to_string();
        if id.is_empty() { return None; }
        let title = [json::str(notes, "title"), json::str(state, "summary")].into_iter().map(one_line).find(|t| !t.is_empty()).unwrap_or_default();
        let parent = [json::str(meta, "rootConversationId"), json::str(meta, "parentConversationId")].into_iter().find(|p| !p.is_empty() && *p != id).unwrap_or("").to_string();
        let at = [json::str(state, "updateTime"), json::str(meta, "createTime")].into_iter().find_map(time::parse).unwrap_or(0);
        Some(Conversation { is_running: matches!(json::str(state, "runState"), "RUN_STATE_RUNNING" | "RUN_STATE_CANCELLING"), is_listed: parent.is_empty() && !json::flag(notes, "archived"), project: json::str(meta, "projectId").to_string(), id, title, parent, at })
    }
}
