use crate::{js, list::{self, MOST}, listen::{Line, Listener}};
use overlay_model::{json::{items, num, str}, time};
use serde_json::Value;
use std::{fs, io::{self, Read, Write}, net::{Ipv4Addr, SocketAddr, TcpStream}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc, Mutex, RwLock}, thread, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer { pub name: String, pub address: Ipv4Addr }
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Net { pub me: Option<Ipv4Addr>, pub peers: Vec<Peer> }

/// The systems a PC may have to be let in: the C# version runs on Windows alone. See NET.md about Linux.
const SYSTEMS: &[&str] = &["windows"];

/// Swaps lists with the same button on the person's other PCs, straight over Tailscale.
/// It listens on this PC's Tailscale address alone, and answers only Windows PCs of the same Tailscale user. Tailscale itself vouches for who
/// holds an address. Whoever connects is sent the list and nothing else: no request is read, so none can ask for more.
pub struct Link {
    look: Box<dyn Fn() -> Option<Net> + Send + Sync>,
    port: u16,
    off_file: PathBuf,
    shared: Arc<Shared>,
    lists: Mutex<Vec<(String, Value)>>,
    listener: Mutex<Option<(Listener, Ipv4Addr)>>,
}
struct Shared { net: RwLock<Net>, answer: RwLock<Arc<str>>, off_file: PathBuf }
#[derive(Default)]
struct Wait { turns: u32, known: Option<Net>, moves: u32 }

impl Link {
    pub const PORT: u16 = 47823;

    /// `look` tells who is on the network: None while that is not known. While `off_file` exists, this is switched off.
    pub fn new(look: impl Fn() -> Option<Net> + Send + Sync + 'static, port: u16, off_file: impl Into<PathBuf>) -> Arc<Link> {
        let off_file = off_file.into();
        Arc::new(Link { look: Box::new(look), port, shared: Arc::new(Shared { net: RwLock::default(), answer: RwLock::new("".into()), off_file: off_file.clone() }), off_file, lists: Mutex::default(), listener: Mutex::default() })
    }

    /// The list as last read; empty until there is one.
    pub fn set_answer(&self, list: impl Into<Arc<str>>) { *self.shared.answer.write().unwrap() = list.into(); }

    pub fn is_on(&self) -> bool { !self.off_file.exists() }
    pub fn set_on(&self, is_on: bool) -> io::Result<()> {
        if is_on { return match fs::remove_file(&self.off_file) { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e), _ => Ok(()) }; }
        fs::write(&self.off_file, "")?;
        self.lists.lock().unwrap().clear();
        Ok(())
    }

    /// The names of the PCs Tailscale knows.
    pub fn found(&self) -> Vec<String> { self.shared.net.read().unwrap().peers.iter().map(|p| p.name.clone()).collect() }

    /// Runs until the last of it is let go.
    pub fn start(self: &Arc<Self>) {
        let link = Arc::downgrade(self);
        thread::spawn(move || {
            moves::watch();
            let mut wait = Wait::default();
            while let Some(link) = link.upgrade() {
                link.turn(&mut wait);
                drop(link);
                thread::sleep(Duration::from_secs(5));
            }
        });
    }

    fn turn(self: &Arc<Self>, wait: &mut Wait) {
        if !self.is_on() { self.stop_listening(); wait.turns = 0; return; }
        // Tailscale tells of PCs that are off too, so its list seldom changes: every 5 minutes is enough once it did not, and at once on another network.
        let moves = moves::count();
        if moves != wait.moves || wait.turns == 0 {
            wait.moves = moves;
            let now = (self.look)(); // No sense in it: nobody is known until there is.
            let is_same = now.as_ref().is_some_and(|n| n.me.is_some()) && now == wait.known;
            wait.turns = if is_same { 59 } else { 11 };
            self.set_net(now.clone().unwrap_or_default());
            wait.known = now;
        } else { wait.turns -= 1; }
        self.listen();
        let peers = self.shared.net.read().unwrap().peers.clone();
        for peer in &peers { if self.is_on() { self.ask(peer); } } // Off or asleep: its last list stays.
    }
    fn set_net(&self, net: Net) { *self.shared.net.write().unwrap() = net; }

    fn stop_listening(&self) { *self.listener.lock().unwrap() = None; }

    fn listen(&self) {
        let me = self.shared.net.read().unwrap().me;
        let mut listener = self.listener.lock().unwrap();
        if listener.as_ref().is_some_and(|l| l.0.is_alive() && Some(l.1) == me) { return; }
        *listener = None;
        let Some(me) = me else { return };
        let shared = self.shared.clone();
        // Something else can have the port: this PC can still ask. Tried again.
        *listener = Listener::start(me, self.port, move |line, who| shared.serve(line, who)).ok().map(|l| (l, me));
    }

    fn ask(&self, peer: &Peer) -> Option<()> {
        let line = TcpStream::connect_timeout(&SocketAddr::from((peer.address, self.port)), Duration::from_secs(2)).ok()?;
        let mut all = Vec::new();
        // One that never finishes must not hold up the others.
        Line::new(line, Duration::from_secs(8)).take(MOST as u64 + 1).read_to_end(&mut all).ok()?;
        if all.len() > MOST { return None; }
        let theirs = js::parse(&String::from_utf8_lossy(&all), MOST).filter(Value::is_object)?;
        // The name Tailscale knows, and this PC's own clock.
        let mut theirs = list::clean(&theirs);
        theirs["pc"] = peer.name.as_str().into();
        theirs["at"] = time::now().into();
        let mut lists = self.lists.lock().unwrap();
        if !self.is_on() { return None; }
        match lists.iter_mut().find(|l| l.0 == peer.name) { Some(l) => l.1 = theirs, None => lists.push((peer.name.clone(), theirs)) }
        Some(())
    }

    /// The last list from each PC. One that is off keeps its last list for a day.
    pub fn others(&self, now: time::Ms) -> Vec<Value> { self.lists.lock().unwrap().iter().filter(|l| now as f64 - num(&l.1, "at") < time::DAY as f64).map(|l| l.1.clone()).collect() }
}

impl Shared {
    fn serve(&self, line: TcpStream, who: Ipv4Addr) {
        if self.off_file.exists() || !self.net.read().unwrap().peers.iter().any(|p| p.address == who) { return; }
        let answer = self.answer.read().unwrap().clone();
        let _ = Line::new(line, Duration::from_secs(3)).write_all(answer.as_bytes());
    }
}

impl Net {
    /// Asks Tailscale for this PC's address and the same user's other Windows PCs.
    pub fn from_tailscale() -> Option<Net> {
        #[cfg(windows)]
        let exe = Path::new(&std::env::var_os("ProgramFiles")?).join("Tailscale").join("tailscale.exe");
        #[cfg(not(windows))]
        let exe = ["/usr/bin/tailscale", "/usr/local/bin/tailscale", "/usr/sbin/tailscale"].iter().map(PathBuf::from).find(|p| p.exists())?;
        if !exe.exists() { return None; }
        Net::parse(&output(&exe, &["status", "--json"], Duration::from_secs(10))?)
    }

    pub fn parse(status: &str) -> Option<Net> {
        let all = js::parse(status, usize::MAX)?;
        let me = all.get("Self").unwrap_or(&Value::Null);
        let user = user(me)?;
        if str(&all, "BackendState") != "Running" { return None; }
        let mut found = Net { me: v4(me), peers: Vec::new() };
        for peer in all.get("Peer").and_then(Value::as_object).into_iter().flat_map(|p| p.values()) {
            let is_tagged = !matches!(peer.get("Tags"), None | Some(Value::Null)) && peer["Tags"].as_array().is_none_or(|t| !t.is_empty());
            let Some(address) = v4(peer) else { continue };
            if self::user(peer).as_ref() != Some(&user) || !SYSTEMS.contains(&str(peer, "OS")) || is_tagged { continue; }
            // Two can have one name. Their lists are kept by name, so the address tells them apart.
            let mut name = str(peer, "HostName").to_string();
            if name.is_empty() || found.peers.iter().any(|p| list::fold(&p.name) == list::fold(&name)) { name = format!("{name} {address}").trim().to_string(); }
            found.peers.push(Peer { name, address });
        }
        Some(found)
    }
}

/// None for nobody: a device without a user is nobody's own.
fn user(device: &Value) -> Option<String> {
    match device.get("UserID")? { Value::Number(n) => Some(n.to_string()), Value::String(s) => Some(s.clone()), _ => None }.filter(|u| !u.is_empty() && u != "0")
}
fn v4(device: &Value) -> Option<Ipv4Addr> { items(device, "TailscaleIPs").iter().find_map(|i| i.as_str()?.parse().ok()) }

/// What a program says, without a window. It is ended when it takes too long.
fn output(exe: &Path, args: &[&str], most: Duration) -> Option<String> {
    let mut how = Command::new(exe);
    how.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)] { use std::os::windows::process::CommandExt; how.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW); }
    let mut run = how.spawn().ok()?;
    let mut out = run.stdout.take()?;
    let (done, wait) = std::sync::mpsc::channel();
    thread::spawn(move || { let mut all = Vec::new(); let ok = out.read_to_end(&mut all).is_ok(); let _ = done.send(ok.then_some(all)); });
    let all = wait.recv_timeout(most);
    if all.is_err() { let _ = run.kill(); }
    let _ = run.wait();
    Some(String::from_utf8_lossy(&all.ok()??).into_owned())
}

/// Tells when this PC's addresses changed.
mod moves {
    use super::{AtomicU32, SeqCst};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    #[cfg(windows)]
    pub fn watch() {
        use windows_sys::Win32::{Networking::WinSock::AF_UNSPEC, NetworkManagement::IpHelper::{NotifyUnicastIpAddressChange, MIB_NOTIFICATION_TYPE, MIB_UNICASTIPADDRESS_ROW}};
        unsafe extern "system" fn moved(_: *const core::ffi::c_void, _: *const MIB_UNICASTIPADDRESS_ROW, _: MIB_NOTIFICATION_TYPE) { COUNT.fetch_add(1, SeqCst); }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe { let mut handle = std::ptr::null_mut(); NotifyUnicastIpAddressChange(AF_UNSPEC, Some(moved), std::ptr::null(), 0, &mut handle); });
    }
    #[cfg(windows)]
    pub fn count() -> u32 { COUNT.load(SeqCst) }
    #[cfg(not(windows))]
    pub fn watch() {}
    /// Another number when the system's list of addresses is another one.
    #[cfg(not(windows))]
    pub fn count() -> u32 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::fs::read("/proc/net/fib_trie").unwrap_or_default().hash(&mut h);
        COUNT.store(h.finish() as u32, SeqCst);
        h.finish() as u32
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
