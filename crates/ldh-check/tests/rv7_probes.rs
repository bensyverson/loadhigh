//! Probes from the independent review of 50ef93d and 25a2b2a: each test
//! states the behavior the checker should have and fails today. They are
//! the fixes' red tests.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[track_caller]
fn has(src: &str, want: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d.starts_with(want)),
        "want {want}, got {got:#?}\n{src}"
    );
}

// ---- W-PARTS-SHARED follows a call head that is not the proc --------------

/// parts_shared.rs `called` takes the first token of every call as a callee
/// and follows any proc of that name, so a ring local named like a proc
/// that spawns makes the scene "hold" what the proc spawns, though the
/// scene never calls it.
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_ring_local_named_like_a_spawning_proc_does_not_make_the_scene_hold_its_kind() {
    clean(
        "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead { }\npool band: Singer[2]\nproc fill() {\n  spawn Singer in band\n}\nscene Stage {\n  var fill: ring<u8, 4> = []\n  fill.push(1)\n  wait 1\n}\n",
    );
}

// ---- a sprite's frames and anims are not parts ----------------------------

/// parts.rs `sprite_lacks` reports `pending` on a sprite without parts
/// before asking whether `pending` is one of its frames.
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_frame_named_pending_on_a_sprite_without_parts_is_a_frame() {
    clean(
        "sprite flag 8x8 (waving, pending)\nactor Pole 8x8 sprite flag {\n  frame = flag.pending\n  wait 1\n}\nscene Main {\n  spawn Pole\n  wait 1\n}\n",
    );
}

/// parts.rs `sprite_lacks` reads `lead.Hat` as the part's enum written as a
/// value before asking whether `Hat` is one of the sprite's frames.
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_frame_named_like_a_parts_enum_is_a_frame() {
    clean(
        "sprite lead 16x16 (Hat, rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead {\n  frame = lead.Hat\n  wait 1\n}\nscene Main {\n  spawn Singer\n  wait 1\n}\n",
    );
}

// ---- D-COUNT-RANGE: every integer literal ---------------------------------

/// counts.rs `push` returns early unless the token is a decimal Int, so a
/// hexadecimal or binary `speed` count escapes the range (`seamless fade`
/// and `animtiles … every` take only a decimal INT in the grammar).
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_hex_speed_of_zero_is_out_of_range() {
    has(
        "font f fixed\nscene Title {\n  text \"hi\" at (1, 2) speed 0x00\n  wait 1\n}\n",
        "D-COUNT-RANGE",
    );
}

#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_binary_speed_of_zero_is_out_of_range() {
    has(
        "font f fixed\nscene Title {\n  text \"hi\" at (1, 2) speed 0b0\n  wait 1\n}\n",
        "D-COUNT-RANGE",
    );
}

#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_hex_speed_over_255_is_out_of_range() {
    has(
        "font f fixed\nscene Title {\n  text \"hi\" at (1, 2) speed 0x100\n  wait 1\n}\n",
        "D-COUNT-RANGE",
    );
}

// ---- D-BUILTIN-READONLY's remedy for a number ------------------------------

/// The catalog's one remedy, `wait until !{place}`, fits the bools
/// (`loading`, `pending`); `ticks` is a number, so `!ticks` is not a
/// program to write.
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn writing_ticks_is_not_told_to_negate_it() {
    let ds = diags("scene Main {\n  ticks = 0\n  wait 1\n}\n");
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-BUILTIN-READONLY")
        .expect("D-BUILTIN-READONLY");
    let r = d.remedy.clone().unwrap_or_default();
    assert!(!r.contains("!ticks"), "{r}");
}

// ---- low: neighbors of D-MEMBER-TWICE and of qualified variant payloads ----

/// items.rs runs `names_twice` for an enum and a part only; a union's
/// variant named twice is accepted.
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_union_variant_named_twice_is_refused() {
    has(
        "union U { A, B(n: u8), A }\nscene Main {\n  var u: U = .A\n  wait 1\n}\n",
        "D-MEMBER-TWICE",
    );
}

/// implicit.rs `variant_args` types a payload argument with its field's
/// type as the expectation but never checks it against the field, for
/// `Union.Variant(...)` as for `.Variant(...)`.
#[test]
#[ignore = "red until leaf LUuocK
  OSRTs9 now has 8 children; complete them all to auto-close the parent. fixes the review of 50ef93d and 25a2b2a"]
fn a_qualified_variant_payload_of_the_wrong_kind_is_a_mismatch() {
    has(
        "union Act { Idle, Move(by: i8) }\nscene Main {\n  var a: Act = Act.Move(by: true)\n  wait 1\n}\n",
        "D-TYPE-MISMATCH",
    );
}
