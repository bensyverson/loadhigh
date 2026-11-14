//! The declaration-level checks, lifted out of the walk into a CST
//! post-pass (question 428 (c); design part 12 ▸ Where the checks no judge
//! owns live, Revision 72): D-SRAM-SIZE, D-UNKNOWN-TARGET,
//! D-INOUT-IN-TASK, D-PROTOCOL-FIELD-MISSING, D-PART-NAME-TAKEN,
//! D-TABLE-PAYLOAD-UNION, D-RNG-SEED-ZERO, and the declaration side of
//! D-MEMBER-TWICE and D-SHADOWS-BUILTIN. Each is still reported, once,
//! with its item, and the walk itself no longer gives it. What the move
//! could newly reach: a report in an item refused for its name (the walk
//! never read one), a report beside another error, and a protocol only
//! another file's `use` brings.

use ldh_diag::Diagnostic;

fn parses(srcs: &[&str]) -> Vec<ldh_syntax::Parse> {
    srcs.iter()
        .enumerate()
        .map(|(i, s)| {
            let p = ldh_syntax::check(&format!("f{i}.ldh"), s);
            assert!(p.errors().is_empty(), "{:?}", p.errors());
            p
        })
        .collect()
}

fn shown(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}: {} [{}]",
                d.code.name(),
                d.message,
                d.item.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// `src` gives `code` exactly once, with message `message` in item
/// `item`, and the walk alone gives no `code`.
fn moved(src: &str, code: &str, message: &str, item: &str) {
    let ps = parses(&[src]);
    let ds = ldh_check::check(&ps).diagnostics;
    let got: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == code).collect();
    assert_eq!(got.len(), 1, "{code}: {:?}", shown(&ds));
    assert_eq!(got[0].message, message, "{:?}", shown(&ds));
    assert_eq!(got[0].item.as_deref(), Some(item), "{:?}", shown(&ds));
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&ps);
    assert!(
        !walk.iter().any(|d| d.code.name() == code),
        "the walk still gives {code}: {:?}",
        shown(&walk)
    );
}

#[test]
fn sram_size_is_the_post_passs() {
    moved(
        "game G {\n  sram: 3000\n}\n",
        "D-SRAM-SIZE",
        "sram: 3000 is no size a dmg cartridge offers",
        "game G",
    );
}

#[test]
fn unknown_target_is_the_post_passs() {
    let ps = parses(&["game G {\n  target: nes\n}\n"]);
    let ds = ldh_check::check(&ps).diagnostics;
    let n = ds
        .iter()
        .filter(|d| d.code.name() == "D-UNKNOWN-TARGET")
        .count();
    assert_eq!(n, 1, "{:?}", shown(&ds));
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&ps);
    assert!(
        !walk.iter().any(|d| d.code.name() == "D-UNKNOWN-TARGET"),
        "{:?}",
        shown(&walk)
    );
}

#[test]
fn inout_in_task_is_the_post_passs() {
    moved(
        "task t(inout n: u8) {\n  wait 1\n}\n",
        "D-INOUT-IN-TASK",
        "task t takes inout n: u8; a task would hold the caller's address across a wait",
        "task t",
    );
}

#[test]
fn protocol_field_missing_is_the_post_passs() {
    moved(
        "protocol Hp { hp: u8 }\nactor K: Hp 8x8 {\n  wait 1\n}\n",
        "D-PROTOCOL-FIELD-MISSING",
        "actor K conforms to Hp but has no field hp: u8",
        "actor K",
    );
}

/// A record, a union, an array and a std module's record, each over 16
/// bytes (question 428 (c), leaf `n3OK3g`).
#[test]
fn task_copies_arg_is_the_post_passs() {
    let path = "record Path { a: v2, b: v2, c: v2 }\n";
    for (src, message) in [
        (
            format!("{path}task t(p: Path) {{\n  wait 1\n}}\n"),
            "task t copies p: Path, 18 bytes, at each call",
        ),
        (
            "union Shot { Big(a: v2, b: v2, c: v2), No }\ntask t(s: Shot) {\n  wait 1\n}\n"
                .to_owned(),
            "task t copies s: Shot, 19 bytes, at each call",
        ),
        (
            "task t(row: u8[17]) {\n  wait 1\n}\n".to_owned(),
            "task t copies row: u8[17], 17 bytes, at each call",
        ),
        (
            "use std.platformer\ntask t(k: platformer.Body) {\n  wait 1\n}\n".to_owned(),
            "task t copies k: platformer.Body, 20 bytes, at each call",
        ),
    ] {
        moved(&src, "W-TASK-COPIES-ARG", message, "task t");
    }
}

/// An `inout` parameter is D-INOUT-IN-TASK alone; a proc copies nothing.
#[test]
fn task_copies_arg_reads_only_a_tasks_value_parameters() {
    let path = "record Path { a: v2, b: v2, c: v2 }\n";
    let src = format!("{path}task t(inout p: Path) {{\n  wait 1\n}}\nproc q(p: Path) {{\n}}\n");
    let ps = parses(&[&src]);
    let ds = ldh_check::check(&ps).diagnostics;
    assert!(
        !ds.iter().any(|d| d.code.name() == "W-TASK-COPIES-ARG"),
        "{:?}",
        shown(&ds)
    );
}

#[test]
fn a_protocol_another_files_use_brings_is_judged_as_before() {
    // The protocol is the program's own, so every file sees it.
    let ps = parses(&[
        "protocol Hp { hp: u8 }\n",
        "actor K: Hp 8x8 {\n  wait 1\n}\n",
    ]);
    let ds = ldh_check::check(&ps).diagnostics;
    let n = ds
        .iter()
        .filter(|d| d.code.name() == "D-PROTOCOL-FIELD-MISSING")
        .count();
    assert_eq!(n, 1, "{:?}", shown(&ds));
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&ps);
    assert!(walk.is_empty(), "{:?}", shown(&walk));
}

#[test]
fn part_name_taken_is_the_post_passs() {
    moved(
        "sprite lead 16x16 (rest, pending) part hat (bare, wide)\n",
        "D-PART-NAME-TAKEN",
        "frame pending of sprite lead has the name of its built-in pending, which a sprite with parts has",
        "sprite lead",
    );
}

#[test]
fn table_payload_union_is_the_post_passs() {
    moved(
        "union Act { Idle, Move(by: i8) }\nrecord R { a: Act }\ntable rows: R (a) { ONE: .Idle }\n",
        "D-TABLE-PAYLOAD-UNION",
        "column a of table rows is Act, a union with a payload, which a table may not hold",
        "table rows",
    );
}

#[test]
fn rng_seed_zero_is_the_post_passs() {
    moved(
        "rng dice seeded 0\n",
        "D-RNG-SEED-ZERO",
        "rng dice seeded 0 never changes: a stream at state 0 stays at 0",
        "rng dice",
    );
}

#[test]
fn a_tests_seed_zero_is_the_post_passs() {
    let ps = parses(&["test T \"t\" {\n  seed 0\n  tick 1\n}\n"]);
    let ds = ldh_check::check(&ps).diagnostics;
    let n = ds
        .iter()
        .filter(|d| d.code.name() == "D-RNG-SEED-ZERO")
        .count();
    assert_eq!(n, 1, "{:?}", shown(&ds));
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&ps);
    assert!(
        !walk.iter().any(|d| d.code.name() == "D-RNG-SEED-ZERO"),
        "{:?}",
        shown(&walk)
    );
}

#[test]
fn a_record_field_twice_is_the_post_passs() {
    moved(
        "record P { x: u8, y: u8, x: u8 }\n",
        "D-MEMBER-TWICE",
        "x is named twice in record P",
        "record P",
    );
}

#[test]
fn a_parameter_twice_is_the_post_passs() {
    moved(
        "proc p(n: u8, n: u8) {\n}\n",
        "D-MEMBER-TWICE",
        "n is named twice in the parameters of proc p",
        "proc p",
    );
}

#[test]
fn a_scene_field_twice_is_the_post_passs() {
    moved(
        "scene Main {\n  s: u8 = 0\n  s: u8 = 0\n}\n",
        "D-MEMBER-TWICE",
        "s is named twice in scene Main",
        "scene Main",
    );
}

#[test]
fn a_top_level_var_shadowing_a_built_in_is_the_post_passs() {
    moved(
        "var ticks: u8 = 0\n",
        "D-SHADOWS-BUILTIN",
        "var ticks shadows the built-in ticks",
        "var ticks",
    );
}

#[test]
fn an_actor_field_shadowing_its_own_built_in_is_the_post_passs() {
    moved(
        "actor K 8x8 {\n  pos: v2 = (0, 0)\n}\n",
        "D-SHADOWS-BUILTIN",
        "field pos shadows the built-in pos",
        "actor K",
    );
}

#[test]
fn an_item_refused_for_its_name_is_not_judged_again() {
    // The second `p` is D-MEMBER-TWICE at its name (declared_twice.rs);
    // its parameters are never read, as the walk never read them.
    let ps = parses(&["proc p(n: u8) {\n}\nproc p(k: u8, k: u8) {\n}\n"]);
    let ds = ldh_check::check(&ps).diagnostics;
    assert!(
        !ds.iter()
            .any(|d| d.message.contains("parameters of proc p")),
        "{:?}",
        shown(&ds)
    );
}

#[test]
fn a_moved_check_is_reported_beside_another_error() {
    let src = "proc other() {\n  let x: u8 = true\n}\nrecord P { x: u8, y: u8, x: u8 }\n";
    let ps = parses(&[src]);
    let ds = ldh_check::check(&ps).diagnostics;
    let n = ds
        .iter()
        .filter(|d| d.code.name() == "D-MEMBER-TWICE")
        .count();
    assert_eq!(n, 1, "{:?}", shown(&ds));
    assert!(
        ds.iter().any(|d| d.code.name() == "D-TYPE-MISMATCH"),
        "{:?}",
        shown(&ds)
    );
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&ps);
    assert!(
        !walk.iter().any(|d| d.code.name() == "D-MEMBER-TWICE"),
        "{:?}",
        shown(&walk)
    );
}
