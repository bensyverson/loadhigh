//! Sprite parts on the ROM (04 §7 ▸ Sprite parts; leaf 1gx7cK): a
//! parted sprite draws its slots under the power-on look (ldh-assets'
//! sheets), and a part's read, its assignment and `pending`, which need
//! the look in WRAM and the slots streamed, are refused by name until
//! they are lowered.

use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n\
     sprite lead 8x16 (rest) part who (a, b) part hat from \"h.png\" (bare, wide)\n\
     actor Singer 8x16 sprite lead { }\nvar n: u8 = 0\nvar p: bool = false\n";

fn refused(body: &str, why: &str) {
    let src = format!("{HEAD}scene S {{\n  spawn Singer\n{body}  loop {{ yield }}\n}}\nstart S\n");
    match lower_text("p", &src) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

#[test]
fn a_parts_assignment_is_refused_by_name() {
    refused("  lead.hat = .wide\n", "a sprite part's assignment");
}

#[test]
fn a_parts_read_is_refused_by_name() {
    refused("  n = lead.who as u8\n", "a sprite part's read");
}

#[test]
fn pending_is_refused_by_name() {
    refused("  p = lead.pending\n", "a parted sprite's `pending`");
}

/// A parted sprite no statement reads or assigns lowers.
#[test]
fn a_parted_sprite_alone_lowers() {
    let src = format!("{HEAD}scene S {{\n  spawn Singer\n  loop {{ yield }}\n}}\nstart S\n");
    lower_text("p", &src).expect("lowers");
}
