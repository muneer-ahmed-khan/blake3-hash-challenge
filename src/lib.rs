//! Portable, scalar BLAKE3 with incremental input and output.
use std::io;
const IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
const PERM: [usize; 16] = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];
const START: u32 = 1;
const END: u32 = 2;
const PARENT: u32 = 4;
const ROOT: u32 = 8;
fn words<const N: usize>(bytes: &[u8]) -> [u32; N] {
    std::array::from_fn(|i| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap()))
}
fn g(s: &mut [u32; 16], [a, b, c, d]: [usize; 4], x: u32, y: u32) {
    s[a] = s[a].wrapping_add(s[b]).wrapping_add(x);
    s[d] = (s[d] ^ s[a]).rotate_right(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_right(12);
    s[a] = s[a].wrapping_add(s[b]).wrapping_add(y);
    s[d] = (s[d] ^ s[a]).rotate_right(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] = (s[b] ^ s[c]).rotate_right(7);
}
fn compress(cv: [u32; 8], mut m: [u32; 16], counter: u64, len: u32, flags: u32) -> [u32; 16] {
    let mut s = [0; 16];
    s[..8].copy_from_slice(&cv);
    s[8..12].copy_from_slice(&IV[..4]);
    s[12] = counter as u32;
    s[13] = (counter >> 32) as u32;
    s[14] = len;
    s[15] = flags;
    let lanes = [
        [0, 4, 8, 12],
        [1, 5, 9, 13],
        [2, 6, 10, 14],
        [3, 7, 11, 15],
        [0, 5, 10, 15],
        [1, 6, 11, 12],
        [2, 7, 8, 13],
        [3, 4, 9, 14],
    ];
    for _ in 0..7 {
        for (i, lane) in lanes.iter().enumerate() {
            g(&mut s, *lane, m[i * 2], m[i * 2 + 1]);
        }
        m = std::array::from_fn(|i| m[PERM[i]]);
    }
    for i in 0..8 {
        s[i] ^= s[i + 8];
        s[i + 8] ^= cv[i];
    }
    s
}
#[derive(Clone)]
struct Output {
    cv: [u32; 8],
    block: [u32; 16],
    counter: u64,
    len: u32,
    flags: u32,
}
impl Output {
    fn cv(&self) -> [u32; 8] {
        compress(self.cv, self.block, self.counter, self.len, self.flags)[..8]
            .try_into()
            .unwrap()
    }
}
fn parent(left: [u32; 8], right: [u32; 8], key: [u32; 8], flags: u32) -> Output {
    let mut block = [0; 16];
    block[..8].copy_from_slice(&left);
    block[8..].copy_from_slice(&right);
    Output {
        cv: key,
        block,
        counter: 0,
        len: 64,
        flags: flags | PARENT,
    }
}
/// A reusable streaming hash state. Input is limited to u64::MAX bytes.
#[derive(Clone)]
pub struct Hasher {
    key: [u32; 8],
    flags: u32,
    chunk: [u8; 1024],
    used: usize,
    chunks: u64,
    stack: Vec<[u32; 8]>,
    total: u64,
}
impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}
impl Hasher {
    fn mode(key: [u32; 8], flags: u32) -> Self {
        Self {
            key,
            flags,
            chunk: [0; 1024],
            used: 0,
            chunks: 0,
            stack: Vec::with_capacity(54),
            total: 0,
        }
    }
    pub fn new() -> Self {
        Self::mode(IV, 0)
    }
    pub fn new_keyed(key: &[u8; 32]) -> Self {
        Self::mode(words(key), 16)
    }
    pub fn new_derive_key(context: &str) -> Self {
        let mut h = Self::mode(IV, 32);
        h.update(context.as_bytes()).expect("context fits u64");
        Self::mode(words(&h.finalize()), 64)
    }
    fn chunk_output(&self) -> Output {
        let count = self.used.max(1).div_ceil(64);
        let mut cv = self.key;
        for index in 0..count {
            let start = index * 64;
            let len = (self.used - start).min(64);
            let mut block = [0; 64];
            block[..len].copy_from_slice(&self.chunk[start..start + len]);
            let flags = self.flags
                | if index == 0 { START } else { 0 }
                | if index + 1 == count { END } else { 0 };
            let out = Output {
                cv,
                block: words(&block),
                counter: self.chunks,
                len: len as u32,
                flags,
            };
            if index + 1 == count {
                return out;
            }
            cv = out.cv();
        }
        unreachable!()
    }
    /// Add bytes. Overflow is rejected before changing state.
    pub fn update(&mut self, mut input: &[u8]) -> io::Result<()> {
        let total = self.total.checked_add(input.len() as u64).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "input exceeds u64::MAX bytes")
        })?;
        while !input.is_empty() {
            if self.used == 1024 {
                let mut cv = self.chunk_output().cv();
                self.chunks += 1;
                let mut n = self.chunks;
                while n & 1 == 0 {
                    cv = parent(self.stack.pop().unwrap(), cv, self.key, self.flags).cv();
                    n >>= 1;
                }
                self.stack.push(cv);
                self.used = 0;
            }
            let n = input.len().min(1024 - self.used);
            self.chunk[self.used..self.used + n].copy_from_slice(&input[..n]);
            self.used += n;
            input = &input[n..];
        }
        self.total = total;
        Ok(())
    }
    pub fn finalize(&self) -> [u8; 32] {
        let mut bytes = [0; 32];
        self.finalize_xof().fill(&mut bytes).unwrap();
        bytes
    }
    pub fn finalize_xof(&self) -> OutputReader {
        let mut root = self.chunk_output();
        for cv in self.stack.iter().rev() {
            root = parent(*cv, root.cv(), self.key, self.flags);
        }
        OutputReader { root, position: 0 }
    }
    pub fn bytes_hashed(&self) -> u64 {
        self.total
    }
}
/// Incremental extended output, capped at u64::MAX bytes.
pub struct OutputReader {
    root: Output,
    position: u64,
}
impl OutputReader {
    pub fn fill(&mut self, mut out: &mut [u8]) -> io::Result<()> {
        let end = self.position.checked_add(out.len() as u64).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "output exceeds u64::MAX bytes")
        })?;
        while !out.is_empty() {
            let offset = (self.position % 64) as usize;
            let w = compress(
                self.root.cv,
                self.root.block,
                self.position / 64,
                self.root.len,
                self.root.flags | ROOT,
            );
            let mut block = [0; 64];
            for (i, v) in w.iter().enumerate() {
                block[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            let n = out.len().min(64 - offset);
            out[..n].copy_from_slice(&block[offset..offset + n]);
            self.position += n as u64;
            out = &mut out[n..];
        }
        self.position = end;
        Ok(())
    }
}
impl io::Read for OutputReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.fill(buf)?;
        Ok(buf.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_are_atomic() {
        let mut h = Hasher::new();
        h.total = u64::MAX;
        let before = h.finalize();
        assert!(h.update(b"x").is_err());
        assert_eq!(before, h.finalize());
        let mut r = Hasher::new().finalize_xof();
        r.position = u64::MAX;
        assert!(r.fill(&mut [0]).is_err());
        assert_eq!(r.position, u64::MAX);
    }
    #[test]
    fn high_output_counter_matches_reference() {
        let h = Hasher::new();
        let mut r = h.finalize_xof();
        r.position = (1u64 << 32) * 64 + 13;
        let mut a = [0; 131];
        r.fill(&mut a).unwrap();
        let mut reference = blake3::Hasher::new().finalize_xof();
        reference.set_position((1u64 << 32) * 64 + 13);
        let mut b = [0; 131];
        reference.fill(&mut b);
        assert_eq!(a, b);
    }
}
