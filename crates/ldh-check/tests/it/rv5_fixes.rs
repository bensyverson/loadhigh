//! Leaf JYAUtz: the checks left after sprite parts and the seamless fade,
//! each case beside the one that must stay clean.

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

fn clean(src: &str) {
    let ds = codes(src);
    assert!(ds.is_empty(), "{ds:?}");
}

/// The one message of `code`, asserting there is exactly one.
fn only(src: &str, code: &str) -> String {
    let ds = codes(src);
    let hits: Vec<&String> = ds.iter().filter(|d| d.starts_with(code)).collect();
    assert_eq!(hits.len(), 1, "{ds:?}");
    hits[0].clone()
}

// ---- item (2): W-PARTS-SHARED through the procs a scene calls -------------

const BAND: &str = "sprite lead 16x16 (rest) part hat (bare, wide)\nactor Singer 16x16 sprite lead { }\npool band: Singer[2]\n";

#[test]
fn a_spawn_in_a_proc_the_scene_calls_counts() {
    let src =
        format!("{BAND}proc fill() {{\n  spawn Singer in band\n}}\nscene Stage {{\n  fill()\n}}\n");
    assert!(has(&src, "W-PARTS-SHARED"), "{:?}", codes(&src));
}

#[test]
fn a_spawn_two_calls_away_counts() {
    let src = format!(
        "{BAND}proc fill() {{\n  spawn Singer in band\n}}\ntask open() {{\n  fill()\n  wait 1\n}}\nscene Stage {{\n  await open()\n}}\n"
    );
    assert!(has(&src, "W-PARTS-SHARED"), "{:?}", codes(&src));
}

#[test]
fn a_spawn_in_a_proc_a_held_actor_calls_counts() {
    let src = format!(
        "{BAND}proc fill() {{\n  spawn Singer in band\n}}\nactor Boss 8x8 {{\n  fill()\n}}\nscene Stage {{\n  spawn Boss\n}}\n"
    );
    assert!(has(&src, "W-PARTS-SHARED"), "{:?}", codes(&src));
}

#[test]
fn a_spawn_in_a_proc_the_scene_never_calls_does_not_count() {
    let src = format!("{BAND}proc fill() {{\n  spawn Singer in band\n}}\nscene Stage {{ }}\n");
    assert!(!has(&src, "W-PARTS-SHARED"), "{:?}", codes(&src));
}

// ---- F2: parts whose enum names are equal ---------------------------------

#[test]
fn parts_whose_enums_share_a_name_are_refused_at_the_later_part() {
    let src =
        "sprite lead 16x16 (rest) part Hat (bare, wide) part hat from \"h.png\" (tall, short)\n";
    let m = only(src, "D-PART-NAME-TAKEN");
    assert!(m.contains("part hat of sprite lead"), "{m}");
    assert!(m.contains("lead.Hat"), "{m}");
}

#[test]
fn parts_whose_enums_differ_are_clean() {
    clean(
        "sprite lead 16x16 (rest) part hat (bare, wide) part hats from \"h.png\" (tall, short)\nproc p() {\n  lead.hats = .tall\n  lead.hat = .wide\n}\n",
    );
}

// ---- F3: count ranges ------------------------------------------------------

#[test]
fn a_seamless_fade_too_large_for_any_integer_is_out_of_range() {
    let src = "scene A {\n  goto B seamless fade 99999999999999999999999\n}\nscene B { }\n";
    assert!(has(src, "D-COUNT-RANGE"), "{:?}", codes(src));
}

#[test]
fn a_seamless_fade_of_one_and_of_255_is_clean() {
    clean("scene A {\n  goto B seamless fade 1\n}\nscene B {\n  goto A seamless fade 255\n}\n");
}

#[test]
fn a_seamless_fade_names_its_form_and_range() {
    let src = "scene A {\n  goto B seamless fade 0\n}\nscene B { }\n";
    let m = only(src, "D-COUNT-RANGE");
    assert!(m.contains("seamless fade 0"), "{m}");
    assert!(m.contains("1 to 255"), "{m}");
}

#[test]
fn a_speed_of_zero_or_over_255_is_out_of_range() {
    for n in ["0", "256"] {
        let src = format!("scene A {{\n  await say \"hi\" speed {n}\n}}\n");
        assert!(has(&src, "D-COUNT-RANGE"), "{n}: {:?}", codes(&src));
    }
}

#[test]
fn a_speed_of_one_255_or_max_is_clean() {
    for n in ["1", "255", "max"] {
        clean(&format!("scene A {{\n  await say \"hi\" speed {n}\n}}\n"));
    }
}

#[test]
fn an_animtiles_rate_of_zero_or_over_255_is_out_of_range() {
    for n in ["0", "256"] {
        let src = format!("tiles t (torch, torch2)\nanimtiles flame (torch, torch2) every {n}\n");
        assert!(has(&src, "D-COUNT-RANGE"), "{n}: {:?}", codes(&src));
    }
}

#[test]
fn an_animtiles_rate_of_one_or_255_is_clean() {
    for n in ["1", "255"] {
        let src = format!("tiles t (torch, torch2)\nanimtiles flame (torch, torch2) every {n}\n");
        assert!(!has(&src, "D-COUNT-RANGE"), "{n}: {:?}", codes(&src));
    }
}

// ---- F4: read-only places passed inout -------------------------------------

#[test]
fn ticks_passed_inout_is_read_only() {
    let src = "proc q(inout n: u32) { }\nproc p() {\n  q(&ticks)\n}\n";
    assert!(has(src, "D-BUILTIN-READONLY"), "{:?}", codes(src));
}

#[test]
fn a_top_level_let_passed_inout_is_a_let_reassigned() {
    let src = "let K: u8 = 3\nproc q(inout n: u8) { }\nproc p() {\n  q(&K)\n}\n";
    assert!(has(src, "D-LET-REASSIGNED"), "{:?}", codes(src));
}

#[test]
fn a_local_let_passed_inout_is_a_let_reassigned() {
    let src = "proc q(inout n: u8) { }\nproc p() {\n  let k: u8 = 3\n  q(&k)\n}\n";
    assert!(has(src, "D-LET-REASSIGNED"), "{:?}", codes(src));
}

#[test]
fn a_table_row_passed_inout_is_a_rom_write() {
    let src = "record S { hp: u8 = 0 }\ntable kinds: S (hp) {\n  SLIME: 12\n}\nproc q(inout n: u8) { }\nproc f() {\n  q(&kinds.SLIME.hp)\n}\n";
    assert!(has(src, "D-ROM-WRITE"), "{:?}", codes(src));
}

#[test]
fn a_var_and_a_part_passed_inout_are_clean() {
    clean(
        "var v: u8 = 0\nproc q(inout n: u8) { }\nproc p() {\n  var w: u8 = 1\n  q(&v)\n  q(&w)\n}\n",
    );
}

// ---- F5 and items (3) to (6) -----------------------------------------------

#[test]
fn pending_read_on_a_sprite_without_parts_is_unknown() {
    let src = "sprite lead 16x16 (rest, sing)\nscene A {\n  wait until !lead.pending\n}\n";
    let m = only(src, "D-UNKNOWN-NAME");
    assert!(m.contains("lead.pending"), "{m}");
}

#[test]
fn pending_on_a_sprite_without_parts_is_refused_once() {
    let src = "sprite lead 16x16 (rest, sing)\nproc p() {\n  lead.pending = true\n}\n";
    let m = only(src, "D-UNKNOWN-NAME");
    assert!(m.contains("lead.pending"), "{m}");
}

#[test]
fn pending_read_on_a_parted_sprite_is_clean() {
    clean(
        "sprite lead 16x16 (rest, sing) part hat (bare, wide)\nscene A {\n  wait until !lead.pending\n}\n",
    );
}

#[test]
fn a_write_to_ticks_is_read_only() {
    let src = "proc p() {\n  ticks = 0\n}\n";
    let m = only(src, "D-BUILTIN-READONLY");
    assert!(m.contains("ticks is read-only"), "{m}");
}

#[test]
fn a_read_of_ticks_is_clean() {
    clean("var t: u32 = 0\nproc p() {\n  t = ticks\n}\n");
}

const WELL: &str = "tiles t (empty)\nmap well cell 8 ram double legend { '.': empty } \"\"\"\n..\n\"\"\"\nscene Play {\n  map well\n";

#[test]
fn a_write_to_a_double_maps_pending_is_read_only() {
    let src = format!("{WELL}  well.pending = false\n}}\n");
    let m = only(&src, "D-BUILTIN-READONLY");
    assert!(m.contains("well.pending is read-only"), "{m}");
}

#[test]
fn a_double_maps_pending_read_is_clean() {
    let src = format!("{WELL}  wait until !well.pending\n}}\n");
    assert!(!has(&src, "D-BUILTIN-READONLY"), "{:?}", codes(&src));
}

#[test]
fn a_variant_named_twice_in_one_part_is_refused() {
    let src = "sprite lead 16x16 (rest) part hat (bare, wide, bare)\n";
    let m = only(src, "D-MEMBER-TWICE");
    assert!(
        m.contains("bare is named twice in part hat of sprite lead"),
        "{m}"
    );
}

#[test]
fn a_member_named_twice_in_an_enum_is_refused() {
    let src = "enum Heading { up, down, up }\n";
    let m = only(src, "D-MEMBER-TWICE");
    assert!(m.contains("up is named twice in enum Heading"), "{m}");
}

#[test]
fn variants_shared_by_two_parts_and_members_of_two_enums_are_clean() {
    clean(
        "enum Heading { up, down }\nenum Way { up, down }\nsprite lead 16x16 (rest) part hat (bare, wide) part shoe from \"s.png\" (bare, wide)\n",
    );
}

#[test]
fn a_parts_enum_written_qualified_in_an_expression_is_accepted() {
    // It was D-PART-TYPE-WRITTEN until rulings ▸ Thirty-ninth round 3 (open
    // question 96, option b); thirty_ninth_round.rs shows it is typed.
    clean(
        "sprite lead 16x16 (rest) part hat (bare, narrow)\nproc p() {\n  lead.hat = lead.Hat.narrow\n}\n",
    );
}

#[test]
fn a_part_named_with_a_capital_read_as_a_field_is_clean() {
    clean(
        "sprite lead 16x16 (rest) part Hat (bare, narrow)\nproc p() {\n  lead.Hat = .narrow\n}\n",
    );
}
