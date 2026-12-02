//! Test helpers: PNGs built byte by byte (stored deflate), so the decoder
//! is held to the format and not to an encoder it shares code with.

use gbcli_protocol::ObjectSize;
use ldh_art::{ImageIn, Request};

pub fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// `data` as a zlib stream of stored blocks.
pub fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = if data.is_empty() {
        vec![&[]]
    } else {
        data.chunks(0xFFFF).collect()
    };
    let last = blocks.len() - 1;
    for (i, block) in blocks.into_iter().enumerate() {
        out.push(u8::from(i == last));
        out.extend((block.len() as u16).to_le_bytes());
        out.extend((!(block.len() as u16)).to_le_bytes());
        out.extend(block);
    }
    out.extend(adler32(data).to_be_bytes());
    out
}

pub fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(crc32(&body).to_be_bytes());
}

/// A PNG of the unfiltered-or-filtered scanlines `raw` (each row led by its
/// filter byte), with `extra` chunks (type, data) before the IDAT.
pub fn png(
    width: u32,
    height: u32,
    depth: u8,
    color: u8,
    interlace: u8,
    raw: &[u8],
    extra: &[(&[u8; 4], &[u8])],
) -> Vec<u8> {
    let mut ihdr = Vec::new();
    ihdr.extend(width.to_be_bytes());
    ihdr.extend(height.to_be_bytes());
    ihdr.extend([depth, color, 0, 0, interlace]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    for (kind, data) in extra {
        chunk(&mut out, kind, data);
    }
    chunk(&mut out, b"IDAT", &zlib_stored(raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

/// An 8-bit RGBA PNG of `pixels`, row-major, every row unfiltered.
pub fn rgba_png(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut raw = Vec::new();
    for row in pixels.chunks(width as usize) {
        raw.push(0);
        raw.extend(row.iter().flatten());
    }
    png(width, height, 8, 6, 0, &raw, &[])
}

/// A request for one image, `image` its manifest name.
pub fn one(image: &str, png: Vec<u8>) -> Request {
    let stem = image
        .rsplit('/')
        .next()
        .unwrap()
        .split('.')
        .next()
        .unwrap()
        .to_owned();
    Request {
        images: vec![ImageIn {
            name: stem.clone(),
            stem,
            image: image.to_owned(),
            file: format!("assets/{image}"),
            bytes: png,
            pad: None,
            resident: true,
            dmg: None,
        }],
        fonts: Vec::new(),
        palettes: Vec::new(),
        songs: Vec::new(),
        pins: Vec::new(),
        objects: ObjectSize::Tall,
    }
}

/// `request` with its only image read from `file`, whose content is
/// `bytes` (pixel text or a PNG), the manifest name unchanged.
pub fn from_file(mut request: Request, file: &str, bytes: &[u8]) -> Request {
    request.images[0].file = file.to_owned();
    request.images[0].bytes = bytes.to_vec();
    request
}

pub const WHITE: [u8; 4] = [255, 255, 255, 255];
pub const BLACK: [u8; 4] = [0, 0, 0, 255];
pub const CLEAR: [u8; 4] = [0, 0, 0, 0];
