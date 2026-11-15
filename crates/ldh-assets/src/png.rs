//! A PNG of four shades, as `ldh run --shot` writes the interpreter's
//! framebuffer (07 ▸ Portability: rendering is the host's). Grayscale at 2
//! bits a pixel, white for shade 0 to black for shade 3, its data in
//! stored (uncompressed) deflate blocks: no compressor, so no dependency,
//! at the cost of size (a 160 × 144 frame is about 6 KB).

/// The PNG of a `width` × `height` image of `shades`, row-major, each 0
/// (white) to 3 (black); a shade past 3 draws as 3.
///
/// # Panics
///
/// When `shades` does not hold `width` × `height` pixels.
pub fn encode(width: u16, height: u16, shades: &[u8]) -> Vec<u8> {
    let (w, h) = (usize::from(width), usize::from(height));
    assert_eq!(shades.len(), w * h, "a shade a pixel");
    let stride = w.div_ceil(4);
    let mut raw = Vec::with_capacity(h * (stride + 1));
    for row in shades.chunks(w.max(1)).take(h) {
        // Filter type 0, none.
        raw.push(0);
        let mut packed = vec![0u8; stride];
        for (x, &s) in row.iter().enumerate() {
            let gray = 3 - s.min(3);
            packed[x / 4] |= gray << (6 - 2 * (x % 4));
        }
        raw.extend(packed);
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(u32::from(width).to_be_bytes());
    ihdr.extend(u32::from(height).to_be_bytes());
    // Bit depth 2, color type 0 (gray), deflate, filter 0, no interlace.
    ihdr.extend([2, 0, 0, 0, 0]);
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib_stored(&raw));
    chunk(&mut png, b"IEND", &[]);
    png
}

/// One chunk: its length, type, data and the CRC of type and data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    let crc = crc32(kind.iter().chain(data).copied());
    out.extend(crc.to_be_bytes());
}

/// `data` as a zlib stream of stored deflate blocks (RFC 1950, 1951 ▸
/// 3.2.4).
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    // CMF 0x78 (deflate, 32 KiB window), FLG 0x01 (no dictionary, check
    // bits making 0x7801 a multiple of 31).
    let mut out = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = if data.is_empty() {
        vec![&[]]
    } else {
        data.chunks(0xFFFF).collect()
    };
    let last = blocks.len() - 1;
    for (i, block) in blocks.into_iter().enumerate() {
        out.push(u8::from(i == last));
        let len = block.len() as u16;
        out.extend(len.to_le_bytes());
        out.extend((!len).to_le_bytes());
        out.extend(block);
    }
    out.extend(adler32(data).to_be_bytes());
    out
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

/// The CRC-32 PNG chunks carry (ISO 3309, reflected polynomial 0xEDB88320).
fn crc32(bytes: impl Iterator<Item = u8>) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
