//! Leaf 9pwSlR (rv276 F2): the bank plan's ROM0 padding estimate
//! ([`ldh_gb::rom0_padding`]) on a hand-written `.map`, with the units the
//! plan may still leave in ROM0 as floating sections beside the fixed ones.

use ldh_gb::rom0_padding;

/// A `.map` with ROM0 sections `(name, start, bytes)`.
fn map(sections: &[(&str, u32, u32)]) -> String {
    let mut out = String::from("SUMMARY:\n\nROM0 bank #0:\n");
    for (name, start, bytes) in sections {
        out.push_str(&format!(
            "\tSECTION: ${start:04x}-${:04x} (${bytes:04x} bytes) [\"{name}\"]\n",
            start + bytes - 1
        ));
    }
    out
}

/// Four aligned obstacles around a hole of 1000 bytes, from 100 to 1100.
fn holed() -> (String, Vec<(String, u32, bool)>) {
    let sections = [
        ("a", 0, 100),
        ("b", 1100, 100),
        ("c", 1200, 10),
        ("d", 1210, 10),
    ];
    let obstacles = sections
        .iter()
        .map(|(n, _, b)| ((*n).to_owned(), *b, true))
        .collect();
    (map(&sections), obstacles)
}

#[test]
fn a_unit_that_takes_the_hole_first_costs_its_remainder() {
    let (map, obstacles) = holed();
    // Fixed floats of 500 and 500 fill the hole exactly, but a 510-byte
    // unit left in ROM0 is placed first and wastes the other 490.
    assert_eq!(
        rom0_padding(&map, &obstacles, 4, (&[500, 500], &[510])),
        490
    );
}

#[test]
fn with_no_movable_unit_the_fixed_floats_alone_fill_the_hole() {
    let (map, obstacles) = holed();
    assert_eq!(rom0_padding(&map, &obstacles, 4, (&[500, 500], &[])), 0);
}

#[test]
fn a_unit_that_fits_beside_the_floats_adds_no_cost() {
    let (map, obstacles) = holed();
    assert_eq!(rom0_padding(&map, &obstacles, 4, (&[500, 500], &[10])), 0);
}

#[test]
fn each_unit_alone_counts_not_only_all_of_them() {
    let (map, obstacles) = holed();
    // All the units together fill the hole (the 490 fits what the 510
    // leaves), but the 510 alone, with the fixed 500s, wastes 490.
    assert_eq!(
        rom0_padding(&map, &obstacles, 4, (&[500, 500], &[510, 490])),
        490
    );
}

#[test]
fn the_estimate_is_never_above_the_worst_padding() {
    let (map, obstacles) = holed();
    // One aligned section costs at most 255, however big the hole.
    assert_eq!(rom0_padding(&map, &obstacles, 1, (&[], &[])), 255);
    assert_eq!(
        rom0_padding(&map, &obstacles, 1, (&[500, 500], &[510])),
        255
    );
}

#[test]
fn an_aligned_section_the_map_does_not_place_costs_the_worst() {
    let (map, mut obstacles) = holed();
    obstacles.push(("missing".to_owned(), 8, true));
    assert_eq!(
        rom0_padding(&map, &obstacles, 5, (&[500, 500], &[])),
        5 * 255
    );
}

#[test]
fn a_fixed_section_the_map_does_not_place_is_no_obstacle() {
    let (map, mut obstacles) = holed();
    obstacles.push(("missing".to_owned(), 8, false));
    assert_eq!(rom0_padding(&map, &obstacles, 4, (&[500, 500], &[])), 0);
}

/// A banked link that finds no room in ROM0 for a game the plan admitted
/// is the program's D-ROM-OVERFLOW at the manifest, naming the section's
/// owner and the plan's ROM0 bytes, not gbcli's raw placement error.
#[test]
fn a_link_failure_after_an_admitted_plan_is_a_rom_overflow() {
    let e = ldh::build_banks::link_overflow("game.ldh:1:1", "text waits:1:glyph classes", 16_300);
    let text = e.message.clone();
    assert!(
        text.contains("game.ldh:1:1: D-ROM-OVERFLOW: bank 0 overflows"),
        "{text}"
    );
    assert!(text.contains("16,300 of 16,384"), "{text}");
    assert!(text.contains("glyph classes"), "{text}");
    assert!(!text.contains("Unable to place"), "{text}");
}
