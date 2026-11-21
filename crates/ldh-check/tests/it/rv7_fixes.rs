//! The fixes of the review of 50ef93d and 25a2b2a beyond its probes
//! (rv7_probes.rs): each rule's neighbors, and the correct programs a
//! changed rule must leave clean.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .into_iter()
        .collect::<Vec<_>>()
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

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = names(src);
    assert!(
        !got.iter().any(|d| d.starts_with(code)),
        "want no {code}, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn remedy(src: &str, code: &str) -> String {
    diags(src)
        .into_iter()
        .find(|d| d.code.name() == code)
        .unwrap_or_else(|| panic!("want {code}\n{src}"))
        .remedy
        .unwrap_or_default()
}

// ---- H1: W-PARTS-SHARED follows what a call resolves to --------------------

const BAND: &str = "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead { }\npool band: Singer[2]\nproc fill() {\n  spawn Singer in band\n}\n";

#[test]
fn a_test_named_like_its_scene_does_not_hide_the_scenes_calls() {
    has(
        &format!(
            "{BAND}scene Stage {{\n  fill()\n  wait 1\n}}\ntest Stage \"sings\" in Stage {{\n  wait 1\n}}\n"
        ),
        "W-PARTS-SHARED",
    );
}

#[test]
fn a_test_named_like_a_scene_does_not_lend_the_scene_its_calls() {
    lacks(
        &format!(
            "{BAND}scene Stage {{\n  wait 1\n}}\ntest Stage \"sings\" in Stage {{\n  fill()\n  wait 1\n}}\n"
        ),
        "W-PARTS-SHARED",
    );
}

#[test]
fn a_param_named_like_a_spawning_proc_does_not_make_the_caller_hold_its_kind() {
    lacks(
        &format!(
            "{BAND}proc step(inout fill: ring<u8, 4>) {{\n  fill.push(1)\n}}\nscene Stage {{\n  var r: ring<u8, 4> = []\n  step(&r)\n  wait 1\n}}\n"
        ),
        "W-PARTS-SHARED",
    );
}

// Correct programs the narrowed rule must still warn on.

#[test]
fn a_spawning_proc_called_in_a_handler_still_counts() {
    has(
        &format!("{BAND}scene Stage {{\n  on a {{\n    fill()\n  }}\n  wait 1\n}}\n"),
        "W-PARTS-SHARED",
    );
}

#[test]
fn a_spawning_proc_called_beside_a_local_ring_still_counts() {
    has(
        &format!(
            "{BAND}scene Stage {{\n  var r: ring<u8, 4> = []\n  r.push(1)\n  fill()\n  wait 1\n}}\n"
        ),
        "W-PARTS-SHARED",
    );
}

#[test]
fn a_spawning_task_awaited_inside_an_if_still_counts() {
    has(
        &format!(
            "{BAND}task open() {{\n  fill()\n  wait 1\n}}\nscene Stage {{\n  if ticks > 3 {{\n    await open()\n  }}\n  wait 1\n}}\n"
        ),
        "W-PARTS-SHARED",
    );
}

// ---- H2: a sprite's frame or animation is that, whatever its name ---------

#[test]
fn an_animation_named_pending_on_a_sprite_without_parts_is_an_animation() {
    clean(
        "sprite flag 8x8 (up, down) {\n  pending: [up, down] every 8\n}\nactor Pole 8x8 sprite flag { }\nscene Main {\n  let p = spawn Pole else { return }\n  p.anim = flag.pending\n  wait 1\n}\n",
    );
}

#[test]
fn a_part_beside_a_frame_named_like_its_enum_is_still_a_part() {
    clean(
        "sprite lead 16x16 (Hat, rest) part hat (bare, wide)\nscene Main {\n  lead.hat = .wide\n  wait 1\n}\n",
    );
}

#[test]
fn pending_on_a_sprite_without_parts_or_such_a_frame_is_still_unknown() {
    has(
        "sprite flag 8x8 (waving)\nactor Pole 8x8 sprite flag {\n  frame = flag.pending\n  wait 1\n}\nscene Main {\n  spawn Pole\n  wait 1\n}\n",
        "D-UNKNOWN-NAME",
    );
}

#[test]
fn a_parts_enum_written_as_a_value_is_type_as_value() {
    // It was D-PART-TYPE-WRITTEN, retired by rulings ▸ Thirty-ninth round 3
    // (open question 96, option b): a part's enum is a type like any enum,
    // and a type is no value, so its name alone where a value stands was
    // D-UNKNOWN-NAME (review rv9, F3), and is D-TYPE-AS-VALUE since rulings
    // ▸ Forty-second round 1 (question 126).
    let actor = |value: &str| {
        format!(
            "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead {{\n  frame = {value}\n  wait 1\n}}\nscene Main {{\n  spawn Singer\n  wait 1\n}}\n"
        )
    };
    has(&actor("lead.Hat"), "D-TYPE-AS-VALUE");
    assert!(
        names(&actor("lead.rest")).is_empty(),
        "{:?}",
        names(&actor("lead.rest"))
    );
}

// ---- M1: every integer literal's speed is counted -------------------------

// A `speed` is a variable font's: in the game font it is
// D-SPEED-FIXED-FONT (08 Revision 1140), so each text names a variable one.

#[test]
fn a_hex_speed_in_range_is_clean() {
    clean(
        "font f variable\nscene Title {\n  text \"hi\" at (1, 2) font f speed 0x10\n  wait 1\n}\n",
    );
}

#[test]
fn a_binary_speed_in_range_is_clean() {
    clean(
        "font f variable\nscene Title {\n  text \"hi\" at (1, 2) font f speed 0b1\n  wait 1\n}\n",
    );
}

#[test]
fn a_hex_speed_of_255_is_clean() {
    clean(
        "font f variable\nscene Title {\n  text \"hi\" at (1, 2) font f speed 0xff\n  wait 1\n}\n",
    );
}

// ---- M2: D-BUILTIN-READONLY's remedy fits every built-in ------------------

#[test]
fn writing_ticks_through_inout_is_not_told_to_negate_it() {
    let r = remedy(
        "proc bump(inout n: u16) {\n  n += 1\n}\nscene Main {\n  bump(&ticks)\n  wait 1\n}\n",
        "D-BUILTIN-READONLY",
    );
    assert!(!r.contains('!'), "{r}");
}

#[test]
fn the_readonly_remedy_names_the_place_to_read() {
    let r = remedy(
        "sprite lead 16x16 (rest) part hat (bare, wide)\nscene Main {\n  lead.pending = false\n  wait 1\n}\n",
        "D-BUILTIN-READONLY",
    );
    assert!(r.contains("lead.pending"), "{r}");
}

// ---- L1: D-MEMBER-TWICE in a union and a record ----------------------------

#[test]
fn a_record_field_named_twice_is_refused() {
    has(
        "record P { x: u8, y: u8, x: u8 }\nscene Main {\n  wait 1\n}\n",
        "D-MEMBER-TWICE x is named twice in record P",
    );
}

#[test]
fn a_union_variant_named_twice_names_the_union() {
    has(
        "union U { A, B(n: u8), A }\nscene Main {\n  wait 1\n}\n",
        "D-MEMBER-TWICE A is named twice in union U",
    );
}

#[test]
fn a_variant_named_like_a_variant_of_another_union_is_clean() {
    clean("union U { A, B(n: u8) }\nunion V { A, C }\nscene Main {\n  wait 1\n}\n");
}

#[test]
fn a_field_named_like_a_field_of_another_record_is_clean() {
    clean("record P { x: u8, y: u8 }\nrecord Q { x: u8 }\nscene Main {\n  wait 1\n}\n");
}

#[test]
fn two_variants_whose_payloads_share_a_field_name_are_clean() {
    clean("union U { A(n: u8), B(n: u8) }\nscene Main {\n  wait 1\n}\n");
}

// ---- L2: a variant's payload is checked against its fields -----------------

// `Dir` is the built-in: a program's own is refused (question 181).
const ACT: &str = "union Act { Idle, Move(by: i8), Go(dir: Dir) }\n// Dir is built in\n";

#[test]
fn an_implicit_variant_payload_of_the_wrong_kind_is_a_mismatch() {
    has(
        &format!("{ACT}scene Main {{\n  var a: Act = .Move(by: true)\n  wait 1\n}}\n"),
        "D-TYPE-MISMATCH expected i8 in argument by of Act.Move, found bool",
    );
}

#[test]
fn a_variant_payload_label_naming_no_field_is_unknown() {
    has(
        &format!("{ACT}scene Main {{\n  var a: Act = Act.Move(x: 1)\n  wait 1\n}}\n"),
        "D-UNKNOWN-NAME",
    );
}

#[test]
fn a_variant_payload_missing_its_field_is_a_count_error() {
    has(
        &format!("{ACT}scene Main {{\n  var a: Act = Act.Move()\n  wait 1\n}}\n"),
        "D-ARG-COUNT",
    );
}

#[test]
fn well_typed_variant_payloads_are_clean() {
    clean(&format!(
        "{ACT}scene Main {{\n  var a: Act = Act.Move(by: 3)\n  a = .Move(by: -1)\n  a = Act.Go(dir: .up)\n  a = .Go(dir: Dir.down)\n  let n: i8 = 2\n  a = .Move(by: n)\n  a = .Idle\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_variant_payload_passed_by_position_is_clean() {
    clean(&format!(
        "{ACT}scene Main {{\n  var a: Act = Act.Move(3)\n  a = .Go(.down)\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_variant_field_with_a_default_may_be_left_out() {
    clean(
        "union Act { Heal(target: u8, amount: u8 = 1), Run }\nscene Main {\n  var a: Act = .Heal(target: 2)\n  a = Act.Heal(3)\n  wait 1\n}\n",
    );
}

#[test]
fn a_record_payload_of_its_own_type_is_clean() {
    clean(
        "record Point { x: u8, y: u8 }\nunion Act { Hit(at: Point), Run }\nscene Main {\n  var a: Act = Act.Hit(at: Point(x: 1, y: 2))\n  let p: Point = Point(x: 3, y: 4)\n  a = .Hit(at: p)\n  wait 1\n}\n",
    );
}

#[test]
fn a_record_payload_of_another_record_is_a_mismatch() {
    has(
        "record Point { x: u8, y: u8 }\nrecord Size { w: u8 }\nunion Act { Hit(at: Point), Run }\nscene Main {\n  var a: Act = Act.Hit(at: Size(w: 1))\n  wait 1\n}\n",
        "D-TYPE-MISMATCH expected Point in argument at of Act.Hit, found Size",
    );
}

// ---- L4: an array length mismatch is not told to convert ------------------

#[test]
fn an_array_length_mismatch_is_not_told_to_use_as() {
    let r = remedy(
        "var a: u8[4] = [for i in 0..4: 0]\nvar b: u8[3] = a\n",
        "D-TYPE-MISMATCH",
    );
    assert!(!r.contains("(as)"), "{r}");
    assert!(r.contains("length"), "{r}");
}

#[test]
fn a_nested_array_length_mismatch_is_not_told_to_use_as() {
    let r = remedy(
        "var a: u8[2][3] = [for i in 0..2: [for j in 0..3: 0]]\nvar b: u8[2][4] = a\n",
        "D-TYPE-MISMATCH",
    );
    assert!(!r.contains("(as)"), "{r}");
}

#[test]
fn a_mismatch_of_another_kind_keeps_the_conversion_remedy() {
    let r = remedy(
        "var b: u8 = 0\nvar c: bool = false\nscene Main {\n  b = c\n  wait 1\n}\n",
        "D-TYPE-MISMATCH",
    );
    // The conversion is printed (diagnostics audit ▸ Part 1, leaf `KBAUT9`).
    assert_eq!(r, "write c as u8, or change the declaration");
}
