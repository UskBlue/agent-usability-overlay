//! A listener that can be stopped at once, and lines that nobody holds open for longer than they may.
use mio::{Events, Interest, Poll, Token, Waker};
use std::{io::{self, ErrorKind, Read, Write}, net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc}, thread::{self, JoinHandle}, time::{Duration, Instant}};

pub struct Listener { stop: Arc<AtomicBool>, waker: Waker, thread: Option<JoinHandle<()>> }

impl Listener {
    /// Fails when something else has the port. `act` runs on the listener's own thread, one line after the other.
    pub fn start(on: Ipv4Addr, port: u16, mut act: impl FnMut(TcpStream, Ipv4Addr) + Send + 'static) -> io::Result<Listener> {
        let mut from = open(on, port)?;
        let mut poll = Poll::new()?;
        poll.registry().register(&mut from, Token(0), Interest::READABLE)?;
        let waker = Waker::new(poll.registry(), Token(1))?;
        let stop = Arc::new(AtomicBool::new(false));
        let is_over = stop.clone();
        let thread = thread::Builder::new().name("listen".into()).spawn(move || {
            let mut events = Events::with_capacity(8);
            while !is_over.load(SeqCst) {
                match poll.poll(&mut events, None) { Err(e) if e.kind() == ErrorKind::Interrupted => continue, Err(_) => return, Ok(()) => {} }
                loop {
                    if is_over.load(SeqCst) { return; }
                    match from.accept() {
                        Ok((line, SocketAddr::V4(who))) => { let line = TcpStream::from(line); if line.set_nonblocking(false).is_ok() { act(line, *who.ip()); } }
                        Ok(_) => {}
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        Err(e) if matches!(e.kind(), ErrorKind::Interrupted | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted) => {} // Gone already.
                        Err(_) => return, // Broken: the next turn listens again.
                    }
                }
            }
        })?;
        Ok(Listener { stop, waker, thread: Some(thread) })
    }
    pub fn is_alive(&self) -> bool { self.thread.as_ref().is_some_and(|t| !t.is_finished()) }
    #[cfg(test)]
    pub fn break_it(&self) { self.stop.store(true, SeqCst); let _ = self.waker.wake(); }
}
/// The port is free when this returns.
impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        // Its own thread can be the last that held it, and must not wait for itself.
        if self.waker.wake().is_ok() { if let Some(t) = self.thread.take().filter(|t| t.thread().id() != thread::current().id()) { let _ = t.join(); } }
    }
}

fn open(on: Ipv4Addr, port: u16) -> io::Result<mio::net::TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    // Without this, another program could take the port over.
    #[cfg(windows)] {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::{setsockopt, SOL_SOCKET, SO_EXCLUSIVEADDRUSE};
        let on = 1i32;
        if unsafe { setsockopt(s.as_raw_socket() as usize, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, (&on as *const i32).cast(), 4) } != 0 { return Err(io::Error::last_os_error()); }
    }
    #[cfg(unix)] s.set_reuse_address(true)?; // Only lets a port be used again that was just closed.
    s.bind(&SocketAddrV4::new(on, port).into())?;
    s.listen(8)?;
    s.set_nonblocking(true)?;
    Ok(mio::net::TcpListener::from_std(s.into()))
}

/// A line that ends at a set time, whatever the other side does.
pub struct Line { to: TcpStream, end: Instant }
impl Line {
    pub fn new(to: TcpStream, most: Duration) -> Line { Line { to, end: Instant::now() + most } }
    fn left(&self) -> io::Result<Option<Duration>> { match self.end.saturating_duration_since(Instant::now()) { d if d < Duration::from_millis(1) => Err(ErrorKind::TimedOut.into()), d => Ok(Some(d)) } }
}
impl Read for Line { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { self.to.set_read_timeout(self.left()?)?; self.to.read(b) } }
impl Write for Line {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.to.set_write_timeout(self.left()?)?; self.to.write(&b[..b.len().min(65536)]) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
