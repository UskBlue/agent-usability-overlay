//! What the tests share. All of it stays on 127.0.0.1 and in folders of its own.
use std::{fs, io::{Read, Write}, net::{Ipv4Addr, Shutdown, TcpListener, TcpStream}, path::PathBuf, sync::atomic::{AtomicU32, Ordering}, thread, time::{Duration, Instant}};

pub const LO: Ipv4Addr = Ipv4Addr::LOCALHOST;
pub fn free() -> u16 { TcpListener::bind((LO, 0)).unwrap().local_addr().unwrap().port() }

pub struct Folder(pub PathBuf);
impl Folder {
    pub fn new() -> Folder {
        static N: AtomicU32 = AtomicU32::new(0);
        let at = std::env::temp_dir().join(format!("overlay-net-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&at).unwrap();
        Folder(at)
    }
    pub fn at(&self, name: &str) -> PathBuf { self.0.join(name) }
}
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

pub fn until(seconds: f64, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs_f64(seconds);
    while Instant::now() < end { if done() { return true; } thread::sleep(Duration::from_millis(50)); }
    done()
}
pub fn sleep(ms: u64) { thread::sleep(Duration::from_millis(ms)); }

/// Everything until the other side is done.
pub fn read_all(s: &mut TcpStream) -> Vec<u8> { let (mut all, mut b) = (Vec::new(), [0; 4096]); while let Ok(n @ 1..) = s.read(&mut b) { all.extend(&b[..n]); } all }
pub fn talk(port: u16, send: &[u8], is_end: bool) -> Vec<u8> {
    let mut s = TcpStream::connect((LO, port)).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(9500))).unwrap();
    let _ = s.write_all(send);
    if is_end { let _ = s.shutdown(Shutdown::Write); }
    read_all(&mut s)
}
/// A pretend PC that does this with whoever connects, each on a thread of its own.
pub fn fake(act: impl Fn(TcpStream) + Send + Sync + 'static) -> u16 {
    let l = TcpListener::bind((LO, 0)).unwrap();
    let port = l.local_addr().unwrap().port();
    let act = std::sync::Arc::new(act);
    thread::spawn(move || for c in l.incoming().flatten() { let act = act.clone(); thread::spawn(move || act(c)); });
    port
}
