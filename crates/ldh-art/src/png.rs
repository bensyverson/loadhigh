//! A PNG decoder to 8-bit RGBA, as gbcli reads one (its `png` crate with
//! `EXPAND`, 16-bit samples scaled as libpng's `png_set_scale_16` does, so
//! the converter sees the colors rgbgfx and gbcli see): gray, gray with
//! alpha, RGB, RGBA and indexed color, at any depth the format allows,
//! with a palette's or a color key's transparency. Interlaced images are
//! refused by name; nothing falls back.

use crate::inflate;
use crate::raster::{Raster, Rgba};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Why a PNG was not decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PngError {
    /// A PNG feature the decoder does not handle.
    Unsupported(String),
    /// Bytes that are not a whole, valid PNG.
    Corrupt(String),
}

fn corrupt<T>(why: impl Into<String>) -> Result<T, PngError> {
    Err(PngError::Corrupt(why.into()))
}

/// The pixels of the PNG `bytes`, as 8-bit RGBA.
pub fn decode(bytes: &[u8]) -> Result<Raster, PngError> {
    if bytes.get(..8) != Some(&SIGNATURE[..]) {
        return corrupt("it does not start with the PNG signature");
    }
    let mut header: Option<Header> = None;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut ended = false;
    let mut at = 8;
    while at < bytes.len() {
        let Some(head) = bytes.get(at..at + 8) else {
            return corrupt("a chunk's header is cut short");
        };
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = [head[4], head[5], head[6], head[7]];
        let Some(body) = bytes.get(at + 8..at + 8 + len) else {
            return corrupt(format!("the {} chunk is cut short", name(&kind)));
        };
        let Some(sum) = bytes.get(at + 8 + len..at + 12 + len) else {
            return corrupt(format!("the {} chunk has no CRC", name(&kind)));
        };
        let want = u32::from_be_bytes([sum[0], sum[1], sum[2], sum[3]]);
        if crc32(&bytes[at + 4..at + 8 + len]) != want {
            return corrupt(format!("the {} chunk's CRC does not match", name(&kind)));
        }
        at += 12 + len;
        match &kind {
            b"IHDR" => header = Some(Header::read(body)?),
            b"PLTE" => {
                if body.len() % 3 != 0 || body.len() > 3 * 256 {
                    return corrupt("the palette is not whole colors");
                }
                palette = body.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
            }
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => {
                ended = true;
                break;
            }
            _ => {
                // An unknown critical chunk (an uppercase first letter)
                // changes what the pixels mean.
                if kind[0] & 0x20 == 0 {
                    return Err(PngError::Unsupported(format!(
                        "the critical {} chunk",
                        name(&kind)
                    )));
                }
            }
        }
    }
    let Some(header) = header else {
        return corrupt("it has no IHDR chunk");
    };
    if !ended {
        return corrupt("it has no IEND chunk");
    }
    if idat.is_empty() {
        return corrupt("it has no image data");
    }
    if header.interlace {
        return Err(PngError::Unsupported("an interlaced (Adam7) PNG".into()));
    }
    if header.color == Color::Indexed && palette.is_empty() {
        return corrupt("an indexed PNG has no palette");
    }
    let raw = inflate::zlib(&idat).map_err(PngError::Corrupt)?;
    let rows = unfilter(&header, &raw)?;
    header.pixels(&rows, &palette, &trns)
}

fn name(kind: &[u8; 4]) -> String {
    String::from_utf8_lossy(kind).into_owned()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Color {
    Gray,
    Rgb,
    Indexed,
    GrayAlpha,
    Rgba,
}

impl Color {
    fn channels(self) -> usize {
        match self {
            Color::Gray | Color::Indexed => 1,
            Color::GrayAlpha => 2,
            Color::Rgb => 3,
            Color::Rgba => 4,
        }
    }
}

struct Header {
    width: u32,
    height: u32,
    depth: u8,
    color: Color,
    interlace: bool,
}

impl Header {
    fn read(body: &[u8]) -> Result<Header, PngError> {
        let [
            w0,
            w1,
            w2,
            w3,
            h0,
            h1,
            h2,
            h3,
            depth,
            color,
            compression,
            filter,
            interlace,
        ] = *body
        else {
            return corrupt("the IHDR chunk is not 13 bytes");
        };
        let color = match color {
            0 => Color::Gray,
            2 => Color::Rgb,
            3 => Color::Indexed,
            4 => Color::GrayAlpha,
            6 => Color::Rgba,
            other => return corrupt(format!("color type {other} is not one PNG has")),
        };
        let allowed: &[u8] = match color {
            Color::Gray => &[1, 2, 4, 8, 16],
            Color::Indexed => &[1, 2, 4, 8],
            _ => &[8, 16],
        };
        if !allowed.contains(&depth) {
            return corrupt(format!("bit depth {depth} is not one this color type has"));
        }
        if compression != 0 || filter != 0 {
            return corrupt("its compression or filter method is not 0");
        }
        let (width, height) = (
            u32::from_be_bytes([w0, w1, w2, w3]),
            u32::from_be_bytes([h0, h1, h2, h3]),
        );
        if width == 0 || height == 0 {
            return corrupt("it has no pixels");
        }
        Ok(Header {
            width,
            height,
            depth,
            color,
            interlace: match interlace {
                0 => false,
                1 => true,
                other => return corrupt(format!("interlace method {other} is not one PNG has")),
            },
        })
    }

    fn bits_per_pixel(&self) -> usize {
        self.color.channels() * usize::from(self.depth)
    }

    fn row_bytes(&self) -> usize {
        (self.width as usize * self.bits_per_pixel()).div_ceil(8)
    }

    /// Each row's sample `i` (of `width * channels`) as the PNG holds it.
    fn sample(&self, row: &[u8], i: usize) -> u16 {
        match self.depth {
            16 => u16::from_be_bytes([row[2 * i], row[2 * i + 1]]),
            8 => u16::from(row[i]),
            d => {
                let per = 8 / usize::from(d);
                let shift = 8 - usize::from(d) * (i % per + 1);
                u16::from((row[i / per] >> shift) & ((1 << d) - 1))
            }
        }
    }

    /// A sample as 8 bits: a low depth's scaled to the full range, a
    /// 16-bit one as libpng scales it.
    fn expand(&self, v: u16) -> u8 {
        match self.depth {
            16 => scale_16(v),
            8 => v as u8,
            d => (u32::from(v) * 255 / ((1 << d) - 1)) as u8,
        }
    }

    fn pixels(
        &self,
        rows: &[Vec<u8>],
        palette: &[[u8; 3]],
        trns: &[u8],
    ) -> Result<Raster, PngError> {
        let mut rgba: Vec<Rgba> = Vec::with_capacity((self.width * self.height) as usize);
        let channels = self.color.channels();
        // A color key (tRNS on gray or RGB): the raw samples that are clear.
        let key: Option<Vec<u16>> = match self.color {
            Color::Gray if trns.len() >= 2 => Some(vec![u16::from_be_bytes([trns[0], trns[1]])]),
            Color::Rgb if trns.len() >= 6 => Some(
                (0..3)
                    .map(|i| u16::from_be_bytes([trns[2 * i], trns[2 * i + 1]]))
                    .collect(),
            ),
            _ => None,
        };
        for row in rows {
            for x in 0..self.width as usize {
                let s = |c: usize| self.sample(row, x * channels + c);
                let px = match self.color {
                    Color::Gray => {
                        let g = self.expand(s(0));
                        let clear = key.as_ref().is_some_and(|k| k[0] == s(0));
                        [g, g, g, if clear { 0 } else { 255 }]
                    }
                    Color::GrayAlpha => {
                        let g = self.expand(s(0));
                        [g, g, g, self.expand(s(1))]
                    }
                    Color::Rgb => {
                        let clear = key.as_ref().is_some_and(|k| (0..3).all(|c| k[c] == s(c)));
                        [
                            self.expand(s(0)),
                            self.expand(s(1)),
                            self.expand(s(2)),
                            if clear { 0 } else { 255 },
                        ]
                    }
                    Color::Rgba => [
                        self.expand(s(0)),
                        self.expand(s(1)),
                        self.expand(s(2)),
                        self.expand(s(3)),
                    ],
                    Color::Indexed => {
                        let i = usize::from(s(0));
                        let Some(c) = palette.get(i) else {
                            return corrupt(format!("palette index {i} is past the palette"));
                        };
                        [c[0], c[1], c[2], trns.get(i).copied().unwrap_or(255)]
                    }
                };
                rgba.push(px);
            }
        }
        Ok(Raster {
            width: self.width,
            height: self.height,
            rgba,
        })
    }
}

/// A 16-bit sample as 8 bits, as libpng's `png_set_scale_16` (pngrtran.c,
/// `png_do_scale_16_to_8`: a fast (v * 255 + 32767) / 65535).
fn scale_16(v: u16) -> u8 {
    let [high, low] = v.to_be_bytes();
    let high = i32::from(high);
    (high + (((i32::from(low) - high + 128) * 65535) >> 24)) as u8
}

/// The scanlines of `raw`, each filter undone.
fn unfilter(header: &Header, raw: &[u8]) -> Result<Vec<Vec<u8>>, PngError> {
    let stride = header.row_bytes();
    let bpp = header.bits_per_pixel().div_ceil(8).max(1);
    let height = header.height as usize;
    if raw.len() < height * (stride + 1) {
        return corrupt("the image data is shorter than its size says");
    }
    let mut rows: Vec<Vec<u8>> = Vec::with_capacity(height);
    for y in 0..height {
        let line = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
        let mut row = line[1..].to_vec();
        let zero = vec![0u8; stride];
        let prior = if y == 0 { &zero } else { &rows[y - 1] };
        match line[0] {
            0 => {}
            1 => {
                for i in bpp..stride {
                    row[i] = row[i].wrapping_add(row[i - bpp]);
                }
            }
            2 => {
                for i in 0..stride {
                    row[i] = row[i].wrapping_add(prior[i]);
                }
            }
            3 => {
                for i in 0..stride {
                    let a = if i >= bpp { u16::from(row[i - bpp]) } else { 0 };
                    row[i] = row[i].wrapping_add(((a + u16::from(prior[i])) / 2) as u8);
                }
            }
            4 => {
                for i in 0..stride {
                    let a = if i >= bpp { row[i - bpp] } else { 0 };
                    let c = if i >= bpp { prior[i - bpp] } else { 0 };
                    row[i] = row[i].wrapping_add(paeth(a, prior[i], c));
                }
            }
            other => return corrupt(format!("filter type {other} is not one PNG has")),
        }
        rows.push(row);
    }
    Ok(rows)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = (
        (p - i16::from(a)).abs(),
        (p - i16::from(b)).abs(),
        (p - i16::from(c)).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// The CRC-32 PNG chunks carry (ISO 3309, reflected polynomial 0xEDB88320).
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
