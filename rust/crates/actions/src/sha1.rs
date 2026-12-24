//! SHA-1, only to tell files and folders apart, as the C# version wrote it down.
pub fn sum(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut blocks = data.chunks_exact(64);
    for b in &mut blocks { block(&mut h, b); }
    let rest = blocks.remainder();
    let mut end = [0u8; 128];
    end[..rest.len()].copy_from_slice(rest);
    end[rest.len()] = 0x80;
    let size = if rest.len() < 56 { 64 } else { 128 };
    end[size - 8..size].copy_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for b in end[..size].as_chunks::<64>().0 { block(&mut h, b); }
    let mut all = [0; 20];
    for (to, from) in all.as_chunks_mut::<4>().0.iter_mut().zip(h) { to.copy_from_slice(&from.to_be_bytes()); }
    all
}

fn block(h: &mut [u32; 5], data: &[u8]) {
    let mut w = [0u32; 80];
    for (w, b) in w.iter_mut().zip(data.chunks_exact(4)) { *w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]); }
    for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1); }
    let [mut a, mut b, mut c, mut d, mut e] = *h;
    for (i, w) in w.iter().enumerate() {
        let (f, k) = match i / 20 { 0 => (d ^ (b & (c ^ d)), 0x5A827999u32), 1 => (b ^ c ^ d, 0x6ED9EBA1), 2 => ((b & c) | (d & (b | c)), 0x8F1BBCDC), _ => (b ^ c ^ d, 0xCA62C1D6) };
        let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
        (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
    }
    for (h, v) in h.iter_mut().zip([a, b, c, d, e]) { *h = h.wrapping_add(v); }
}

/// The first eight hex digits.
pub fn short(text: &str) -> String { sum(text.as_bytes())[..4].iter().map(|b| format!("{b:02x}")).collect() }

/// In base 64, as sync.json holds it.
pub fn text(data: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(28);
    for part in sum(data).chunks(3) {
        let n = (part[0] as u32) << 16 | (*part.get(1).unwrap_or(&0) as u32) << 8 | *part.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { s.push(if i <= part.len() { SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_sums() {
        assert_eq!(super::text(b""), "2jmj7l5rSw0yVb/vlWAYkK/YBwk=");
        assert_eq!(super::text(b"abc"), "qZk+NkcGgWq6PiVxeFDCbJzQ2J0=");
        assert_eq!(super::short("abc"), "a9993e36");
        assert_eq!(super::short(&"a".repeat(1_000_000)), "34aa973c");
        assert_eq!(super::short("abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "84983e44");
    }
}
