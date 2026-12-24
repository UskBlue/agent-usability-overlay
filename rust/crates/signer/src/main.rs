//! Makes the key for releases and signs with it. The secret key is only ever in its own file: it is never printed.
use ed25519_dalek::{Signer, SigningKey};
use overlay_net::update::{self, Keys, Signature};
use std::{fs, io::Write, path::Path, process::ExitCode};

const HOW: &str = "overlay-sign new-key KEYFILE\noverlay-sign public KEYFILE\noverlay-sign fits KEYFILE            whether the overlay takes what this key signs\noverlay-sign sign KEYFILE FILE        writes FILE.sig\noverlay-sign check FILE               looks at FILE.sig as the overlay does";
const BEFORE: &str = "secret-key ";

fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.is_ascii() { return None; }
    let mut out = [0; 32];
    for (i, b) in out.iter_mut().enumerate() { *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?; }
    Some(out)
}
fn new_key(file: &Path) -> Result<SigningKey, String> {
    let mut seed = [0; 32];
    getrandom::getrandom(&mut seed).map_err(|e| e.to_string())?;
    if let Some(folder) = file.parent() { fs::create_dir_all(folder).map_err(|e| e.to_string())?; }
    // Never over a key that is there: a lost key can't be made again.
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let text = format!("The secret key that signs the overlay's updates.\r\nKeep a copy on a USB stick. Never share it, and never put it on GitHub.\r\n{BEFORE}{}\r\n", hex(&seed));
    f.write_all(text.as_bytes()).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    read_key(file)
}
fn read_key(file: &Path) -> Result<SigningKey, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let seed = text.lines().find_map(|l| unhex(l.strip_prefix(BEFORE)?.trim())).ok_or("There is no key in that file")?;
    Ok(SigningKey::from_bytes(&seed))
}
fn fits(key: &SigningKey) -> bool { Keys(update::KEYS).is_good(b"x", &key.sign(b"x").to_bytes()) }

fn run(args: &[String]) -> Result<String, String> {
    let of = |f: &str| format!("{f}.sig");
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["new-key", key] => Ok(hex(new_key(Path::new(key))?.verifying_key().as_bytes())),
        ["public", key] => Ok(hex(read_key(Path::new(key))?.verifying_key().as_bytes())),
        ["fits", key] => if fits(&read_key(Path::new(key))?) { Ok("This key fits the overlay.".into()) } else { Err("The overlay does not take what this key signs.".into()) },
        ["sign", key, file] => {
            let data = fs::read(file).map_err(|e| e.to_string())?;
            fs::write(of(file), read_key(Path::new(key))?.sign(&data).to_bytes()).map_err(|e| e.to_string())?;
            Ok(format!("Signed {file}"))
        }
        ["check", file] => {
            let (data, signature) = (fs::read(file).map_err(|e| e.to_string())?, fs::read(of(file)).map_err(|e| e.to_string())?);
            if Keys(update::KEYS).is_good(&data, &signature) { Ok("The signature is good.".into()) } else { Err("The signature is not good.".into()) }
        }
        _ => Err(HOW.into()),
    }
}

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) { Ok(t) => { println!("{t}"); ExitCode::SUCCESS } Err(t) => { eprintln!("{t}"); ExitCode::FAILURE } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_key_signs_and_only_its_own_signature_is_good() {
        let dir = std::env::temp_dir().join(format!("overlay-sign-{}", std::process::id()));
        let file = dir.join("a.key");
        let key = new_key(&file).unwrap();
        assert_eq!(read_key(&file).unwrap().to_bytes(), key.to_bytes());
        assert!(new_key(&file).is_err(), "a key is never written over");
        assert_eq!(read_key(&file).unwrap().to_bytes(), key.to_bytes());
        let public: &'static [[u8; 32]] = vec![key.verifying_key().to_bytes()].leak();
        let good = key.sign(b"the list").to_bytes();
        assert!(Keys(public).is_good(b"the list", &good));
        assert!(!Keys(public).is_good(b"the lisT", &good), "a changed list");
        for i in [0, 31, 32, 63] { let mut bad = good; bad[i] ^= 1; assert!(!Keys(public).is_good(b"the list", &bad), "changed at {i}"); }
        for bad in [&good[..63], &[], &[0; 64], &[good.as_slice(), &[0]].concat()] { assert!(!Keys(public).is_good(b"the list", bad)); }
        let other = SigningKey::from_bytes(&[7; 32]);
        assert!(!Keys(public).is_good(b"the list", &other.sign(b"the list").to_bytes()), "someone else's key");
        assert!(!Keys(&[]).is_good(b"the list", &good), "no key at all");
        assert!(!fits(&other));
        fs::remove_dir_all(dir).unwrap();
    }
}
