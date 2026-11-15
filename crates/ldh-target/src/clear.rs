//! `clear(fixed)` and `clear(bg)` as background writes (05 ▸ Text and font;
//! rulings ▸ Eighty-eighth round 7 (c), question 520 (c)): the fixed layer's
//! declared rows, each the screen's width from column 0, and the
//! background's whole hardware map, a row a write. The checker sizes them
//! for D-WRITES-EXCEED-BUDGET and the interpreter queues them, both from
//! here, so the two agree write for write.

use crate::{Profile, Screen, Write};

/// What a scene declares of the fixed layer (04 §7 ▸ `hud`; 05 ▸ HUD and
/// window): its HUD's rows, its message box, and a top HUD's overlay, the
/// rows its second window segment shows (`hud top 1 overlay 9`; rulings ▸
/// Eighty-ninth round 1, question 570).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixedLayer {
    /// `hud top N`'s N, 0 for none.
    pub hud_top: u8,
    /// `hud bottom N`'s N, 0 for none.
    pub hud_bottom: u8,
    /// `messages rows R at row Y` as (Y, R).
    pub messages: Option<(u8, u8)>,
    /// `overlay 9..11` as (9, 2): its first row and how many rows.
    pub overlay: Option<(u8, u8)>,
}

impl FixedLayer {
    /// The declared rows on the screen, in screen tiles, ascending: a top
    /// HUD's first N, a bottom one's last N, the message box's, and a top
    /// HUD's overlay rows, its second window segment (an overlay with no
    /// top HUD shows none).
    pub fn rows(&self, screen: &Screen) -> Vec<u16> {
        let h = screen.height_tiles;
        let mut rows = vec![false; usize::from(h)];
        let mut cover = |from: u16, n: u16| {
            for r in from..from.saturating_add(n).min(h) {
                rows[usize::from(r)] = true;
            }
        };
        cover(0, u16::from(self.hud_top));
        let bottom = u16::from(self.hud_bottom);
        cover(h.saturating_sub(bottom), bottom);
        if let Some((at, n)) = self.messages {
            cover(u16::from(at), u16::from(n));
        }
        if let Some((at, n)) = self.overlay
            && self.hud_top > 0
        {
            cover(u16::from(at), u16::from(n));
        }
        (0..h).filter(|&r| rows[usize::from(r)]).collect()
    }
}

impl Profile {
    /// `clear(bg)`: every row of the first hardware map, whole.
    pub fn clear_bg(&self) -> Vec<Write> {
        (0..self.maps.height_tiles)
            .filter_map(|r| {
                Some(Write {
                    address: self.maps.cell_address(0, 0, r)?,
                    length: self.maps.width_tiles,
                })
            })
            .collect()
    }

    /// `clear(fixed)`: each of `rows` of the fixed layer, the second
    /// hardware map, a row at its row (question 451), the screen's width
    /// from column 0.
    pub fn clear_fixed(&self, rows: &[u16]) -> Vec<Write> {
        rows.iter()
            .filter_map(|&r| {
                Some(Write {
                    address: self.maps.cell_address(1, 0, r)?,
                    length: self.screen.width_tiles,
                })
            })
            .collect()
    }
}
