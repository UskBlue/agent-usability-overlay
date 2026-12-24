// tests/PcsTest.cs, on 127.0.0.1 only.
use super::*;
use crate::{menu::Menu, testing::*};
use std::{fs, net::TcpListener, sync::atomic::{AtomicU32, Ordering::SeqCst}};

fn chats(title: &str) -> String { format!(r#"{{"chats":[{{"id":"{title}","title":"{title}","tokens":5}}]}}"#) }
fn titles(p: &Pcs) -> String { p.others(time::now()).iter().map(|l| format!("{}:{}", str(l, "pc"), items(l, "chats").iter().map(|c| str(c, "title")).collect::<Vec<_>>().join("+"))).collect::<Vec<_>>().join(",") }
fn says(how: Result<String, Trouble>) -> String { how.unwrap_or_else(|t| t.0) }
fn is_closed(port: u16) -> bool { TcpStream::connect((LO, port)).is_err() }

/// PCs with one code, each with a file of its own.
struct Home { dir: Folder, code: String, n: AtomicU32 }
impl Home {
    fn new() -> Home { Home { dir: Folder::new(), code: new_code(), n: AtomicU32::new(0) } }
    fn pc(&self, name: &str, port: u16, ask: u16) -> Pcs { let p = Pcs::on(self.dir.at(&format!("h{}.json", self.n.fetch_add(1, SeqCst))), name, LO, port, ask); p.set_code(&self.code); p }
}

#[test]
fn codes_and_addresses() {
    let all: std::collections::HashSet<String> = (0..200).map(|_| new_code()).collect();
    assert!(all.len() == 200 && all.iter().all(|c| clean_code(c).is_some()), "codes are good and all different");
    let code = new_code();
    for bad in ["", "1234", "password", &code[1..], &format!("{code}A"), &code.replace(&code[..1], "0")] { assert_eq!(clean_code(bad), None, "short or mistyped codes are not taken"); }
    for (typed, want) in [(" MY-PC ", "MY-PC"), ("http://192.168.1.20/", "192.168.1.20"), ("\\\\MY-PC", "MY-PC"), ("HTTPS://my_pc.home//", "my_pc.home")] { assert_eq!(clean_address(typed).as_deref(), Some(want)); }
    for bad in ["", "a b", "x;y", "-a", "a/b", "a:1", "a.", "https:", "é"] { assert_eq!(clean_address(bad), None, "{bad}"); }
}

#[test]
fn the_whole_way() {
    let (dir, pa, pb, px) = (Folder::new(), free(), free(), TcpListener::bind((LO, 0)).unwrap());
    let ask = px.local_addr().unwrap().port();
    let home = Pcs::on(dir.at("a.json"), "HOME", LO, pa, pb);
    // The laptop asks through a line that writes down all that passes.
    let lap = Pcs::on(dir.at("b.json"), "LAPTOP", LO, pb, ask);
    home.set_answer(chats("Åsas secret plan"));
    lap.set_answer(chats("Laptop chat"));

    home.turn();
    assert!(is_closed(pa), "without a code nothing listens");
    assert!(says(lap.add("127.0.0.1")).starts_with("Make a code"), "asks for a code first");
    let code = new_code();
    home.set_code(&code);
    home.turn();
    lap.set_code(&home.code().to_lowercase());
    assert!(home.code() == lap.code() && home.code().len() == 23, "the code can be copied over as shown");
    let away = Pcs::on("", "LAPTOP", LO, 0, free());
    away.set_code(&code);
    assert!(says(away.add("127.0.0.1")).starts_with("Couldn't reach it"), "a PC that is off says so");

    let seen: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let log = seen.clone();
    thread::spawn(move || for c in px.incoming().flatten() {
        let to = TcpStream::connect((LO, pa)).unwrap();
        for (mut from, mut to) in [(c.try_clone().unwrap(), to.try_clone().unwrap()), (to, c)] {
            let log = log.clone();
            let at = { let mut l = log.lock().unwrap(); l.push(Vec::new()); l.len() - 1 };
            thread::spawn(move || {
                let mut b = [0; 4096];
                while let Ok(n @ 1..) = from.read(&mut b) { log.lock().unwrap()[at].extend(&b[..n]); if to.write_all(&b[..n]).is_err() { break; } }
                let _ = to.shutdown(std::net::Shutdown::Both);
            });
        }
    });

    let said = says(lap.add("127.0.0.1"));
    assert_eq!((said.as_str(), titles(&lap).as_str(), titles(&home).as_str()), ("Connected to HOME. Both PCs now show each other's chats.", "HOME:Åsas secret plan", "LAPTOP:Laptop chat"), "added on one PC, both show each other's chats");
    lap.add("127.0.0.1").unwrap();
    assert!(lap.all().len() == 1 && Pcs::on(dir.at("b.json"), "LAPTOP", LO, pb, pa).all()[0].name == "HOME", "kept for next time, and only once");
    sleep(200);
    let (asked, all) = { let s = seen.lock().unwrap(); (s[0].clone(), s.concat()) };
    let wire = String::from_utf8_lossy(&all);
    assert!(all.len() > 300 && !["secret", "chats", "HOME", &code].iter().any(|w| wire.contains(*w)), "nothing readable passes on the network, nor the code");

    home.set_answer(chats("Newer"));
    assert!(talk(pa, &asked, false).len() == 32 && titles(&home) == "LAPTOP:Laptop chat", "a recorded exchange, played again, gets no answer");
    assert_eq!(talk(pa, b"GET / HTTP/1.1\r\nHost: x\r\n\r\n", true).len(), 32, "a stranger gets 32 random bytes and nothing else");
    for n in [[0x7f, 0xff, 0xff, 0xff], [0xff; 4], [0, 0, 0, 63], [0, 0x10, 0, 1]] { assert_eq!(talk(pa, &[&[0; 32][..], &n].concat(), false).len(), 32, "a huge or odd message is refused"); }
    for at in [40, 60, asked.len() - 1] { let mut broken = asked.clone(); broken[at] ^= 1; assert_eq!(talk(pa, &broken, false).len(), 32, "a changed message is refused"); }
    let clock = Instant::now();
    assert!(talk(pa, &[0], false).len() == 32 && clock.elapsed().as_secs_f64() < 9.4, "somebody who just waits is cut off");

    lap.set_code(&new_code());
    assert_eq!(titles(&lap), "");
    assert!(says(lap.add("127.0.0.1")).contains("code is different") && titles(&lap).is_empty() && titles(&home) == "LAPTOP:Laptop chat", "another code: no lists either way");
    lap.set_code(&code);
    lap.turn();
    assert_eq!(titles(&lap), "HOME:Newer", "the same code again: it connects by itself");
    let me = Pcs::on(dir.at("c.json"), "home", LO, free(), pa);
    me.set_code(&code);
    assert!(says(me.add("127.0.0.1")) == "That is this PC" && me.all().is_empty(), "itself is not added");
    lap.remove(lap.all()[0].id());
    assert!(lap.all().is_empty() && titles(&lap).is_empty(), "removed is gone");
    home.set_code("");
    home.turn();
    assert!(is_closed(pa), "code taken away: it stops listening");
}

#[test]
fn merged_and_menu() {
    let merged = list::merge(&[json!({ "pc": "home", "at": 5 }), json!({ "pc": "HOME", "at": 9 }), json!({ "pc": "other", "at": 1 })]);
    assert!(merged.len() == 2 && num(&merged[0], "at") == 9.0, "a PC connected in two ways shows once");
    assert_eq!(num(&list::merge(&[json!({ "pc": "X", "at": time::now(), "limitsAt": 1e300 })])[0], "limitsAt"), 0.0, "a list that came over Tailscale is cleaned too");

    let (mut menu, pcs) = (Menu::default(), Pcs::on("", "NEW", LO, 0, 0));
    assert_eq!(menu.code_button(&pcs), "Make a code");
    menu.press_code(&pcs);
    let made = pcs.code();
    assert!(!made.is_empty() && menu.code_button(&pcs) == "New code");
    menu.press_code(&pcs);
    assert!(pcs.code() == made && menu.code_button(&pcs) == "Sure? The old one stops working", "asks before replacing it");
    menu.press_code(&pcs);
    assert_ne!(pcs.code(), made);
    let now = pcs.code();
    assert!(!menu.press_connect(&pcs, "ABC") && menu.words.starts_with("That code isn't complete") && pcs.code() == now);
    assert!(menu.press_connect(&pcs, &made) && pcs.code() == made && !menu.press_connect(&pcs, &made), "one try at a time");
    menu.connected(pcs.add("a b"));
    assert!(menu.words.starts_with("Type the other PC's name"));
}

#[test]
fn kept_safely() {
    let dir = Folder::new();
    let file = dir.at("keep.json");
    let load = || Pcs::on(&file, "ME", LO, 0, 0).code();
    let keep = Pcs::on(&file, "ME", LO, 0, 0);
    keep.set_code(&new_code());
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
        keep.set_code(&new_code());
        drop(held);
        assert!(!load().is_empty(), "pcs.json that is held by another program stays whole");
    }
    keep.set_code(&new_code());
    assert!(load() == keep.code() && !dir.at("keep.json.new").exists(), "and is written once it is free, with nothing half done beside it");
    fs::write(&file, "{\"code\":\"AB").unwrap();
    assert!(!load().is_empty(), "one that is not whole: the version before it");
    fs::write(&file, format!("\u{feff}{{\"code\":\"{}\",\"pcs\":[{{\"address\":\"a/b\"}},{{\"address\":\"PC\",\"name\":5}},7]}}", new_code())).unwrap();
    assert!(!load().is_empty() && Pcs::on(&file, "ME", LO, 0, 0).all().iter().map(|p| p.address.as_str()).eq(["PC"]), "only addresses that can be");
}

#[test]
fn silent_strangers() {
    let h = Home::new();
    let (p1, p2) = (free(), free());
    let home = h.pc("QUIET", p1, p2);
    home.turn();
    let silent: Vec<_> = (0..12).map(|_| {
        let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).unwrap();
        s.bind(&SocketAddr::from(([127, 0, 0, 2], 0)).into()).unwrap();
        s.connect(&SocketAddr::from((LO, p1)).into()).unwrap();
        s
    }).collect();
    sleep(200);
    let said = says(h.pc("MINE", p2, p1).add("127.0.0.1"));
    assert!(said.starts_with("Connected"), "12 silent strangers: the own PC still gets in, says {said}");
    drop(silent);
    assert!(until(2.0, || home.0.callers.lock().unwrap().is_empty()), "their places are free again");
}

#[test]
fn renamed() {
    let h = Home::new();
    let (p1, p2) = (free(), free());
    let home = h.pc("HOME2", p1, p2);
    home.set_answer(chats("x"));
    let first = h.pc("OLDNAME", p2, p1);
    first.set_answer(chats("y"));
    first.turn();
    home.add("127.0.0.1").unwrap();
    first.stop();
    for name in ["NEWNAME", "NewName"] {
        let next = h.pc(name, p2, p1);
        next.set_answer(chats("y"));
        next.turn();
        home.turn();
        assert_eq!(titles(&home), format!("{name}:y"), "a renamed PC is listed once, also when only its capitals changed");
    }
}

#[test]
fn lists_that_do_no_harm() {
    let h = Home::new();
    let now = time::now();
    let soon = now + 60_000;
    let q = |n: i32, from: &str, more: &str| (0..n).map(|i| format!(r#"{{"id":"{from}{i}","lastAt":{now},{more}}}"#)).collect::<Vec<_>>().join(",");
    for (what, bad) in [
        ("limits read at an impossible time", r#"{"limitsAt":1e300,"limits":[{"kind":"five_hour","percentUsed":5}]}"#.to_string()),
        ("limits read tomorrow", format!(r#"{{"limitsAt":{},"limits":[{{"kind":"made_up","percentUsed":5}}]}}"#, now + time::DAY)),
        ("a percent that is no number", format!(r#"{{"limitsAt":{soon},"limits":[{{"kind":"made_up","percentUsed":NaN}}]}}"#)),
        ("a reset in the year 1", format!(r#"{{"limitsAt":{soon},"limits":[{{"kind":"five_hour","percentUsed":5,"resetsAt":"0001-01-01T00:00:00Z"}}]}}"#)),
        ("a chat used at an impossible time", r#"{"chats":[{"id":"q","lastAt":1e300}]}"#.into()),
        ("more tokens than can be added up", format!(r#"{{"chats":[{}]}}"#, q(3, "q", r#""windowTokens":9e18"#))),
        ("15000 chats", format!(r#"{{"chats":[{}]}}"#, q(15_000, "z", r#""status":"busy""#))),
    ] {
        let (p1, p2) = (free(), free());
        let home = h.pc("HOME", p1, p2);
        home.turn();
        let evil = h.pc("EVIL", p2, p1);
        evil.set_answer(bad);
        assert!(says(evil.add("127.0.0.1")).starts_with("Connected") && titles(&home).starts_with("EVIL"), "{what}: not sent");
        for l in list::merge(&home.others(time::now())) {
            assert!(num(&l, "limitsAt") < (time::now() + 600_000) as f64 && items(&l, "chats").len() <= 300, "{what}");
            assert!(items(&l, "limits").iter().all(|l| (0.0..=1000.0).contains(&num(l, "percentUsed")) && str(l, "resetsAt").is_empty()), "{what}");
            assert!(items(&l, "chats").iter().all(|c| num(c, "lastAt") <= time::now() as f64 && num(c, "windowTokens") <= 1e12), "{what}");
        }
    }
    let (p1, p2) = (free(), free());
    let home = h.pc("HOME", p1, p2);
    home.turn();
    let other = h.pc("OTHER", p2, p1);
    other.set_answer(format!(r#"{{"counts":"all","chats":[{{"id":"new","lastAt":{now},"windowTokens":1000,"windowCost":7}},{{"id":"old","lastAt":{now},"windowTokens":1000}}]}}"#));
    other.add("127.0.0.1").unwrap();
    let l = &home.others(now)[0];
    assert!(str(l, "counts") == "all" && num(&items(l, "chats")[0], "windowCost") == 7.0 && num(&items(l, "chats")[1], "windowCost") == 0.0, "what another PC's tokens cost comes over");
}

#[test]
fn bad_luck() {
    let h = Home::new();
    let (pa, pb) = (free(), free());
    let home = h.pc("HOME", pa, pb);
    home.turn();
    for i in 0..40 { h.pc(&format!("MADE-UP-{i}"), pb, pa).add("127.0.0.1").unwrap(); }
    assert_eq!(home.others(time::now()).len(), 20, "made-up names do not pile up");

    let lap = h.pc("LAPTOP", pb, pa);
    home.set_answer("not a list");
    assert!(says(lap.add("127.0.0.1")).starts_with("It didn't answer as it should"), "an answer that makes no sense says so");
    home.set_answer("x".repeat(MOST));
    assert!(lap.add("127.0.0.1").is_err(), "nor is one that is too long sent");
    home.set_answer(chats("Fine"));
    assert!(says(lap.add("0.0.0.0")).starts_with("Couldn't reach it"), "an address nobody can have says so");
    lap.remove(lap.all().last().unwrap().id());

    // The listener breaks by itself.
    home.0.listener.lock().unwrap().as_ref().unwrap().break_it();
    assert!(until(2.0, || is_closed(pa)));
    home.turn();
    assert!(says(lap.add("127.0.0.1")).starts_with("Connected"), "a listener that broke is started again");

    // Another program has the port.
    let taken = TcpListener::bind((LO, pb)).unwrap();
    home.set_answer(chats("Still asked"));
    lap.turn();
    assert!(titles(&lap) == "HOME:Still asked" && lap.0.listener.lock().unwrap().is_none(), "with its port taken, it still asks the others");
    drop(taken);
    lap.turn();
    assert!(lap.0.listener.lock().unwrap().is_some(), "and listens once the port is free");
    lap.stop();

    // Somebody with the old code, who had connected just before it changed.
    let mut c = TcpStream::connect((LO, pa)).unwrap();
    let mut both = take(&mut c, 32).unwrap();
    both.extend([0; 32]);
    let old = clean_code(&home.code()).unwrap();
    home.set_code(&new_code());
    c.write_all(&both[32..]).unwrap();
    send(&mut c, &seal(&old, "ask", &both, r#"{"pc":"OLD","list":""}"#)).unwrap();
    assert!(read_all(&mut c).is_empty(), "a new code also cuts off who was connected already");

    // Eleven are too many.
    let full = Pcs::on("", "FULL", LO, 0, free());
    full.set_code(&old);
    thread::scope(|s| for i in 1..=10 { let full = &full; s.spawn(move || full.add(&format!("127.0.0.{i}"))); });
    assert_eq!(says(full.add("127.0.0.11")), "Ten PCs is the most");
}

#[test]
fn four_that_hang() {
    let h = Home::new();
    let port = fake(|c| { sleep(20_000); drop(c); });
    let many = h.pc("MANY", free(), port);
    { let mut pcs = many.0.pcs.lock().unwrap(); for id in 0..4 { pcs.1.push(Pc { id, address: "127.0.0.1".into(), name: String::new(), at: 0 }); } }
    let clock = Instant::now();
    many.turn();
    assert!(clock.elapsed().as_secs() < 11, "four PCs that hang take no longer than one");
}

#[test]
fn removed_while_asked() {
    let h = Home::new();
    let (pa, hold) = (free(), TcpListener::bind((LO, 0)).unwrap());
    let slow = hold.local_addr().unwrap().port();
    let home = h.pc("HOME", pa, 1);
    home.turn();
    let (gate, wait) = mpsc::channel();
    thread::spawn(move || {
        let (mut c, mut to) = (hold.accept().unwrap().0, TcpStream::connect((LO, pa)).unwrap());
        let (mut a, mut b) = (c.try_clone().unwrap(), to.try_clone().unwrap());
        thread::spawn(move || io::copy(&mut a, &mut b));
        c.write_all(&take(&mut to, 32).unwrap()).unwrap();
        wait.recv().unwrap(); // The answer of the real one comes late.
        let _ = io::copy(&mut to, &mut c);
    });
    let late = h.pc("LATE", free(), slow);
    let said = thread::scope(|s| {
        let adding = s.spawn(|| says(late.add("127.0.0.1")));
        sleep(1000);
        late.remove(late.all()[0].id());
        gate.send(()).unwrap();
        adding.join().unwrap()
    });
    assert_eq!((said.as_str(), late.all().len(), titles(&late).as_str()), (GONE, 0, ""), "removed while it was being asked: it does not come back");
}

#[test]
fn names_show_what_they_are() {
    let p = Pcs::on("", "ME", LO, 0, 0);
    p.0.keep(r#"{"pc":" \u202eLAP\u0007\u200bTOP ","list":""}"#, None, "").unwrap();
    p.0.keep(&format!(r#"{{"pc":"{}","list":""}}"#, "n".repeat(90)), None, "").unwrap();
    assert_eq!(p.others(time::now()).iter().map(|l| str(l, "pc").to_string()).collect::<Vec<_>>(), ["LAPTOP".to_string(), "n".repeat(40)]);
    assert!(p.others(time::now() + time::DAY + 1000).is_empty(), "a day later they are gone");
    let _ = here(); // Only that it does not fail: what it says is about this PC.
}
