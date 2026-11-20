//! Leaf a640Bz: the sound service in LIR (patterns.md Errata 46, 48). A
//! program with an inline tone carries std.sound's image addresses and
//! the effect player, a routine that calls std.sound's `pulse`, `tune`
//! and `stop` and reads each tone's pitches from a table; a `play` of a
//! tone requests it (K11) and a `play` of a silent sfx lowers to nothing;
//! the layout map names the sound step's code (`$sound`). Arrays a
//! computed index reads are refused by name where the backend has no row.

use ldh_ir::LayoutItem;
use ldh_ir::lir::{self, Op};

use crate::support::{lower, lower_text};

const TONES: &str = r"game Tones { target: dmg, edition: 1 }
sfx quiet
sfx blip: tone E6 to A6 for 4
var n: u8 = 0
scene S {
  every frame {
    n +%= 1
    if n == 3 { play blip }
    if n == 5 { play quiet }
  }
  loop { yield }
}
start S
";

fn ops(p: &lir::Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

/// The sfx are numbered in the typed AST's (name) order from 1, so blip
/// is 1 and quiet 2: only blip's `play` stores a request.
#[test]
fn a_tone_play_requests_its_tone_and_a_silent_play_lowers_to_nothing() {
    let p = lower_text("tones", TONES).unwrap();
    let plays: Vec<u8> = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Play(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(plays, [1]);
}

#[test]
fn a_tone_program_carries_the_sound_service_and_its_effect_player() {
    let p = lower_text("tones", TONES).unwrap();
    let s = p.sound.as_ref().expect("the sound service");
    let r = s.effects.expect("the effect player");
    assert_eq!(p.routines[r].name, "sound effects");
    let names: Vec<&str> = p.routines.iter().map(|r| r.name.as_str()).collect();
    for called in ["sound.pulse", "sound.tune", "sound.stop"] {
        assert!(names.contains(&called), "{called} in {names:?}");
    }
    // std.sound's image, its cells and its marks, one after another as
    // std.sound declares them.
    assert_eq!((s.cells - s.image, s.pending - s.cells), (18, 16));
    // E6 is 64 semitones above C1 and A6 69: four steps from 64 × 256 to
    // 69 × 256, each a third of the way, truncated.
    let pitches: Vec<u8> = [16_384u16, 16_810, 17_237, 17_664]
        .iter()
        .flat_map(|p| p.to_le_bytes())
        .collect();
    assert!(p.tables.contains(&pitches), "{:?}", p.tables);
}

#[test]
fn the_layout_map_names_the_sound_step_only_where_there_is_sound() {
    let sound = |p: &lir::Program| {
        ldh_lower::layout_map(p)
            .items
            .iter()
            .any(|i| matches!(i, LayoutItem::Sound(_)))
    };
    let tones = lower_text("tones", TONES).unwrap();
    assert!(sound(&tones));
    let layout = ldh_lower::layout_map(&tones).to_json();
    assert!(layout.contains("\"vars.sound.fresh\""), "{layout}");
    // Since question 925 (a) an array's elements are traced (rulings ▸
    // Hundred-eighteenth round 1); this asserted the image was not.
    assert!(layout.contains("\"vars.sound.image[0]\""), "{layout}");
    let pong = lower("pong");
    assert!(pong.sound.is_none() && !sound(&pong));
}

/// The frozen traces' Pong declares its sfx with no tone: its `play`s
/// request nothing, and it reaches no std.sound.
#[test]
fn the_silent_pong_plays_nothing() {
    let p = lower("pong");
    assert!(!ops(&p).any(|op| matches!(op, Op::Play(_))));
}

fn refusal(src: &str) -> String {
    match lower_text("refused", src) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("lowered"),
    }
}

#[test]
fn an_index_wider_than_a_byte_is_refused_by_name() {
    let e = refusal(
        r"game W { target: dmg, edition: 1 }
var a: u8[4]
var i: u16 = 0
var x: u8 = 0
scene S {
  every frame { x = a[i % 4] }
  loop { yield }
}
start S
",
    );
    assert!(e.contains("an index wider than a byte"), "{e}");
}

/// A whole array assigned copies leaf by leaf, as a record does (leaf
/// nyj38v, patterns.md Errata 171: arrays of records copy whole elements,
/// and a whole array is the same copy; this was refused by name before,
/// and earlier still passed a whole array to a `fn`, which lowers by its
/// address, crates/ldh-oracle/tests/it/lang_array_args.rs). The ROM's
/// agreement is crates/ldh-oracle/tests/it/lang_record_arrays.rs's.
#[test]
fn a_whole_array_assigned_copies_leaf_by_leaf() {
    let p = lower_text(
        "copied",
        r"game P { target: dmg, edition: 1 }
var a: u8[4]
var b: u8[4]
scene S {
  every frame { b = a }
  loop { yield }
}
start S
",
    )
    .unwrap();
    let copies = ops(&p).filter(|op| matches!(op, Op::Copy { .. })).count();
    assert!(copies >= 4, "each element copied: {copies}");
}

/// Leaf pxkDP6 refused a `for` over a range whose body can wait outside a
/// task's frame, its binder and end in temporaries no wait keeps. Leaf
/// 8jXhZR keeps the binder in the scene's storage (patterns.md Errata
/// 159); the end is a constant, so it takes no byte.
#[test]
fn a_range_whose_body_waits_in_a_script_keeps_its_binder() {
    let text = r"game R { target: dmg, edition: 1 }
var x: u8 = 0
scene S {
  loop {
    for i in 0..4 {
      x = i
      wait 1
    }
  }
}
start S
";
    crate::support::lowers_with_stored(text, 1);
    let p = lower_text("r", text).expect("lowers");
    assert_eq!(crate::support::stored_bytes(&p, "S").1, 0);
}
