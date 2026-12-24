//! SHA-1 as base64: what the record of a link holds for each file. It only tells whether a file was changed, and guards nothing.
use std::io::{self, Read};

pub fn sum(mut data: &[u8]) -> String { sum_of(&mut data).unwrap_or_default() } // Text in memory always reads.

/// Read a little at a time, so a huge file does not fill the memory.
pub fn sum_of(from: &mut dyn Read) -> io::Result<String> {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let (mut part, mut size) = (Vec::with_capacity(65536), 0u64);
    loop {
        part.clear();
        size += (&mut *from).take(65536).read_to_end(&mut part)? as u64;
        let (blocks, rest) = part.as_chunks::<64>();
        for b in blocks { mix(&mut h, b); }
        if part.len() == 65536 { continue; }
        let mut end = rest.to_vec();
        end.push(0x80);
        while end.len() % 64 != 56 { end.push(0); }
        end.extend((size * 8).to_be_bytes());
        for b in end.as_chunks::<64>().0 { mix(&mut h, b); }
        return Ok(base64(&h.map(u32::to_be_bytes).concat()));
    }
}

fn mix(h: &mut [u32; 5], block: &[u8; 64]) {
    let mut w = [0u32; 80];
    for (to, b) in w.iter_mut().zip(block.as_chunks::<4>().0) { *to = u32::from_be_bytes(*b); }
    for i in 16..80 { w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1); }
    let [mut a, mut b, mut c, mut d, mut e] = *h;
    for (i, n) in w.into_iter().enumerate() {
        let (f, k) = match i / 20 { 0 => (b & c | !b & d, 0x5A827999), 1 => (b ^ c ^ d, 0x6ED9EBA1), 2 => (b & c | b & d | c & d, 0x8F1BBCDC), _ => (b ^ c ^ d, 0xCA62C1D6u32) };
        let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(n);
        (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
    }
    for (to, n) in h.iter_mut().zip([a, b, c, d, e]) { *to = to.wrapping_add(n); }
}

fn base64(data: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in data.chunks(3) {
        let n = part.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - part.len()));
        for i in 0..4 { out.push(if i <= part.len() { SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::sum;
    #[test]
    fn sums() {
        assert_eq!(sum(b""), "2jmj7l5rSw0yVb/vlWAYkK/YBwk=");
        assert_eq!(sum(b"abc"), "qZk+NkcGgWq6PiVxeFDCbJzQ2J0=");
        assert_eq!(sum(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "hJg+RBw70m66rkqh+VEp5eVGcPE=");
        assert_eq!(sum(&vec![b'a'; 1_000_000]), "NKqXPNTE2qT2Husr260nMWU0AW8=");
        // Ends around the size of a block, and of what is read at once: these are sums by another program.
        for (n, want) in [(55, "zvc0uoGgJEeeCetadbbdrmLmq/E="), (56, "kBMFNnwlmVL056+DI/SA1Z+BM1s="), (63, "DdxODMzZoShQ3rWrsIU6RCVVn+w="), (64, "uy+j7nr7n1TG37XQIfFLH/5AwWM="), (65535, "Yf2fXOcgBn1oAbuXBJ2p/bSDdTE="), (65536, "+63/cCl69jzd74RukAbHdNqLf7A="), (65537, "c+a1NKr8DfCr+L7UYtOHz1A813Y=")] { assert_eq!(sum(&vec![b'x'; n]), want, "{n}"); }
    }
}
