// tests/LinkTest.cs, on 127.0.0.1 only.
use super::*;
use crate::testing::*;
use serde_json::json;
use std::{sync::atomic::AtomicBool, time::Instant};

fn net(me: bool, peers: &[&str]) -> Net { Net { me: me.then_some(LO), peers: peers.iter().map(|p| Peer { name: p.to_string(), address: LO }).collect() } }
fn dev(name: &str, user: i32, os: &str, ip: &str, more: &str) -> String { format!(r#"{{"HostName":"{name}","UserID":{user},"OS":"{os}","TailscaleIPs":[{}]{more}}}"#, if ip.is_empty() { String::new() } else { format!(r#""fd7a::1","{ip}""#) }) }
fn status(peers: &[String]) -> String {
    let all: Vec<String> = peers.iter().enumerate().map(|(i, p)| format!(r#""k{i}":{p}"#)).collect();
    format!(r#"{{"BackendState":"Running","Self":{},"Peer":{{{}}}}}"#, dev("ME", 11, "windows", "100.64.0.1", ""), all.join(","))
}
fn read(port: u16, wait: u64) -> String {
    let Ok(mut s) = TcpStream::connect((LO, port)) else { return "no line".into() };
    s.set_read_timeout(Some(Duration::from_millis(wait))).unwrap();
    String::from_utf8(read_all(&mut s)).unwrap()
}

#[test]
fn who_is_let_in() {
    let w = |n, u, ip, more| dev(n, u, "windows", ip, more);
    let found = Net::parse(&status(&[w("MINE", 11, "100.64.0.2", ""), dev("PHONE", 11, "iOS", "100.64.0.3", ""), w("OTHER", 12, "100.64.0.4", ""), w("TAGGED", 11, "100.64.0.5", r#","Tags":["tag:x"]"#),
        w("ODDTAG", 11, "100.64.0.9", r#","Tags":{"a":"tag:x"}"#), w("SHARED", 99, "100.64.0.6", r#","ShareeNode":true"#),
        w("ROUTER", 12, "100.64.0.7", r#","ExitNodeOption":true,"PrimaryRoutes":["192.168.1.0/24"],"AllowedIPs":["100.64.0.7/32","192.168.1.0/24","0.0.0.0/0"]"#),
        w("MYROUTER", 11, "100.64.0.8", r#","Tags":null,"AllowedIPs":["100.64.0.8/32","192.168.1.0/24","0.0.0.0/0"]"#), w("NOIP", 11, "", ""), "null".into(), "5".into()])).unwrap();
    let all: Vec<String> = found.peers.iter().map(|p| format!("{}{}", p.name, p.address)).collect();
    assert_eq!(all.join(" "), "MINE100.64.0.2 MYROUTER100.64.0.8", "only the same person's own Windows PCs, by their own address");
    assert_eq!(found.me, Some(Ipv4Addr::new(100, 64, 0, 1)));
    for s in ["", "null", "[]", "5", "{}", r#"{"BackendState":"Stopped"}"#, r#"{"BackendState":"Running","Self":null}"#, r#"{"BackendState":"Running","Self":{"UserID":0},"Peer":{"a":{"UserID":0,"OS":"windows","TailscaleIPs":["100.64.0.2"]}}}"#] {
        assert_eq!(Net::parse(s), None, "no Tailscale in {s}");
    }
    assert!(Net::parse(r#"{"BackendState":"Running","Self":{"UserID":1,"TailscaleIPs":5},"Peer":[1]}"#).unwrap().peers.is_empty(), "other JSON: nobody");
    let twins = Net::parse(&status(&[w("LAPTOP", 11, "100.64.0.2", ""), w("Laptop", 11, "100.64.0.3", ""), w("", 11, "100.64.0.4", "")])).unwrap().peers;
    let names: std::collections::HashSet<String> = twins.iter().map(|p| p.name.to_lowercase()).collect();
    assert!(names.len() == 3 && !names.contains(""), "two PCs with one name, and one without a name, are told apart: {names:?}");
}

#[test]
fn serving() {
    let (dir, port) = (Folder::new(), free());
    let home = Link::new(|| None, port, dir.at("link-off"));
    home.set_answer(r#"{"x":1}"#);
    home.set_net(net(true, &[]));
    home.listen();
    assert_eq!(read(port, 3000), "", "a stranger gets nothing");
    home.set_net(net(true, &["P"]));
    assert_eq!(read(port, 3000), r#"{"x":1}"#, "an own PC gets the list");
    home.set_on(false).unwrap();
    assert_eq!(read(port, 3000), "", "switched off: nothing at once");
    home.set_on(true).unwrap();

    // One that takes the list very slowly must not keep the others waiting.
    home.set_answer("x".repeat(30_000_000));
    let slow = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    slow.set_recv_buffer_size(4096).unwrap();
    slow.connect(&SocketAddr::from((LO, port)).into()).unwrap();
    let mut slow = TcpStream::from(slow);
    let is_over = Arc::new(AtomicBool::new(false));
    let over = is_over.clone();
    let t = thread::spawn(move || { let mut b = vec![0; 200_000]; while !over.load(SeqCst) && slow.read(&mut b).is_ok_and(|n| n > 0) { sleep(200); } });
    sleep(500);
    home.set_answer("{}");
    let clock = Instant::now();
    assert_eq!(read(port, 25_000), "{}");
    assert!(clock.elapsed().as_secs() < 10, "a slow reader does not block the rest");
    is_over.store(true, SeqCst);
    t.join().unwrap();

    // Reset while waiting in line.
    home.set_answer("x".repeat(30_000_000));
    let stuck = TcpStream::connect((LO, port)).unwrap();
    sleep(300);
    home.set_answer("{}");
    for _ in 0..4 { let c = TcpStream::connect((LO, port)).unwrap(); socket2::SockRef::from(&c).set_linger(Some(Duration::ZERO)).unwrap(); }
    sleep(4500);
    drop(stuck);
    assert_eq!(read(port, 3000), "{}", "connections that were reset in line do not end the listener");

    home.listener.lock().unwrap().as_ref().unwrap().0.break_it();
    sleep(300);
    assert_eq!(read(port, 1000), "no line");
    home.listen();
    assert_eq!(read(port, 3000), "{}", "a listener that broke is started again");
    home.stop_listening();
    assert_eq!(read(port, 1000), "no line", "stopped at once");
}

#[test]
fn port_is_not_shared() {
    let port = free();
    let one = Listener::start(LO, port, |_, _| {}).unwrap();
    assert!(Listener::start(LO, port, |_, _| {}).is_err());
    let other = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
    other.set_reuse_address(true).unwrap();
    assert!(other.bind(&SocketAddr::from((LO, port)).into()).is_err(), "another program can't take the port over");
    drop(one);
    assert!(Listener::start(LO, port, |_, _| {}).is_ok());
}

#[test]
fn asking() {
    let dir = Folder::new();
    let say = Arc::new(Mutex::new(String::new()));
    let words = say.clone();
    let port = fake(move |mut c| { let s = words.lock().unwrap().clone(); let _ = c.write_all(s.as_bytes()); });
    let asks = Link::new(|| None, port, dir.at("link-off"));
    let peer = Peer { name: "EVIL".into(), address: LO };
    let now = time::now();
    let old = format!(r#"{{"chats":[{{"id":"old","title":"From an old version","lastAt":{now},"tokens":5}}]}}"#);
    let many = format!(r#"{{"chats":[{}]}}"#, vec![r#"{"id":null,"title":5,"lastAt":"x"}"#; 2000].join(","));
    let evil = format!(r#"{{"pc":"FAKE","at":1e300,"limitsAt":{now},"limits":[{{"kind":"five_hour","percentUsed":1e308,"resetsAt":"9999-12-31T23:59:59Z"}}],"chats":[{{"id":"q","title":"t","lastAt":{now},"tokens":1e308,"windowTokens":-1e308}}]}}"#);
    let (deep, long) = ("[".repeat(50_000), " ".repeat(3_000_000));
    for s in ["", "null", "[]", "{", "not json", "5", r#"{"chats":5,"limits":"x"}"#, r#"{"chats":[null,5,[],{}],"limits":[null,7]}"#, r#"{"chats":{"a":{"id":"1"}}}"#, &evil, &deep, &many, &long, &old] {
        *say.lock().unwrap() = s.into();
        asks.ask(&peer);
        for l in list::merge(&asks.others(time::now())) {
            assert_eq!(str(&l, "pc"), "EVIL");
            assert!(num(&l, "at") <= time::now() as f64 && items(&l, "chats").len() <= 300);
            for c in items(&l, "chats") { assert!((0.0..=1e12).contains(&num(c, "tokens")) && num(c, "windowTokens") >= 0.0 && num(c, "lastAt") <= time::now() as f64); }
            for l in items(&l, "limits") { assert!(num(l, "percentUsed") <= 1000.0 && str(l, "resetsAt").is_empty()); }
        }
    }
    let seen = asks.others(time::now());
    assert!(seen.len() == 1 && str(&seen[0], "counts").is_empty() && str(&items(&seen[0], "chats")[0], "id") == "old", "an old version is shown, and can be told by its missing counts");
    asks.set_on(false).unwrap();
    asks.ask(&peer);
    assert!(asks.others(time::now()).is_empty(), "switched off: lists are gone and none comes in");
}

#[test]
fn one_that_never_finishes() {
    let dir = Folder::new();
    let port = fake(|mut c| while c.write_all(b" ").is_ok() { sleep(500); });
    let held = Link::new(|| None, port, dir.at("off"));
    let clock = Instant::now();
    held.ask(&Peer { name: "DRIP".into(), address: LO });
    assert!(clock.elapsed().as_secs() < 12, "a PC that never finishes is given up");
}

#[test]
fn tailscale_stops_making_sense() {
    let (dir, port) = (Folder::new(), free());
    let n = Arc::new(AtomicU32::new(0));
    let turns = n.clone();
    let odd = Link::new(move || (turns.fetch_add(1, SeqCst) == 0).then(|| net(true, &["P"])), port, dir.at("off"));
    odd.set_answer(r#"{"list":1}"#);
    odd.start();
    assert!(until(3.0, || odd.found().len() == 1 && read(port, 3000) == r#"{"list":1}"#), "running: answers");
    odd.set_on(false).unwrap();
    sleep(6000);
    odd.set_on(true).unwrap();
    assert!(until(12.0, || n.load(SeqCst) >= 2) && until(2.0, || odd.found().is_empty()), "Tailscale's answer makes no sense: nobody is let in");
    assert!(until(2.0, || read(port, 500) == "no line"), "and nothing listens");
}

#[test]
fn how_often_tailscale_is_asked() {
    let (dir, port) = (Folder::new(), free());
    let n = Arc::new(AtomicU32::new(0));
    let turns = n.clone();
    let link = Link::new(move || { turns.fetch_add(1, SeqCst); Some(net(true, &[])) }, port, dir.at("off"));
    let mut wait = Wait { moves: moves::count(), ..Default::default() };
    let mut at = Vec::new();
    for turn in 0..80 { let was = n.load(SeqCst); wait.moves = moves::count(); link.turn(&mut wait); if n.load(SeqCst) > was { at.push(turn); } }
    assert_eq!(at, [0, 12, 72], "after a minute, and every five once nothing changed");
    wait.moves = wait.moves.wrapping_add(1);
    link.turn(&mut wait);
    assert_eq!(n.load(SeqCst), 4, "at once on another network");
}

#[test]
fn switch_that_can_not_be_changed() {
    let (dir, port) = (Folder::new(), free());
    let off = dir.at("off");
    let link = Link::new(|| None, port, &off);
    link.set_on(false).unwrap();
    let mut how = fs::metadata(&off).unwrap().permissions();
    how.set_readonly(true);
    fs::set_permissions(&off, how).unwrap();
    let done = link.set_on(true);
    assert_eq!(done.is_ok(), link.is_on(), "a switch file that can't be deleted does no harm, and the switch says how it is");
    let in_way = Link::new(|| None, port, dir.at("no such folder").join("off"));
    assert!(in_way.set_on(false).is_err() && in_way.is_on());
}

#[test]
fn both_ways_at_once() {
    let l = |pc: &str, at: i64, title: &str| json!({ "pc": pc, "at": at, "chats": [{ "id": "1", "title": title }] });
    let now = time::now();
    let (one, two) = (list::merge(&[l("Laptop", now, "a"), l("LAPTOP", now - 9, "b")]), list::merge(&[l("Laptop", now - 9, "a"), l("LAPTOP", now, "b")]));
    assert!(str(&one[0], "pc") == "Laptop" && str(&two[0], "pc") == "Laptop", "a PC connected in two ways keeps one name");
    assert_eq!((str(&items(&one[0], "chats")[0], "title"), str(&items(&two[0], "chats")[0], "title")), ("a", "b"));
    let order = list::merge(&[l("LONG-NAME-OF-THIS-PC", now - 3_600_000, "stale"), l("LONG-NAME-OF-TH", now, "new")]);
    assert_eq!(str(&order[0], "pc"), "LONG-NAME-OF-TH", "an hour-old list does not go before a new one of the same chats");
}

#[test]
fn programs_are_ended_in_time() {
    let me = std::env::current_exe().unwrap();
    assert!(output(&me, &["--list"], Duration::from_secs(10)).unwrap().contains("programs_are_ended_in_time"));
    let clock = Instant::now();
    assert_eq!(output(&me, &["--ignored", "--exact", "link::tests::sleeper"], Duration::from_secs(1)), None);
    assert!(clock.elapsed().as_secs() < 5);
}
#[test]
#[ignore = "only started by the test above"]
fn sleeper() { sleep(20_000); }
