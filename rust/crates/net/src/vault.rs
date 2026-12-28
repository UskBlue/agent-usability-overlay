//! Encrypts a few bytes so that only this person on this PC can read them again, with what Windows itself has for it. A copy of the file is of no
//! use elsewhere. Where there is no such thing, nothing is kept.

/// Told to Windows with each, so that another program does not read them by chance.
#[cfg(windows)]
const FOR: &[u8] = b"agent-usability-overlay quiet sending";

#[cfg(windows)]
pub fn seal(bare: &[u8]) -> Option<Vec<u8>> { turn(bare, true) }
#[cfg(windows)]
pub fn open(sealed: &[u8]) -> Option<Vec<u8>> { turn(sealed, false) }
#[cfg(not(windows))]
pub fn seal(_: &[u8]) -> Option<Vec<u8>> { None }
#[cfg(not(windows))]
pub fn open(_: &[u8]) -> Option<Vec<u8>> { None }

#[cfg(windows)]
fn turn(from: &[u8], seals: bool) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB}};
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let (from, with) = (blob(from), blob(FOR));
    let mut to = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if seals { CryptProtectData(&from, null(), &with, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, null_mut(), &with, null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) };
        if ok == 0 || to.pbData.is_null() { return None; }
        let all = std::slice::from_raw_parts_mut(to.pbData, to.cbData as usize);
        let out = all.to_vec();
        all.fill(0);
        LocalFree(to.pbData.cast());
        Some(out)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let sealed = seal(b"made up").unwrap();
        assert!(!sealed.windows(7).any(|w| w == b"made up"));
        assert_eq!(open(&sealed).as_deref(), Some(&b"made up"[..]));
        let mut broken = sealed.clone();
        *broken.last_mut().unwrap() ^= 1;
        assert_eq!((open(&broken), open(b"")), (None, None));
    }
}
