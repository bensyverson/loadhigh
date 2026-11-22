//! Review rv243's oracle probes of commit 75628301: a `blit` of a picture
//! handle computed at run time (`BlitPicture::Computed`, ldh-gb
//! blit.asm ▸ BlitHandle). A picture value is its index among the
//! program's pictures on the ROM and its `AssetId` in the interpreter, so
//! the two must name the same picture for every value a checked program
//! can hold.

use crate::rv114_probes::{must_agree, ticks};

/// A picture field no initializer reaches: the interpreter's zero of an
/// asset is `AssetId(0)` (ldh-interp value.rs ▸ `Storage::zero`), the
/// first asset of any kind — here the tileset or the map — while the ROM's
/// zero byte is picture index 0, `small`. The interpreter stops at the
/// blit as mistyped; the ROM draws `small`.
const ZERO: &str = r#"game Rv243Zero { target: dmg, edition: 1 }
tiles aat (e, w)
map aam cell 8 legend { '.': e, '#': w } """
..
"""
picture small 16x16 from "small.pixels"
record Holder { art: picture }
var h: Holder
scene S allow tear {
  wait 1
  blit(h.art, 0, 0)
  wait 1
  loop { yield }
}
start S
"#;

/// rv243 F2: a zero-valued picture handle names a different asset on each
/// executor.
#[test]
#[ignore = "red probe: rv243 F2 (a zero picture handle is AssetId 0 in the interpreter, picture 0 on the ROM)"]
fn a_zero_picture_handle_blits_alike() {
    must_agree("rv243-zero-picture", ZERO, &ticks(4));
}

/// The control: the same blit with the field initialized agrees.
#[test]
fn an_initialized_picture_handle_blits_alike() {
    let src = ZERO.replace(
        "record Holder { art: picture }",
        "record Holder { art: picture = small }",
    );
    must_agree("rv243-set-picture", &src, &ticks(4));
}
