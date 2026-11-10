//! Rulings ▸ Thirty-seventh round 1 to 3, checker side (03 ▸ A sprite's
//! parts, and a scene's `loading`; 04 §7 ▸ Tile data under `seamless` and ▸
//! Sprite parts): `loading`, a read-only bool built-in no declaration may
//! shadow; a parted sprite's part fields, one enum per part, written where
//! `settile` may be called (a `fn` may only read them), and its read-only
//! `pending`; what a part may be named (D-PART-NAME-TAKEN); a part's enum
//! not written as a type in edition 1 (D-PART-TYPE-WRITTEN, open question
//! 96); and W-PARTS-SHARED where a scene's own spawns, its map's legend and
//! its actors' spawns show it can hold two actors showing one parted sprite.

use ldh_diag::Diagnostic;

const LEAD: &str = "sprite lead 32x32 (rest, sing) part hat (bare, narrow, wide) part trick from \"t.png\" (plain, shades) { bop: [rest, sing] every 8 }\n";

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<String> {
    checked(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| d.message.clone())
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

fn with_lead(body: &str) -> String {
    format!("{LEAD}{body}")
}

// ---- `loading` -----------------------------------------------------------

#[test]
fn loading_is_a_bool_a_scene_may_wait_on() {
    clean("scene Options {\n  wait until !loading\n  if loading { yield }\n}\n");
}

#[test]
fn loading_is_typed_bool() {
    assert_eq!(
        of("proc p() {\n  let n: u8 = loading\n}\n", "D-TYPE-MISMATCH"),
        ["expected u8 in local n, found bool (loading)"]
    );
}

#[test]
fn loading_is_read_only() {
    assert_eq!(
        all("scene Options {\n  loading = false\n}\n"),
        ["D-BUILTIN-READONLY: loading is read-only; the runtime sets it"]
    );
}

#[test]
fn loading_may_not_be_shadowed() {
    assert_eq!(
        of("proc p() {\n  let loading = 3\n}\n", "D-SHADOWS-BUILTIN"),
        ["let loading shadows the built-in loading"]
    );
    assert_eq!(
        of("var loading: bool = false\n", "D-SHADOWS-BUILTIN"),
        ["var loading shadows the built-in loading"]
    );
}

// ---- part fields -----------------------------------------------------------

#[test]
fn a_part_is_assigned_a_variant_in_a_proc() {
    clean(&with_lead(
        "proc dress() {\n  lead.hat = .narrow\n  lead.trick = .shades\n}\n",
    ));
}

#[test]
fn a_part_may_be_assigned_in_a_scene_and_an_actor() {
    clean(&with_lead(
        "scene Flair {\n  lead.hat = .wide\n}\nactor Lead 32x32 sprite lead {\n  every frame { lead.hat = .bare }\n}\n",
    ));
}

#[test]
fn a_part_is_typed_by_its_enum() {
    assert_eq!(
        of(
            &with_lead("proc p() {\n  let n: u8 = lead.hat\n}\n"),
            "D-TYPE-MISMATCH"
        ),
        ["expected u8 in local n, found lead.Hat (lead.hat)"]
    );
}

#[test]
fn a_variant_the_part_lacks_is_unknown() {
    assert_eq!(
        of(
            &with_lead("proc p() {\n  lead.hat = .tall\n}\n"),
            "D-UNKNOWN-NAME"
        )
        .len(),
        1
    );
}

#[test]
fn another_parts_variant_is_unknown() {
    // Each part is its own enum: `.shades` is a trick, not a hat.
    assert_eq!(
        of(
            &with_lead("proc p() {\n  lead.hat = .shades\n}\n"),
            "D-UNKNOWN-NAME"
        )
        .len(),
        1
    );
}

#[test]
fn a_number_is_not_a_variant() {
    assert_eq!(
        of(
            &with_lead("proc p() {\n  lead.hat = 2\n}\n"),
            "D-TYPE-MISMATCH"
        )
        .len(),
        1
    );
}

#[test]
fn a_part_read_into_a_local_keeps_its_enum() {
    clean(&with_lead(
        "proc p() {\n  var look = lead.hat\n  look = .wide\n  lead.hat = look\n}\n",
    ));
}

#[test]
fn a_part_may_be_matched_on() {
    clean(&with_lead(
        "fn crowned() -> bool {\n  match lead.hat {\n    .bare => { return false }\n    .narrow => { return true }\n    .wide => { return true }\n  }\n  return false\n}\n",
    ));
}

#[test]
fn a_fn_may_read_a_part() {
    clean(&with_lead(
        "fn bare() -> bool {\n  return lead.hat == .bare\n}\n",
    ));
}

#[test]
fn a_fn_may_not_assign_a_part() {
    assert_eq!(
        of(
            &with_lead("fn f() -> bool {\n  lead.hat = .wide\n  return true\n}\n"),
            "D-FN-IMPURE"
        ),
        ["fn f writes field lead.hat at :3"]
    );
}

#[test]
fn a_frame_is_still_a_member_of_a_parted_sprite() {
    // Guard.
    clean(&with_lead(
        "actor Lead 32x32 sprite lead {\n  every frame { frame = lead.sing }\n}\n",
    ));
}

#[test]
fn a_sprite_without_parts_has_no_part_fields() {
    // Guard: `froggy.hat` is not a part, and `froggy.pending` names nothing
    // the checker types (it is not refused here: frames are untyped).
    assert_eq!(
        of(
            "sprite froggy 8x8 (rest)\nproc p() {\n  let n: u8 = froggy.pending\n}\n",
            "D-TYPE-MISMATCH"
        ),
        Vec::<String>::new()
    );
}

// ---- `pending` -------------------------------------------------------------

#[test]
fn pending_is_a_bool_to_wait_on() {
    clean(&with_lead(
        "scene Flair {\n  lead.hat = .wide\n  wait until !lead.pending\n}\n",
    ));
}

#[test]
fn pending_is_typed_bool() {
    assert_eq!(
        of(
            &with_lead("proc p() {\n  let n: u8 = lead.pending\n}\n"),
            "D-TYPE-MISMATCH"
        ),
        ["expected u8 in local n, found bool (lead.pending)"]
    );
}

#[test]
fn pending_is_read_only() {
    assert_eq!(
        all(&with_lead("proc p() {\n  lead.pending = false\n}\n")),
        ["D-BUILTIN-READONLY: lead.pending is read-only; the runtime sets it"]
    );
}

// ---- D-PART-NAME-TAKEN -----------------------------------------------------

#[test]
fn a_part_named_pending_is_refused() {
    assert_eq!(
        of(
            "sprite lead 8x8 (rest) part pending (a, b)\n",
            "D-PART-NAME-TAKEN"
        ),
        ["part pending of sprite lead has the name of its built-in pending"]
    );
}

#[test]
fn a_part_named_like_a_frame_is_refused() {
    assert_eq!(
        of(
            "sprite lead 8x8 (rest, sing) part sing (a, b)\n",
            "D-PART-NAME-TAKEN"
        ),
        ["part sing of sprite lead has the name of its frame sing"]
    );
}

#[test]
fn a_part_named_like_an_animation_is_refused() {
    assert_eq!(
        of(
            "sprite lead 8x8 (rest, sing) part bop (a, b) { bop: [rest, sing] }\n",
            "D-PART-NAME-TAKEN"
        ),
        ["part bop of sprite lead has the name of its animation bop"]
    );
}

#[test]
fn two_parts_of_one_name_are_refused() {
    assert_eq!(
        of(
            "sprite lead 8x8 (rest) part hat (a, b) part hat from \"h.png\" (c)\n",
            "D-PART-NAME-TAKEN"
        ),
        ["part hat of sprite lead has the name of its part hat"]
    );
}

#[test]
fn distinct_part_names_are_clean() {
    // Guard.
    clean(LEAD);
}

// ---- D-PART-TYPE-WRITTEN ---------------------------------------------------

#[test]
fn a_parts_enum_written_as_a_type_is_refused() {
    assert_eq!(
        of(
            &with_lead("var saved_hat: lead.Hat = .bare\n"),
            "D-PART-TYPE-WRITTEN"
        ),
        ["lead.Hat is the type of lead.hat, which edition 1 infers; a program does not write it"]
    );
}

#[test]
fn a_parts_enum_is_refused_after_as() {
    assert_eq!(
        of(
            &with_lead("proc p(n: u8) {\n  lead.hat = n as lead.Hat\n}\n"),
            "D-PART-TYPE-WRITTEN"
        )
        .len(),
        1
    );
}

#[test]
fn another_dotted_type_is_still_accepted() {
    // Guard: `tbl.Row`-style paths stay untyped, not refused.
    assert_eq!(
        of(&with_lead("var x: lead.Other = 0\n"), "D-PART-TYPE-WRITTEN"),
        Vec::<String>::new()
    );
}

// ---- W-PARTS-SHARED --------------------------------------------------------

const SHARED: &str = "W-PARTS-SHARED";
const SHARED_MSG: &str =
    "scene Stage can hold two actors showing sprite lead, which has parts: both show one look";

#[test]
fn two_kinds_showing_one_parted_sprite_in_a_scene_warn() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\nactor B 32x32 sprite lead { }\nscene Stage {\n  spawn A(pos: (0, 0))\n  spawn B(pos: (40, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

#[test]
fn a_pool_of_two_or_more_warns() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\npool band: A[4]\nscene Stage {\n  spawn A(pos: (0, 0)) in band\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

#[test]
fn a_pool_sized_by_a_let_warns() {
    let src = with_lead(
        "let N = 4\nactor A 32x32 sprite lead { }\npool band: A[N]\nscene Stage {\n  spawn A in band\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

#[test]
fn a_pool_of_one_is_clean() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\npool band: A[1]\nscene Stage {\n  spawn A in band\n}\n",
    );
    assert_eq!(of(&src, SHARED), Vec::<String>::new());
}

#[test]
fn a_single_kind_spawned_twice_is_clean() {
    // A single kind has one slot (03 ▸ Single kinds).
    let src = with_lead(
        "actor A 32x32 sprite lead { }\nscene Stage {\n  spawn A(pos: (0, 0))\n  spawn A(pos: (8, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), Vec::<String>::new());
}

#[test]
fn a_sprite_without_parts_never_warns() {
    let src = "sprite lead 32x32 (rest)\nactor A 32x32 sprite lead { }\nactor B 32x32 sprite lead { }\nscene Stage {\n  spawn A(pos: (0, 0))\n  spawn B(pos: (40, 0))\n}\n";
    assert_eq!(of(src, SHARED), Vec::<String>::new());
}

#[test]
fn kinds_held_by_different_scenes_are_clean() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\nactor B 32x32 sprite lead { }\nscene Stage {\n  spawn A(pos: (0, 0))\n}\nscene Flair {\n  spawn B(pos: (0, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), Vec::<String>::new());
}

#[test]
fn a_spawn_in_a_handler_counts() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\nactor B 32x32 sprite lead { }\nscene Stage {\n  on press a { spawn B(pos: (40, 0)) }\n  spawn A(pos: (0, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

#[test]
fn the_scenes_map_legend_counts() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\nactor B 32x32 sprite lead { }\nmap stage1 legend { '.': floor, 'a': floor spawn A } \"\"\"\n.a\n\"\"\"\nscene Stage {\n  map stage1\n  spawn B(pos: (40, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

#[test]
fn an_actor_held_by_the_scene_spawns_for_it() {
    let src = with_lead(
        "actor A 32x32 sprite lead {\n  spawn B(pos: (40, 0))\n}\nactor B 32x32 sprite lead { }\nscene Stage {\n  spawn A(pos: (0, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

#[test]
fn one_warning_per_scene_and_sprite() {
    let src = with_lead(
        "actor A 32x32 sprite lead { }\nactor B 32x32 sprite lead { }\nactor C 32x32 sprite lead { }\nscene Stage {\n  spawn A(pos: (0, 0))\n  spawn B(pos: (40, 0))\n  spawn C(pos: (80, 0))\n}\n",
    );
    assert_eq!(of(&src, SHARED), [SHARED_MSG]);
}

// ---- the seamless fade -----------------------------------------------------

#[test]
fn a_seamless_faded_goto_checks_clean() {
    clean(
        "scene Stage {\n  on press select { goto Options seamless fade 4 }\n}\nscene Options {\n  wait until !loading\n  goto Stage seamless fade 4\n}\n",
    );
}

#[test]
fn a_faded_goto_to_an_unknown_scene_is_unknown() {
    // Guard: the target resolves as before.
    assert_eq!(
        of(
            "proc p() {\n  goto Nowhere seamless fade 4\n}\n",
            "D-UNKNOWN-NAME"
        )
        .len(),
        1
    );
}
