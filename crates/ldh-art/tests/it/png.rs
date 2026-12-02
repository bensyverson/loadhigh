//! The decoder: every color type the art may use, every filter, and what
//! it refuses by name.

use ldh_art::png::{PngError, decode};

use crate::support::{chunk, png, rgba_png};

fn rgba(png: &[u8]) -> Vec<[u8; 4]> {
    decode(png).unwrap().rgba
}

#[test]
fn eight_bit_gray_is_opaque_gray() {
    let p = png(2, 1, 8, 0, 0, &[0, 0, 255], &[]);
    assert_eq!(rgba(&p), [[0, 0, 0, 255], [255, 255, 255, 255]]);
}

#[test]
fn eight_bit_gray_alpha_keeps_its_alpha() {
    let p = png(2, 1, 8, 4, 0, &[0, 10, 0, 200, 128], &[]);
    assert_eq!(rgba(&p), [[10, 10, 10, 0], [200, 200, 200, 128]]);
}

#[test]
fn eight_bit_rgb_is_opaque() {
    let p = png(1, 1, 8, 2, 0, &[0, 1, 2, 3], &[]);
    assert_eq!(rgba(&p), [[1, 2, 3, 255]]);
}

#[test]
fn eight_bit_rgba_is_itself() {
    let p = rgba_png(2, 1, &[[1, 2, 3, 4], [5, 6, 7, 8]]);
    let r = decode(&p).unwrap();
    assert_eq!((r.width, r.height), (2, 1));
    assert_eq!(r.rgba, [[1, 2, 3, 4], [5, 6, 7, 8]]);
}

#[test]
fn low_depth_gray_scales_to_eight_bits() {
    // 2-bit samples 0, 1, 2, 3 in one byte: 0b00_01_10_11.
    let p = png(4, 1, 2, 0, 0, &[0, 0b0001_1011], &[]);
    let gray: Vec<u8> = rgba(&p).iter().map(|c| c[0]).collect();
    assert_eq!(gray, [0, 85, 170, 255]);
}

#[test]
fn indexed_color_reads_its_palette_and_transparency() {
    let plte: &[u8] = &[10, 20, 30, 40, 50, 60];
    let trns: &[u8] = &[0];
    // 2-bit indices 0, 1, 1, 0.
    let p = png(
        4,
        1,
        2,
        3,
        0,
        &[0, 0b0001_0100],
        &[(b"PLTE", plte), (b"tRNS", trns)],
    );
    assert_eq!(
        rgba(&p),
        [
            [10, 20, 30, 0],
            [40, 50, 60, 255],
            [40, 50, 60, 255],
            [10, 20, 30, 0]
        ]
    );
}

#[test]
fn an_index_past_the_palette_is_refused() {
    let p = png(1, 1, 8, 3, 0, &[0, 5], &[(b"PLTE", &[1, 2, 3])]);
    assert!(matches!(decode(&p), Err(PngError::Corrupt(_))));
}

#[test]
fn sixteen_bit_samples_scale_as_libpng_does() {
    // Gray 16: 0x0100 -> 1, 0x00FF -> 1, 0xFFFF -> 255.
    let p = png(
        3,
        1,
        16,
        0,
        0,
        &[0, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0xFF],
        &[],
    );
    let gray: Vec<u8> = rgba(&p).iter().map(|c| c[0]).collect();
    assert_eq!(gray, [1, 1, 255]);
}

#[test]
fn a_transparent_color_key_makes_that_color_clear() {
    // RGB 8 with tRNS naming (1, 2, 3): the first pixel is clear.
    let trns: &[u8] = &[0, 1, 0, 2, 0, 3];
    let p = png(2, 1, 8, 2, 0, &[0, 1, 2, 3, 4, 5, 6], &[(b"tRNS", trns)]);
    assert_eq!(rgba(&p), [[1, 2, 3, 0], [4, 5, 6, 255]]);
}

/// Each of the five filter types, one row each, over a 3x1-pixel-wide RGB
/// image of four rows; the filtered bytes are worked out here from the
/// pixels, per the spec's formulas.
#[test]
fn all_five_filters_unfilter() {
    let rows: [[u8; 9]; 4] = [
        [10, 20, 30, 40, 50, 60, 70, 80, 90],
        [11, 25, 33, 90, 52, 61, 200, 81, 99],
        [12, 22, 31, 45, 55, 65, 75, 85, 95],
        [9, 19, 29, 44, 49, 59, 73, 79, 91],
    ];
    let bpp = 3usize;
    let mut raw = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        let prior = if y == 0 { [0u8; 9] } else { rows[y - 1] };
        raw.push(y as u8);
        for i in 0..9 {
            let a = if i >= bpp { row[i - bpp] } else { 0 };
            let b = prior[i];
            let c = if i >= bpp { prior[i - bpp] } else { 0 };
            let predicted = match y {
                0 => 0,
                1 => a,
                2 => b,
                _ => ((u16::from(a) + u16::from(b)) / 2) as u8,
            };
            // Row 0 is raw; rows 1..=3 are Sub, Up, Average.
            raw.push(row[i].wrapping_sub(predicted));
            let _ = c;
        }
    }
    // A fifth row, Paeth.
    let last = [100u8, 90, 80, 70, 60, 50, 40, 30, 20];
    raw.push(4);
    let prior = rows[3];
    for i in 0..9 {
        let a = if i >= bpp { last[i - bpp] } else { 0 };
        let b = prior[i];
        let c = if i >= bpp { prior[i - bpp] } else { 0 };
        let p = i16::from(a) + i16::from(b) - i16::from(c);
        let (pa, pb, pc) = (
            (p - i16::from(a)).abs(),
            (p - i16::from(b)).abs(),
            (p - i16::from(c)).abs(),
        );
        let pred = if pa <= pb && pa <= pc {
            a
        } else if pb <= pc {
            b
        } else {
            c
        };
        raw.push(last[i].wrapping_sub(pred));
    }
    let p = png(3, 5, 8, 2, 0, &raw, &[]);
    let got = decode(&p).unwrap();
    let mut want = Vec::new();
    for row in rows.iter().chain(std::iter::once(&last)) {
        for px in row.chunks(3) {
            want.push([px[0], px[1], px[2], 255]);
        }
    }
    assert_eq!(got.rgba, want);
}

#[test]
fn the_example_art_decodes_with_its_checksums_passing() {
    // Deflate-compressed by a real encoder: the Adler-32 and each chunk's
    // CRC pass only when the inflate is right.
    let paddle = include_bytes!("../../../../examples/pong/assets/sprites/paddle.png");
    let r = decode(paddle).unwrap();
    assert_eq!((r.width, r.height), (8, 24));
    let land = include_bytes!("../../../../examples/rogue/assets/tiles/land.png");
    let r = decode(land).unwrap();
    assert_eq!((r.width, r.height), (336, 16));
    assert_eq!(r.rgba.len(), 336 * 16);
}

#[test]
fn an_interlaced_png_is_refused_by_name() {
    let p = png(1, 1, 8, 0, 1, &[0, 0], &[]);
    match decode(&p) {
        Err(PngError::Unsupported(f)) => assert!(f.contains("interlaced"), "{f}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_bad_crc_is_refused() {
    let mut p = png(1, 1, 8, 0, 0, &[0, 0], &[]);
    // The IHDR's CRC is bytes 29..33 (8 signature + 8 head + 13 data).
    p[29] ^= 0xFF;
    assert!(matches!(decode(&p), Err(PngError::Corrupt(m)) if m.contains("CRC")));
}

#[test]
fn bytes_that_are_no_png_are_refused() {
    assert!(matches!(
        decode(b"format gbcli-pixels 1"),
        Err(PngError::Corrupt(_))
    ));
    assert!(matches!(decode(&[]), Err(PngError::Corrupt(_))));
}

#[test]
fn a_png_with_no_data_chunk_is_refused() {
    let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(1u32.to_be_bytes());
    ihdr.extend(1u32.to_be_bytes());
    ihdr.extend([8, 0, 0, 0, 0]);
    chunk(&mut p, b"IHDR", &ihdr);
    chunk(&mut p, b"IEND", &[]);
    assert!(matches!(decode(&p), Err(PngError::Corrupt(_))));
}
