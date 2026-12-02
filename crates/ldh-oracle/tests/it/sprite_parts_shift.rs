//! A later part's `shift` on the ROM against the interpreter (04 §7 ▸
//! Sprite parts, shifts; leaf oKMkVI): the cap of sprite_parts_rom.rs
//! moved down and right in frame `sing` alone, so one pixel row of it falls
//! into the unit below, and the screen compared pixel for pixel with the
//! interpreter's frame, a flipped Singer included: the shift is in the
//! sprite's own pixels, so a flip mirrors its dx with the picture.

use crate::sprite_parts_rom::{SOURCE, compared};

/// `SOURCE` with the cap shifted in `sing` while `who` is `a` (the
/// power-on look): 2 right and 15 down, so its two ink rows (rows 0 and
/// 1 of the frame) land on rows 15 and 16, either side of the unit edge,
/// and its right two columns leave the 8-wide frame.
fn shifted() -> String {
    SOURCE.replace(
        "actor Singer",
        "  shift who.a (sing: (2, 15))\nactor Singer",
    )
}

#[test]
fn a_shifted_part_agrees_with_the_interpreter_flipped_or_not() {
    let Some((d, drawn, frame)) = compared(&shifted(), "shifted", 10, 30) else {
        eprintln!("skipped: no gbcli or no RGBDS");
        return;
    };
    assert!(drawn > 150, "the interpreter draws the Singers: {drawn}");
    assert!(
        d.is_empty(),
        "{} pixels differ, the first (x, y, interpreter, ROM): {:?}",
        d.len(),
        &d[..d.len().min(8)]
    );
    let at = |x: usize, y: usize| frame.shades[y * usize::from(frame.width) + x];
    // The second Singer (frame `sing`, at x 40, y 24): the cap's rows 0
    // and 1, shade 2, now on frame rows 15 and 16, from x 42; frame rows
    // 15 and 16 are the box's bottom edge (3) and the mouth's top (1).
    assert_eq!(
        (at(40, 39), at(41, 39), at(42, 39), at(47, 39)),
        (3, 3, 2, 2)
    );
    assert_eq!(
        (at(40, 40), at(41, 40), at(42, 40), at(47, 40)),
        (1, 1, 2, 2)
    );
    // Where the cap was, the frame's own pixels now show: row 0 is the box.
    assert_eq!(at(42, 24), 3);
    // The third (flipped, at x 61, y 30): the picture mirrored, so the
    // cap covers the object's left six columns' mirror, x 61 to 66, and
    // the two columns it left bare, the box's, show at x 67 and 68.
    assert_eq!(
        (at(61, 45), at(66, 45), at(67, 45), at(68, 45)),
        (2, 2, 3, 3)
    );
    // The first (frame `rest`, not moved) keeps its cap on row 0.
    assert_eq!((at(16, 24), at(23, 24)), (2, 2));
}
