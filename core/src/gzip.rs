//! Unpacks a .gz file (RFC 1951/1952). Models are checked by SHA-256 before they get here.

struct Bits<'a> {
    s: &'a [u8],
    i: usize,
    buf: u64,
    n: u32,
}

const SHORT: &str = "gzip: the file is cut short";
const BAD: &str = "gzip: bad data";

impl Bits<'_> {
    fn fill(&mut self) {
        while self.n <= 56 && self.i < self.s.len() {
            self.buf |= (self.s[self.i] as u64) << self.n;
            self.i += 1;
            self.n += 8;
        }
    }

    fn take(&mut self, k: u32) -> Result<u32, &'static str> {
        if self.n < k {
            self.fill();
            if self.n < k {
                return Err(SHORT);
            }
        }
        let v = (self.buf & ((1u64 << k) - 1)) as u32;
        self.buf >>= k;
        self.n -= k;
        Ok(v)
    }
}

/// Looks a code up by its next 15 bits: (symbol << 4) | length; 0: no such code.
struct Huffman(Vec<u16>);

const WIDE: u32 = 15;

impl Huffman {
    fn new(lens: &[u8]) -> Result<Huffman, &'static str> {
        let mut count = [0u32; 16];
        for &l in lens {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut next = [0u32; 16];
        let mut code = 0;
        for l in 1..16 {
            code = (code + count[l - 1]) << 1;
            next[l] = code;
            if code + count[l] > 1 << l {
                return Err(BAD);
            }
        }
        let mut t = vec![0u16; 1 << WIDE];
        for (sym, &l) in lens.iter().enumerate().filter(|(_, l)| **l > 0) {
            let l = l as u32;
            let rev = next[l as usize].reverse_bits() >> (32 - l);
            next[l as usize] += 1;
            for k in (rev as usize..1 << WIDE).step_by(1 << l) {
                t[k] = ((sym as u16) << 4) | l as u16;
            }
        }
        Ok(Huffman(t))
    }

    fn read(&self, b: &mut Bits) -> Result<usize, &'static str> {
        if b.n < WIDE {
            b.fill();
        }
        let e = self.0[(b.buf & ((1 << WIDE) - 1)) as usize];
        let l = (e & 15) as u32;
        if l == 0 {
            return Err(BAD);
        }
        if l > b.n {
            return Err(SHORT);
        }
        b.buf >>= l;
        b.n -= l;
        Ok((e >> 4) as usize)
    }
}

const LEN: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4),
    (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0),
];
const DIST: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9),
    (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];

fn header(s: &[u8]) -> Result<usize, &'static str> {
    if s.len() < 18 || s[..3] != [0x1f, 0x8b, 8] {
        return Err("gzip: not a .gz file");
    }
    let flags = s[3];
    let mut i = 10;
    if flags & 4 != 0 {
        i += 2 + u16::from_le_bytes([s[10], s[11]]) as usize;
    }
    for f in [8, 16] {
        if flags & f != 0 {
            i += s.get(i..).and_then(|r| r.iter().position(|&c| c == 0)).ok_or(SHORT)? + 1;
        }
    }
    if flags & 2 != 0 {
        i += 2;
    }
    if i > s.len() { Err(SHORT) } else { Ok(i) }
}

/// `max`: refuses to unpack to more than this many bytes.
pub fn unpack(s: &[u8], max: usize) -> Result<Vec<u8>, &'static str> {
    let mut b = Bits { s, i: header(s)?, buf: 0, n: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(max);
    loop {
        let last = b.take(1)? == 1;
        let (lit, dist) = match b.take(2)? {
            0 => {
                b.take(b.n % 8)?;
                let n = b.take(16)?;
                if b.take(16)? != !n & 0xffff {
                    return Err(BAD);
                }
                for _ in 0..n {
                    out.push(b.take(8)? as u8);
                }
                if out.len() > max {
                    return Err(BAD);
                }
                if last {
                    break;
                }
                continue;
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (Huffman::new(&l)?, Huffman::new(&[5; 30])?)
            }
            2 => {
                let (nl, nd, nc) = (b.take(5)? as usize + 257, b.take(5)? as usize + 1, b.take(4)? as usize + 4);
                let mut cl = [0u8; 19];
                for &k in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..nc] {
                    cl[k] = b.take(3)? as u8;
                }
                let codes = Huffman::new(&cl)?;
                let mut lens: Vec<u8> = Vec::with_capacity(nl + nd);
                while lens.len() < nl + nd {
                    let (v, n) = match codes.read(&mut b)? {
                        16 => (*lens.last().ok_or(BAD)?, 3 + b.take(2)?),
                        17 => (0, 3 + b.take(3)?),
                        18 => (0, 11 + b.take(7)?),
                        l => (l as u8, 1),
                    };
                    lens.extend(std::iter::repeat_n(v, n as usize));
                }
                if lens.len() != nl + nd {
                    return Err(BAD);
                }
                (Huffman::new(&lens[..nl])?, Huffman::new(&lens[nl..])?)
            }
            _ => return Err(BAD),
        };
        loop {
            match lit.read(&mut b)? {
                c @ 0..256 => out.push(c as u8),
                256 => break,
                c => {
                    let (base, extra) = *LEN.get(c - 257).ok_or(BAD)?;
                    let n = base as usize + b.take(extra as u32)? as usize;
                    let (base, extra) = *DIST.get(dist.read(&mut b)?).ok_or(BAD)?;
                    let d = base as usize + b.take(extra as u32)? as usize;
                    let from = out.len().checked_sub(d).ok_or(BAD)?;
                    for k in from..from + n {
                        out.push(out[k]);
                    }
                }
            }
            if out.len() > max {
                return Err(BAD);
            }
        }
        if last {
            break;
        }
    }
    let size = &s[s.len() - 4..];
    if u32::from_le_bytes([size[0], size[1], size[2], size[3]]) != out.len() as u32 {
        return Err(BAD);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::unpack;

    // printf 'salom salom salom dunyo' | gzip -n
    const GZ: &[u8] = include_bytes!("../tests/salom.gz");

    #[test]
    fn unpacks() {
        assert_eq!(unpack(GZ, 100).unwrap(), b"salom salom salom dunyo");
        assert!(unpack(GZ, 10).is_err());
    }

    #[test]
    fn damaged_files_are_errors_not_panics() {
        for n in 0..GZ.len() {
            assert!(unpack(&GZ[..n], 100).is_err());
            for bit in 0..8 {
                let mut bad = GZ.to_vec();
                bad[n] ^= 1 << bit;
                let _ = unpack(&bad, 100);
            }
        }
    }
}
