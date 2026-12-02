//! A later part's `shift` (rulings ▸ Ninetieth round 1; 04 §7 ▸ Sprite
//! parts, shifts), checker side: the typed AST carries each shift with its
//! names resolved to indices, and what the sprite lacks, what is written
//! twice and what cannot shift is refused. A refused shift is not carried.

use ldh_ir::ast::{FrameShift, PartDecl, ShiftDecl};

/// A sprite whose hat has the shift lines `shifts` and whose trick has
/// `trick_shifts`, each a line or several, then an animation.
fn sprite(shifts: &str, trick_shifts: &str) -> String {
    let parts = format!(
        "sprite lead 32x32 from \"pulse.png\" (rest, sing, change)\n  part who (froggy, huggy, zoey)\n  part hat from \"hats.png\" (eighth, quarter)\n{shifts}  part trick from \"tricks.png\" (plain, shades, phones)\n{trick_shifts}"
    );
    format!("{} {{\n  bop: [rest, sing] every 8\n}}\n", parts.trim_end())
}

fn diagnostics(src: &str) -> Vec<String> {
    let files = [ldh_syntax::check("t.ldh", src)];
    assert!(files[0].errors().is_empty(), "{:?}", files[0].errors());
    ldh_check::check(&files)
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn accepted(src: &str) -> Vec<PartDecl> {
    let files = [ldh_syntax::check("t.ldh", src)];
    assert!(files[0].errors().is_empty(), "{:?}", files[0].errors());
    let checked = ldh_check::check(&files);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let typed = checked.runnable().expect("a typed AST");
    typed
        .assets
        .iter()
        .find(|a| a.name == "lead")
        .expect("lead")
        .parts
        .clone()
}

#[track_caller]
fn refused(src: &str) -> Vec<String> {
    let ds = diagnostics(src);
    assert!(!ds.is_empty(), "accepted: {src}");
    ds
}

#[test]
fn shifts_reach_the_typed_ast_as_indices() {
    let parts = accepted(&sprite(
        "    shift who.froggy (sing: (0, -5), change: (0, -3))\n    shift who.zoey (rest: (1, 0))\n",
        "    shift who.huggy (sing: (-2, 3)) except (shades, phones)\n",
    ));
    assert!(parts[0].shifts.is_empty());
    assert_eq!(
        parts[1].shifts,
        [
            ShiftDecl {
                when: 0,
                frames: vec![
                    FrameShift {
                        frame: 1,
                        dx: 0,
                        dy: -5
                    },
                    FrameShift {
                        frame: 2,
                        dx: 0,
                        dy: -3
                    },
                ],
                except: vec![],
            },
            ShiftDecl {
                when: 2,
                frames: vec![FrameShift {
                    frame: 0,
                    dx: 1,
                    dy: 0
                }],
                except: vec![],
            },
        ]
    );
    assert_eq!(
        parts[2].shifts,
        [ShiftDecl {
            when: 1,
            frames: vec![FrameShift {
                frame: 1,
                dx: -2,
                dy: 3
            }],
            except: vec![1, 2],
        }]
    );
}

#[test]
fn a_zero_offset_and_a_shiftless_sprite_are_fine() {
    let parts = accepted(&sprite("    shift who.huggy (rest: (0, 0))\n", ""));
    assert_eq!(parts[1].shifts.len(), 1);
    assert!(parts[2].shifts.is_empty());
}

#[test]
fn the_largest_offsets_inside_the_frame_are_fine() {
    accepted(&sprite("    shift who.huggy (sing: (-31, 31))\n", ""));
}

#[test]
fn an_offset_as_large_as_the_frame_is_refused() {
    let ds = refused(&sprite("    shift who.huggy (sing: (0, -32))\n", ""));
    assert_eq!(
        ds,
        [
            "D-PART-SHIFT: shift who.huggy of part hat is refused: (0, -32) moves the 32x32 frame by its whole height or more, so no pixel stays"
        ]
    );
    let ds = refused(&sprite("    shift who.huggy (sing: (32, 0))\n", ""));
    assert_eq!(ds.len(), 1, "{ds:?}");
    assert!(ds[0].starts_with("D-PART-SHIFT:"), "{ds:?}");
    let ds = refused(&sprite(
        "    shift who.huggy (sing: (99999999999999999999, 0))\n",
        "",
    ));
    assert_eq!(ds.len(), 1, "{ds:?}");
    assert!(ds[0].starts_with("D-PART-SHIFT:"), "{ds:?}");
}

#[test]
fn the_first_part_cannot_shift() {
    let src = "sprite lead 32x32 from \"p.png\" (rest, sing)\n  part who (froggy, huggy)\n    shift who.froggy (sing: (0, 1))\n  part hat from \"h.png\" (a, b)\n";
    assert_eq!(
        refused(src),
        [
            "D-PART-SHIFT: shift who.froggy of part who is refused: part who is sprite lead's first, whose sheet is the sprite's own"
        ]
    );
}

#[test]
fn only_the_first_part_keys_a_shift() {
    let ds = refused(&sprite("", "    shift hat.quarter (sing: (0, 1))\n"));
    assert_eq!(
        ds,
        [
            "D-PART-SHIFT: shift hat.quarter of part trick is refused: hat is not sprite lead's first part, who, the only one a shift is keyed by"
        ]
    );
}

#[test]
fn a_key_that_is_no_part_is_an_unknown_name() {
    let ds = refused(&sprite("    shift hwo.froggy (sing: (0, 1))\n", ""));
    assert_eq!(ds, ["D-UNKNOWN-NAME: hwo is not declared; nearest: who"]);
}

#[test]
fn an_unknown_variant_is_an_unknown_name() {
    let ds = refused(&sprite("    shift who.frogy (sing: (0, 1))\n", ""));
    assert_eq!(
        ds,
        ["D-UNKNOWN-NAME: frogy is not declared; nearest: froggy"]
    );
    let ds = refused(&sprite(
        "",
        "    shift who.huggy (sing: (0, 1)) except (shade)\n",
    ));
    assert_eq!(
        ds,
        ["D-UNKNOWN-NAME: shade is not declared; nearest: shades"]
    );
}

#[test]
fn an_unknown_frame_is_an_unknown_frame() {
    let ds = refused(&sprite("    shift who.froggy (sin: (0, 1))\n", ""));
    assert_eq!(
        ds,
        ["D-UNKNOWN-FRAME: sprite lead has no frame sin; nearest: sing"]
    );
}

#[test]
fn an_animation_is_no_frame() {
    let ds = refused(&sprite("    shift who.froggy (bop: (0, 1))\n", ""));
    assert_eq!(ds, ["D-UNKNOWN-FRAME: sprite lead has no frame bop"]);
}

#[test]
fn a_frame_written_twice_is_member_twice() {
    let ds = refused(&sprite(
        "    shift who.froggy (sing: (0, 1), sing: (0, 2))\n",
        "",
    ));
    assert_eq!(
        ds,
        ["D-MEMBER-TWICE: sing is named twice in shift who.froggy of part hat"]
    );
}

#[test]
fn a_key_written_twice_is_member_twice() {
    let ds = refused(&sprite(
        "    shift who.froggy (sing: (0, 1))\n    shift who.froggy (change: (0, 2))\n",
        "",
    ));
    assert_eq!(
        ds,
        ["D-MEMBER-TWICE: froggy is named twice in part hat of sprite lead"]
    );
}

#[test]
fn an_except_variant_written_twice_is_member_twice() {
    let ds = refused(&sprite(
        "",
        "    shift who.huggy (sing: (0, 1)) except (shades, shades)\n",
    ));
    assert_eq!(
        ds,
        ["D-MEMBER-TWICE: shades is named twice in the except of shift who.huggy of part trick"]
    );
}

#[test]
fn every_refusal_in_one_shift_is_reported() {
    let ds = refused(&sprite(
        "    shift who.frogy (sin: (0, 1), change: (0, -40))\n",
        "",
    ));
    assert_eq!(ds.len(), 3, "{ds:?}");
}

#[test]
fn a_refused_shift_leaves_the_tree_refused_not_half_shifted() {
    // The same sprite without the bad rule keeps the good one.
    let files = [ldh_syntax::check(
        "t.ldh",
        &sprite(
            "    shift who.froggy (sing: (0, 1))\n    shift who.huggy (sin: (0, 1))\n",
            "",
        ),
    )];
    let checked = ldh_check::check(&files);
    assert!(checked.runnable().is_none(), "a refused program is not run");
}
