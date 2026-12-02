//! zlib and deflate (RFC 1950, 1951), enough for a PNG's data: the three
//! block kinds, decoded as zlib's `puff.c` does, with a canonical-code
//! table of counts and symbols.

/// The bytes a zlib stream holds, its Adler-32 checked.
pub fn zlib(data: &[u8]) -> Result<Vec<u8>, String> {
    let [cmf, flg, rest @ ..] = data else {
        return Err("the zlib stream is shorter than its header".into());
    };
    if cmf & 0x0F != 8 {
        return Err(format!(
            "the zlib stream's method is {}, not deflate",
            cmf & 0x0F
        ));
    }
    if (u32::from(*cmf) * 256 + u32::from(*flg)) % 31 != 0 {
        return Err("the zlib header's check bits are wrong".into());
    }
    if flg & 0x20 != 0 {
        return Err("the zlib stream asks for a preset dictionary".into());
    }
    let mut reader = Bits {
        data: rest,
        at: 0,
        bit: 0,
    };
    let mut out = Vec::new();
    inflate(&mut reader, &mut out)?;
    let tail = rest
        .get(reader.at + usize::from(reader.bit > 0)..)
        .ok_or("the zlib stream ends before its checksum")?;
    let Some(sum) = tail.get(..4) else {
        return Err("the zlib stream ends before its checksum".into());
    };
    let want = u32::from_be_bytes([sum[0], sum[1], sum[2], sum[3]]);
    if adler32(&out) != want {
        return Err("the zlib stream's checksum does not match its data".into());
    }
    Ok(out)
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

/// A little-endian bit reader.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    bit: u8,
}

impl Bits<'_> {
    fn one(&mut self) -> Result<u32, String> {
        let byte = *self
            .data
            .get(self.at)
            .ok_or("the deflate data ends early")?;
        let v = (byte >> self.bit) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.at += 1;
        }
        Ok(u32::from(v))
    }

    /// `n` bits, the first read the lowest.
    fn bits(&mut self, n: u8) -> Result<u32, String> {
        let mut v = 0;
        for i in 0..n {
            v |= self.one()? << i;
        }
        Ok(v)
    }

    /// Drops the rest of the current byte.
    fn align(&mut self) {
        if self.bit > 0 {
            self.bit = 0;
            self.at += 1;
        }
    }
}

const MAX_BITS: usize = 15;

/// A canonical Huffman code: how many codes of each length, and the
/// symbols by code order.
struct Huffman {
    count: [u16; MAX_BITS + 1],
    symbol: Vec<u16>,
}

impl Huffman {
    /// The code whose symbol `i` has length `lengths[i]` (0: unused). An
    /// over-subscribed code is refused; an incomplete one is allowed (a
    /// block with one distance code is).
    fn new(lengths: &[u8]) -> Result<Huffman, String> {
        let mut count = [0u16; MAX_BITS + 1];
        for &l in lengths {
            count[usize::from(l)] += 1;
        }
        let mut left = 1i32;
        for &n in &count[1..] {
            left <<= 1;
            left -= i32::from(n);
            if left < 0 {
                return Err("a Huffman code in the deflate data is over-subscribed".into());
            }
        }
        let mut offsets = [0u16; MAX_BITS + 2];
        for len in 1..=MAX_BITS {
            offsets[len + 1] = offsets[len] + count[len];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[usize::from(offsets[usize::from(l)])] = s as u16;
                offsets[usize::from(l)] += 1;
            }
        }
        Ok(Huffman { count, symbol })
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..=MAX_BITS {
            code |= bits.one()? as i32;
            let count = i32::from(self.count[len]);
            if code - count < first {
                return Ok(self.symbol[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("a Huffman code in the deflate data matches no symbol".into())
    }
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// The order the code-length code's lengths come in.
const CLEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

fn inflate(bits: &mut Bits, out: &mut Vec<u8>) -> Result<(), String> {
    loop {
        let last = bits.one()? == 1;
        match bits.bits(2)? {
            0 => stored(bits, out)?,
            1 => {
                let mut lengths = [0u8; 288];
                lengths[..144].fill(8);
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                lengths[280..].fill(8);
                let lit = Huffman::new(&lengths)?;
                let dist = Huffman::new(&[5u8; 30])?;
                codes(bits, out, &lit, &dist)?;
            }
            2 => {
                let (lit, dist) = dynamic(bits)?;
                codes(bits, out, &lit, &dist)?;
            }
            _ => return Err("the deflate data has a block of the reserved type".into()),
        }
        if last {
            bits.align();
            return Ok(());
        }
    }
}

fn stored(bits: &mut Bits, out: &mut Vec<u8>) -> Result<(), String> {
    bits.align();
    let head = bits
        .data
        .get(bits.at..bits.at + 4)
        .ok_or("the deflate data ends early")?;
    let len = usize::from(u16::from_le_bytes([head[0], head[1]]));
    let inv = u16::from_le_bytes([head[2], head[3]]);
    if inv != !(len as u16) {
        return Err("a stored deflate block's length does not match its complement".into());
    }
    let body = bits
        .data
        .get(bits.at + 4..bits.at + 4 + len)
        .ok_or("the deflate data ends early")?;
    out.extend_from_slice(body);
    bits.at += 4 + len;
    Ok(())
}

fn dynamic(bits: &mut Bits) -> Result<(Huffman, Huffman), String> {
    let nlen = bits.bits(5)? as usize + 257;
    let ndist = bits.bits(5)? as usize + 1;
    let ncode = bits.bits(4)? as usize + 4;
    if nlen > 286 || ndist > 30 {
        return Err("a dynamic deflate block counts too many codes".into());
    }
    let mut clen = [0u8; 19];
    for &slot in &CLEN_ORDER[..ncode] {
        clen[slot] = bits.bits(3)? as u8;
    }
    let code = Huffman::new(&clen)?;
    let mut lengths = vec![0u8; nlen + ndist];
    let mut i = 0;
    while i < nlen + ndist {
        let sym = code.decode(bits)?;
        if sym < 16 {
            lengths[i] = sym as u8;
            i += 1;
            continue;
        }
        let (value, repeat) = match sym {
            16 => {
                let prev = *lengths
                    .get(i.wrapping_sub(1))
                    .ok_or("a deflate length repeat has nothing to repeat")?;
                (prev, 3 + bits.bits(2)? as usize)
            }
            17 => (0, 3 + bits.bits(3)? as usize),
            _ => (0, 11 + bits.bits(7)? as usize),
        };
        if i + repeat > nlen + ndist {
            return Err("a deflate length repeat runs past the code lengths".into());
        }
        lengths[i..i + repeat].fill(value);
        i += repeat;
    }
    if lengths[256] == 0 {
        return Err("a dynamic deflate block has no end-of-block code".into());
    }
    Ok((
        Huffman::new(&lengths[..nlen])?,
        Huffman::new(&lengths[nlen..])?,
    ))
}

fn codes(bits: &mut Bits, out: &mut Vec<u8>, lit: &Huffman, dist: &Huffman) -> Result<(), String> {
    loop {
        let sym = usize::from(lit.decode(bits)?);
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Ok(()),
            _ => {
                let s = sym - 257;
                if s >= 29 {
                    return Err("a deflate length code is out of range".into());
                }
                let len = usize::from(LENGTH_BASE[s]) + bits.bits(LENGTH_EXTRA[s])? as usize;
                let d = usize::from(dist.decode(bits)?);
                if d >= 30 {
                    return Err("a deflate distance code is out of range".into());
                }
                let back = usize::from(DIST_BASE[d]) + bits.bits(DIST_EXTRA[d])? as usize;
                if back > out.len() {
                    return Err("a deflate match reaches before the start of the data".into());
                }
                for _ in 0..len {
                    out.push(out[out.len() - back]);
                }
            }
        }
    }
}
