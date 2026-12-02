//! A framebuffer as pixels a host can draw.

use ldh_interp::Framebuffer;

pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;

/// The gray level of a shade, 0 (white) to 3 (black), as `ldh run --shot`
/// writes it (ldh-assets png.rs); a shade past 3 draws as 3.
pub const fn shade_gray(shade: u8) -> u8 {
    match shade {
        0 => 0xFF,
        1 => 0xAA,
        2 => 0x55,
        _ => 0x00,
    }
}

/// `fb` as RGBA bytes, row-major and opaque.
pub fn rgba(fb: &Framebuffer) -> Vec<u8> {
    fb.shades
        .iter()
        .flat_map(|s| {
            let g = shade_gray(*s);
            [g, g, g, 0xFF]
        })
        .collect()
}

/// `fb` as 0x00RRGGBB words, each pixel `scale` times wide and tall,
/// nearest neighbor; a `scale` of 0 is 1.
pub fn argb(fb: &Framebuffer, scale: usize) -> Vec<u32> {
    let scale = scale.max(1);
    let (w, h) = (usize::from(fb.width), usize::from(fb.height));
    let mut out = Vec::with_capacity(w * h * scale * scale);
    for row in fb.shades.chunks(w.max(1)).take(h) {
        let line: Vec<u32> = row
            .iter()
            .flat_map(|s| {
                let g = u32::from(shade_gray(*s));
                std::iter::repeat_n(g << 16 | g << 8 | g, scale)
            })
            .collect();
        for _ in 0..scale {
            out.extend_from_slice(&line);
        }
    }
    out
}
