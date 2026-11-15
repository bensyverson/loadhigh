//! ldh-assets' PNG writer (`ldh run --shot`): four shades as 2-bit gray,
//! white for shade 0, in stored deflate blocks. [`decode`] reads exactly
//! that form back, checking every CRC and the Adler-32, so a test can
//! assert a shot's pixels.

use ldh_assets::png::encode;

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The width, height and shades of a PNG [`encode`] wrote.
pub fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "the signature");
    let mut at = 8;
    let (mut w, mut h, mut idat) = (0, 0, Vec::new());
    loop {
        let len = be32(&png[at..]) as usize;
        let kind = &png[at + 4..at + 8];
        let data = &png[at + 8..at + 8 + len];
        let crc = be32(&png[at + 8 + len..]);
        assert_eq!(crc, crc32(&png[at + 4..at + 8 + len]), "{kind:?}'s CRC");
        match kind {
            b"IHDR" => {
                (w, h) = (be32(data), be32(&data[4..]));
                assert_eq!(&data[8..], [2, 0, 0, 0, 0], "2-bit gray");
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            other => panic!("an unexpected chunk {other:?}"),
        }
        at += 12 + len;
    }
    assert_eq!(&idat[..2], [0x78, 0x01], "the zlib header");
    let (mut raw, mut i) = (Vec::new(), 2);
    loop {
        let last = idat[i] & 1;
        assert_eq!(idat[i] & 6, 0, "a stored block");
        let len = usize::from(u16::from_le_bytes([idat[i + 1], idat[i + 2]]));
        let nlen = u16::from_le_bytes([idat[i + 3], idat[i + 4]]);
        assert_eq!(!nlen as usize, len, "LEN and NLEN");
        raw.extend_from_slice(&idat[i + 5..i + 5 + len]);
        i += 5 + len;
        if last == 1 {
            break;
        }
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    assert_eq!(be32(&idat[i..]), (b << 16) | a, "the Adler-32");
    let stride = (w as usize).div_ceil(4) + 1;
    let mut shades = Vec::new();
    for row in raw.chunks(stride) {
        assert_eq!(row[0], 0, "filter none");
        for x in 0..w as usize {
            let gray = (row[1 + x / 4] >> (6 - 2 * (x % 4))) & 3;
            shades.push(3 - gray);
        }
    }
    assert_eq!(shades.len(), (w * h) as usize);
    (w, h, shades)
}

#[test]
fn a_png_round_trips_its_shades() {
    let shades: Vec<u8> = (0..5 * 3).map(|i| (i % 4) as u8).collect();
    let png = encode(5, 3, &shades);
    assert_eq!(decode(&png), (5, 3, shades));
}

#[test]
fn the_iend_chunk_carries_pngs_fixed_crc() {
    let png = encode(1, 1, &[0]);
    assert_eq!(&png[png.len() - 12..], b"\0\0\0\0IEND\xae\x42\x60\x82");
}

#[test]
fn shade_0_is_white_and_shade_3_black() {
    let png = encode(4, 1, &[0, 1, 2, 3]);
    // The one row: filter 0, then the four pixels' grays 3, 2, 1, 0.
    let idat = png
        .windows(4)
        .position(|w| w == b"IDAT")
        .expect("an IDAT chunk");
    // zlib header (2) and the stored block's header (5).
    assert_eq!(&png[idat + 4 + 7..idat + 4 + 9], [0, 0b11_10_01_00]);
}

#[test]
fn a_frame_larger_than_one_stored_block_round_trips() {
    // 160 × 144 at 4 pixels a byte is 5,904 bytes; 640 × 480 passes the
    // 65,535 a stored block holds.
    let shades: Vec<u8> = (0..640 * 480).map(|i| ((i / 7) % 4) as u8).collect();
    let png = encode(640, 480, &shades);
    assert_eq!(decode(&png).2, shades);
}
