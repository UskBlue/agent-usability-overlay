use crate::{js, kept, list::{self, fold, MOST}, listen::{Line, Listener}};
use aes::Aes256;
use cbc::cipher::{block_padding::Pkcs7, BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
use hmac::{Hmac, KeyInit, Mac};
use overlay_model::{json::{items, num, str}, time::{self, Ms}, Trouble};
use serde_json::{json, Value};
use sha2::Sha256;
use std::{collections::HashMap, io::{self, Read, Write}, net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs}, path::PathBuf, sync::{mpsc, Arc, Mutex, RwLock}, thread, time::{Duration, Instant}};

const CODE_LENGTH: usize = 20;
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789"; // Without the ones that look alike.
const LONGEST: Duration = Duration::from_secs(8); // Nobody holds a line open for longer than this.

/// Another PC, as added by hand. `at` is when it last answered; `name` is empty until it did.
#[derive(Debug, Clone, PartialEq)]
pub struct Pc { id: u64, pub address: String, pub name: String, pub at: Ms }

/// "My PCs": the person's own way to connect their PCs, by name or address and a shared code. It works on a home network or any VPN. Tailscale has
/// its own way, without a code (Link).
///
/// Swaps lists (chat names and token counts) with PCs that have the same code. It listens only once there is a code. The code itself is never sent:
/// both sides prove that they have it, and what they send is encrypted with it. Whoever does not have it is sent random bytes and nothing else.
pub struct Pcs(Arc<Inner>);
struct Inner {
    file: PathBuf,
    name: String,
    on: Ipv4Addr,
    port: u16,
    ask_port: u16,
    // When more than one is held, they are taken in this order.
    pcs: Mutex<(u64, Vec<Pc>)>,
    lists: Mutex<Vec<(String, Value)>>,
    code: RwLock<String>,
    listener: Mutex<Option<Listener>>,
    answer: RwLock<Arc<str>>,
    /// Open connections by address, so one device can't take all the places.
    callers: Mutex<HashMap<Ipv4Addr, usize>>,
}

/// Why an exchange failed.
#[derive(Debug)]
pub(crate) enum Fail { Words(&'static str), Cut, Odd }
impl From<io::Error> for Fail { fn from(_: io::Error) -> Self { Fail::Cut } }
const SELF: &str = "That is this PC";
const GONE: &str = "It was removed";
const OTHER: &str = "It has another code";
const AWAY: &str = "Couldn't reach it";

impl Pcs {
    pub const PORT: u16 = 47824;

    pub fn new(file: impl Into<PathBuf>, name: &str) -> Pcs { Pcs::on(file, name, Ipv4Addr::UNSPECIFIED, Self::PORT, Self::PORT) }
    /// `on`: the address to listen on. An empty file name keeps nothing.
    pub fn on(file: impl Into<PathBuf>, name: &str, on: Ipv4Addr, port: u16, ask_port: u16) -> Pcs {
        let file = file.into();
        let map = kept::read(&file);
        let mut pcs = Vec::new();
        for row in items(&map, "pcs") {
            if let Some(address) = clean_address(str(row, "address")) { pcs.push(Pc { id: pcs.len() as u64, address, name: str(row, "name").into(), at: 0 }); }
        }
        Pcs(Arc::new(Inner { file, name: name.into(), on, port, ask_port, pcs: Mutex::new((pcs.len() as u64, pcs)), lists: Mutex::default(), code: RwLock::new(clean_code(str(&map, "code")).unwrap_or_default()),
            listener: Mutex::default(), answer: RwLock::new("".into()), callers: Mutex::default() }))
    }

    pub fn name(&self) -> &str { &self.0.name }
    pub fn all(&self) -> Vec<Pc> { self.0.pcs.lock().unwrap().1.clone() }
    /// This PC's list as last read; empty until there is one.
    pub fn set_answer(&self, list: impl Into<Arc<str>>) { *self.0.answer.write().unwrap() = list.into(); }

    /// In groups of five, or empty when there is none.
    pub fn code(&self) -> String { self.0.code().as_bytes().chunks(5).map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join("-") }
    /// Another code cuts off every PC that has the old one. One that is not good counts as none.
    pub fn set_code(&self, typed: &str) {
        let next = clean_code(typed).unwrap_or_default();
        {
            let mut lists = self.0.lists.lock().unwrap();
            let mut code = self.0.code.write().unwrap();
            if *code == next { return; }
            *code = next;
            lists.clear();
        }
        self.0.save();
    }

    pub fn start(&self) {
        let inner = Arc::downgrade(&self.0);
        thread::spawn(move || while let Some(inner) = inner.upgrade() { Pcs(inner).turn(); thread::sleep(Duration::from_secs(5)); });
    }

    pub fn turn(&self) {
        if self.0.code().is_empty() { self.stop(); return; }
        self.0.listen();
        // All at once: one that is off takes seconds, and must not hold up the others. Its last list stays.
        thread::scope(|s| for pc in self.all() { s.spawn(move || self.0.ask(pc.id, &pc.address)); });
    }
    pub fn stop(&self) { *self.0.listener.lock().unwrap() = None; }

    /// Adds a PC and tries it at once. It is kept if it can't be reached, and tried again by itself.
    pub fn add(&self, typed: &str) -> Result<String, Trouble> {
        let address = clean_address(typed).ok_or_else(|| Trouble::new("Type the other PC's name or address, such as MY-PC or 192.168.1.20"))?;
        if self.0.code().is_empty() { return Err(Trouble::new("Make a code first, or paste the one from your other PC")); }
        let id = {
            let mut pcs = self.0.pcs.lock().unwrap();
            match pcs.1.iter().find(|p| p.address.eq_ignore_ascii_case(&address)) {
                Some(p) => p.id,
                None => {
                    if pcs.1.len() >= 10 { return Err(Trouble::new("Ten PCs is the most")); }
                    let id = pcs.0;
                    pcs.0 += 1;
                    pcs.1.push(Pc { id, address: address.clone(), name: String::new(), at: 0 });
                    id
                }
            }
        };
        self.0.save();
        match self.0.ask(id, &address) {
            Ok(()) => Ok(format!("Connected to {}. Both PCs now show each other's chats.", self.0.name_of(id))),
            Err(Fail::Words(SELF)) => { self.remove(id); Err(Trouble::new(SELF)) }
            Err(Fail::Words(GONE)) => Err(Trouble::new(GONE)),
            Err(Fail::Words(OTHER)) => Err(Trouble::new("I reached it, but its code is different. Put the same code on both.")),
            Err(Fail::Words(_)) => Err(Trouble::new("Couldn't reach it yet. Is it on, does it have the same code, and did you press Allow when Windows asked there? I keep trying.")),
            Err(Fail::Cut) => Err(Trouble::new("The connection was cut off. I keep trying.")),
            Err(Fail::Odd) => Err(Trouble::new("It didn't answer as it should. Are both PCs on the newest version? I keep trying.")),
        }
    }

    pub fn remove(&self, id: u64) {
        {
            let mut pcs = self.0.pcs.lock().unwrap();
            let Some(at) = pcs.1.iter().position(|p| p.id == id) else { return };
            let gone = pcs.1.remove(at);
            self.0.lists.lock().unwrap().retain(|l| l.0 != fold(&gone.name));
        }
        self.0.save();
    }

    /// The last list from each PC. One that is off keeps its last list for a day.
    pub fn others(&self, now: Ms) -> Vec<Value> { self.0.lists.lock().unwrap().iter().filter(|l| now as f64 - num(&l.1, "at") < time::DAY as f64).map(|l| l.1.clone()).collect() }
}
impl Pc { pub fn id(&self) -> u64 { self.id } }

impl Inner {
    fn code(&self) -> String { self.code.read().unwrap().clone() }
    fn name_of(&self, id: u64) -> String { self.pcs.lock().unwrap().1.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default() }

    fn save(&self) {
        let pcs = self.pcs.lock().unwrap();
        kept::write(&self.file, &json!({ "code": self.code(), "pcs": pcs.1.iter().map(|p| json!({ "address": p.address, "name": p.name })).collect::<Vec<_>>() }));
    }

    fn listen(self: &Arc<Self>) {
        let mut listener = self.listener.lock().unwrap();
        if listener.as_ref().is_some_and(Listener::is_alive) { return; }
        *listener = None;
        let me = Arc::downgrade(self);
        // Something else can have the port: this PC can still ask. Tried again.
        *listener = Listener::start(self.on, self.port, move |line, who| {
            let Some(me) = me.upgrade() else { return };
            {
                let mut callers = me.callers.lock().unwrap();
                if callers.get(&who).is_some_and(|n| *n >= 3) || callers.values().sum::<usize>() >= 8 { return; }
                *callers.entry(who).or_default() += 1;
            }
            let place = Place(me, who);
            let _ = thread::Builder::new().spawn(move || { let _ = place.0.reply(&mut Line::new(line, LONGEST)); });
        }).ok();
    }

    // One exchange: the listening side sends 32 random bytes. The asking side sends 32 of its own and its list.
    // The listening side answers with its list. Both lists are bound to both sets of random bytes, so an
    // exchange that somebody recorded is worth nothing later.
    fn reply(&self, s: &mut Line) -> Result<(), Fail> {
        let with = self.code();
        if with.is_empty() { return Ok(()); }
        let mut both = random::<32>().to_vec();
        s.write_all(&both)?;
        both.extend(take(s, 32)?);
        let Some(theirs) = open(&with, "ask", &both, &take_frame(s)?)? else { return Ok(()) };
        if let Err(Fail::Odd) = self.keep(&theirs, None, &with) { return Err(Fail::Odd); } // Else it is this PC itself, which finds that out from the answer.
        if self.code() != with { return Ok(()); }
        send(s, &seal(&with, "answer", &both, &self.mine()?))
    }

    fn ask(&self, id: u64, address: &str) -> Result<(), Fail> {
        let with = self.code();
        let mut s = Line::new(connect(address, self.ask_port).ok_or(Fail::Words(AWAY))?, LONGEST);
        let mut both = take(&mut s, 32)?;
        let mine = random::<32>();
        both.extend(mine);
        s.write_all(&mine)?;
        send(&mut s, &seal(&with, "ask", &both, &self.mine()?))?;
        let theirs = match take_frame(&mut s) { Ok(frame) => open(&with, "answer", &both, &frame)?, Err(_) => None };
        self.keep(&theirs.ok_or(Fail::Words(OTHER))?, Some(id), &with)
    }

    fn mine(&self) -> Result<String, Fail> {
        let answer = self.answer.read().unwrap().clone();
        let text = js::write(&json!({ "pc": self.name, "list": &*answer }));
        if text.len() + 64 > MOST { Err(Fail::Odd) } else { Ok(text) } // The other side would not take it.
    }

    /// `id`: the PC that was asked, None for one that asked.
    fn keep(&self, theirs: &str, id: Option<u64>, with: &str) -> Result<(), Fail> {
        let row = js::parse(theirs, MOST).ok_or(Fail::Odd)?;
        let from: String = str(&row, "pc").chars().filter(|c| !is_hidden(*c)).collect();
        let from = list::cut(from.trim(), 40).to_string();
        if from.is_empty() { return Ok(()); }
        if fold(&from) == fold(&self.name) { return Err(Fail::Words(SELF)); }
        let mut list = list::clean(&js::parse(str(&row, "list"), MOST).ok_or(Fail::Odd)?);
        let now = time::now(); // This PC's own clock.
        list["pc"] = from.as_str().into();
        list["at"] = now.into();
        {
            let mut pcs = self.pcs.lock().unwrap();
            if id.is_some_and(|id| !pcs.1.iter().any(|p| p.id == id)) { return Err(Fail::Words(GONE)); } // While it was being asked.
            let mut lists = self.lists.lock().unwrap();
            if *self.code.read().unwrap() != with { return Err(Fail::Words(OTHER)); }
            lists.retain(|l| now as f64 - num(&l.1, "at") < time::DAY as f64);
            let key = fold(&from);
            match lists.iter().position(|l| l.0 == key) {
                Some(at) => lists[at].1 = list,
                None if id.is_none() && lists.len() >= 20 => return Ok(()), // One PC could make up names without end.
                None => lists.push((key.clone(), list)),
            }
            let Some(at) = id.and_then(|id| pcs.1.iter().position(|p| p.id == id)) else { return Ok(()) };
            let was = std::mem::replace(&mut pcs.1[at].name, from.clone());
            pcs.1[at].at = now;
            if was == from { return Ok(()); }
            // Its list under the old name.
            if fold(&was) != key && !pcs.1.iter().any(|p| p.name == was) { lists.retain(|l| l.0 != fold(&was)); }
        }
        self.save();
        Ok(())
    }
}

/// One of the places for those who connect; free again when it is let go.
struct Place(Arc<Inner>, Ipv4Addr);
impl Drop for Place {
    fn drop(&mut self) {
        let mut callers = self.0.callers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = callers.get_mut(&self.1) { *n -= 1; if *n == 0 { callers.remove(&self.1); } }
    }
}

pub(crate) fn new_code() -> String {
    let mut code = String::new();
    while code.len() < CODE_LENGTH {
        let [one] = random::<1>();
        if (one as usize) < 256 / LETTERS.len() * LETTERS.len() { code.push(LETTERS[one as usize % LETTERS.len()] as char); }
    }
    code
}
/// Only codes as made here are taken: a short one of the person's own could be guessed.
pub(crate) fn clean_code(typed: &str) -> Option<String> {
    let c: String = typed.chars().filter(|c| !c.is_whitespace() && *c != '-').map(|c| c.to_ascii_uppercase()).collect();
    (c.len() == CODE_LENGTH && c.bytes().all(|l| LETTERS.contains(&l))).then_some(c)
}
pub(crate) fn clean_address(typed: &str) -> Option<String> {
    let mut a = typed.trim();
    let is_slash = |c: char| c == '/' || c == '\\';
    let rest = ["https:", "http:"].iter().find_map(|h| a.get(..h.len()).filter(|s| s.eq_ignore_ascii_case(h)).map(|_| &a[h.len()..])).filter(|r| r.starts_with(is_slash));
    a = rest.unwrap_or(a).trim_start_matches(is_slash).trim_end_matches('/');
    let is_end = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    (a.len() <= 253 && is_end(a.chars().next()) && is_end(a.chars().last()) && a.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))).then(|| a.to_string())
}
impl Pcs {
    pub fn new_code() -> String { new_code() }
    pub fn clean_code(typed: &str) -> Option<String> { clean_code(typed) }
    pub fn clean_address(typed: &str) -> Option<String> { clean_address(typed) }
}

/// Signs that show nothing, or turn a text around.
fn is_hidden(c: char) -> bool {
    c.is_control() || matches!(c as u32, 0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x8E2 | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xE000..=0xF8FF | 0xFDD0..=0xFDEF | 0xFEFF | 0xFFF0..=0xFFFB | 0xFFFE | 0xFFFF | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0000..)
}

/// Looks the name up and connects, both within three seconds.
fn connect(address: &str, port: u16) -> Option<TcpStream> {
    let (done, wait) = mpsc::channel();
    let address = address.to_string();
    thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(3);
        let all = (address.as_str(), port).to_socket_addrs().into_iter().flatten().filter(|a| matches!(a, SocketAddr::V4(v) if !v.ip().is_unspecified()));
        let line = all.into_iter().find_map(|a| { let left = end.saturating_duration_since(Instant::now()); if left.is_zero() { None } else { TcpStream::connect_timeout(&a, left).ok() } });
        let _ = done.send(line);
    });
    wait.recv_timeout(Duration::from_millis(3100)).ok()?
}

fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::getrandom(&mut b).expect("random bytes"); b }

fn take(s: &mut impl Read, n: usize) -> io::Result<Vec<u8>> { let mut b = vec![0; n]; s.read_exact(&mut b)?; Ok(b) }
/// Its length in four bytes, the highest first, and then so many.
fn take_frame(s: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    s.read_exact(&mut n)?;
    let n = i32::from_be_bytes(n);
    if n < 64 || n as usize > MOST { return Err(io::ErrorKind::InvalidData.into()); }
    take(s, n as usize)
}
fn send(s: &mut impl Write, frame: &[u8]) -> Result<(), Fail> { Ok(s.write_all(&[&(frame.len() as i32).to_be_bytes()[..], frame].concat())?) }

fn hmac(key: &[u8], parts: &[&[u8]]) -> Hmac<Sha256> { let mut h = Hmac::<Sha256>::new_from_slice(key).expect("any length"); for p in parts { h.update(p); } h }
fn key(code: &str, way: &str, what: &str) -> [u8; 32] { hmac(code.as_bytes(), &[b"claude-usability-overlay ", way.as_bytes(), b" ", what.as_bytes()]).finalize().into_bytes().into() }

/// AES, then a signature over all of it.
pub(crate) fn seal(code: &str, what: &str, both: &[u8], text: &str) -> Vec<u8> {
    let start = random::<16>(); // CBC with padding, and its own random start each time.
    let mut body = start.to_vec();
    body.extend(cbc::Encryptor::<Aes256>::new(&key(code, "encrypt", what).into(), &start.into()).encrypt_padded_vec::<Pkcs7>(text.as_bytes()));
    let sign = hmac(&key(code, "sign", what), &[both, &body]).finalize().into_bytes();
    body.extend(sign);
    body
}
/// None when it was not made with this code, for this exchange.
pub(crate) fn open(code: &str, what: &str, both: &[u8], frame: &[u8]) -> Result<Option<String>, Fail> {
    let (body, sign) = frame.split_at(frame.len() - 32);
    if hmac(&key(code, "sign", what), &[both, body]).verify_slice(sign).is_err() { return Ok(None); } // Takes as long whichever byte is wrong.
    let start: [u8; 16] = body[..16].try_into().map_err(|_| Fail::Odd)?;
    let plain = cbc::Decryptor::<Aes256>::new(&key(code, "encrypt", what).into(), &start.into()).decrypt_padded_vec::<Pkcs7>(&body[16..]).map_err(|_| Fail::Odd)?;
    Ok(Some(String::from_utf8_lossy(&plain).into_owned()))
}

/// This PC's addresses on the networks it is on, to type in on the other one.
pub fn here() -> String {
    let mut all: Vec<String> = Vec::new();
    for a in addresses() { let a = a.to_string(); if !all.contains(&a) && all.len() < 2 { all.push(a); } }
    all.join(" or ")
}
/// Those of networks with a way out.
#[cfg(windows)]
fn addresses() -> Vec<Ipv4Addr> {
    use windows_sys::Win32::{NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp}, Networking::WinSock::{AF_INET, SOCKADDR_IN, SOCKET_ADDRESS}};
    unsafe fn v4(a: &SOCKET_ADDRESS) -> Option<Ipv4Addr> {
        if a.lpSockaddr.is_null() || (*a.lpSockaddr).sa_family != AF_INET { return None; }
        Some(Ipv4Addr::from(u32::from_be((*a.lpSockaddr.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr)))
    }
    let mut size = 32 * 1024u32;
    let mut found = Vec::new();
    for _ in 0..3 {
        let mut room = vec![0u64; size as usize / 8 + 1];
        let first = room.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        match unsafe { GetAdaptersAddresses(AF_INET as u32, flags, std::ptr::null(), first, &mut size) } { 0 => {} 111 => continue, _ => return found } // 111: more room is needed.
        let mut at = first.cast_const();
        // The list lies in `room`, as Windows wrote it.
        while let Some(net) = unsafe { at.as_ref() } {
            at = net.Next;
            if net.OperStatus != IfOperStatusUp { continue; }
            let (mut way, mut has_way) = (net.FirstGatewayAddress.cast_const(), false);
            while let Some(w) = unsafe { way.as_ref() } { has_way |= unsafe { v4(&w.Address) }.is_some_and(|a| !a.is_unspecified()); way = w.Next; }
            let mut own = net.FirstUnicastAddress.cast_const();
            while let Some(o) = unsafe { own.as_ref() } { if has_way { found.extend(unsafe { v4(&o.Address) }); } own = o.Next; }
        }
        break;
    }
    found
}
#[cfg(not(windows))]
fn addresses() -> Vec<Ipv4Addr> {
    // The gateways in /proc/net/route, and from which address each is reached. To connect a UDP socket sends nothing.
    std::fs::read_to_string("/proc/net/route").unwrap_or_default().lines().skip(1).filter_map(|l| {
        let gateway = u32::from_str_radix(l.split_whitespace().nth(2)?, 16).ok().filter(|g| *g != 0)?;
        let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect((Ipv4Addr::from(gateway.to_ne_bytes()), 9)).ok()?;
        match s.local_addr().ok()? { SocketAddr::V4(a) => Some(*a.ip()), _ => None }
    }).collect()
}

#[cfg(test)]
#[path = "pcs_tests.rs"]
mod tests;
