//! Review probes for 1a34a6f (the seamless fade and sprite parts). Each test
//! names the behavior it expects and fails today; they are the fix's red
//! tests.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn has(src: &str, code: &str) -> bool {
    checked(src).iter().any(|d| d.code.name() == code)
}

// ---- W-PARTS-SHARED: a pool's capacity decides ---------------------------
//
// Rewritten under Ben's ruling on question 106 (rulings ▸ Thirty-eighth
// round 2): a scene can hold two when it spawns a parted kind whose pool
// holds two or more, however many `spawn` statements it has, and two single
// kinds showing one sprite have a slot each. The review's probes asserted
// no warning here; under the ruling each is a warning. The names are the
// review's, kept so the leaf's notes still find them.

/// One straight-line spawn into a pool of four: the pool holds two or more,
/// so the scene can hold two. This was W-PARTS-SHARED's old help page
/// example.
#[test]
fn one_spawn_into_a_pool_of_four_cannot_hold_two() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead { }\npool band: Singer[4]\nscene Stage { spawn Singer in band }\n";
    assert!(has(src, "W-PARTS-SHARED"), "{:?}", codes(src));
}

/// A pool of two whose only spawn, in this scene, is a single statement.
#[test]
fn one_spawn_into_a_pool_of_two_cannot_hold_two() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead { }\npool band: Singer[2]\nscene Stage { }\nscene Other { spawn Singer in band }\n";
    assert!(has(src, "W-PARTS-SHARED"), "{:?}", codes(src));
}

/// Two single kinds showing one sprite, the first killed before the second
/// is spawned: each kind has a slot, so the scene's capacity is two.
#[test]
fn a_single_kind_killed_before_another_is_spawned_cannot_hold_two() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead { }\nactor Mic 16x16 sprite lead { }\nscene Stage {\n  spawn Singer\n  kill Singer\n  spawn Mic\n}\n";
    assert!(has(src, "W-PARTS-SHARED"), "{:?}", codes(src));
}

// ---- part enums whose synthesized names collide ---------------------------

/// Parts `Hat` and `hat` are different names, so neither is D-PART-NAME-TAKEN
/// as 02 states the rule, yet both synthesize enum `lead.Hat`, and the second
/// part's variants are looked up in the first's: `.tall` is a false
/// D-UNKNOWN-NAME. The later part is refused (D-PART-NAME-TAKEN, leaf
/// JYAUtz) and its uses are untyped, with no cascade.
#[test]
fn parts_differing_only_in_case_do_not_share_one_enum() {
    let src = "sprite lead 16x16 (rest) part Hat (bare, wide) part hat from \"h.png\" (tall, short)\nproc p() {\n  lead.hat = .tall\n}\n";
    let ds = codes(src);
    assert!(
        ds.iter().any(|d| d.starts_with("D-PART-NAME-TAKEN")),
        "{ds:?}"
    );
    assert!(
        !ds.iter().any(|d| d.starts_with("D-UNKNOWN-NAME")),
        "{ds:?}"
    );
}

// ---- the fade count's range (04 §7: N in 1-255) ---------------------------
//
// The review expected D-LITERAL-RANGE; leaf JYAUtz gave a count's range its
// own code, D-COUNT-RANGE, since D-LITERAL-RANGE's wording names a type's
// maximum and its remedy a wider type (08 ▸ Revision 29).

#[test]
fn a_seamless_fade_of_zero_is_out_of_range() {
    let src = "scene A {\n  goto B seamless fade 0\n}\nscene B { }\n";
    assert!(has(src, "D-COUNT-RANGE"), "{:?}", codes(src));
}

#[test]
fn a_seamless_fade_over_255_is_out_of_range() {
    let src = "scene A {\n  goto B seamless fade 256\n}\nscene B { }\n";
    assert!(has(src, "D-COUNT-RANGE"), "{:?}", codes(src));
}

// ---- read-only built-ins reached through `inout` --------------------------

#[test]
fn pending_passed_inout_is_read_only() {
    let src = "sprite lead 16x16 (rest, sing) part hat (bare, wide)\nproc q(inout b: bool) { }\nproc p() {\n  q(&lead.pending)\n}\n";
    assert!(has(src, "D-BUILTIN-READONLY"), "{:?}", codes(src));
}

#[test]
fn loading_passed_inout_is_read_only() {
    let src = "proc q(inout b: bool) { }\nproc p() {\n  q(&loading)\n}\n";
    assert!(has(src, "D-BUILTIN-READONLY"), "{:?}", codes(src));
}

// ---- low: members a sprite does not have ----------------------------------

/// `pending` exists only on a parted sprite (03 ▸ A sprite's parts); on a
/// sprite with no parts the write is accepted silently.
#[test]
fn pending_on_a_sprite_without_parts_is_refused() {
    let src = "sprite lead 16x16 (rest, sing)\nproc p() {\n  lead.pending = true\n}\n";
    assert!(!codes(src).is_empty(), "accepted");
}
