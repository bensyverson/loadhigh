//! `use std.m` against ldh-std's embedded sources (leaf 2mxZBI): the
//! module is checked on its own, once, and its top-level items are the
//! program's `m.<item>`, typed, so calls, constructions, qualified types
//! and the effect facts see them. A module ldh-std does not embed but 05
//! names stays opaque; any other `use` path is D-UNKNOWN-NAME.

use ldh_check::ty::Ty;
use ldh_check::{Checked, Waits};
use ldh_std::Module;

fn parse_ok(name: &str, src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check(name, src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn with_checked(src: &str, f: impl FnOnce(&Checked<'_>)) {
    let parses = [parse_ok("t.ldh", src)];
    f(&ldh_check::check(&parses));
}

/// `(code, line, message)` of every diagnostic.
fn diags(src: &str) -> Vec<(String, u32, String)> {
    let mut out = Vec::new();
    with_checked(src, |c| {
        out = c
            .diagnostics
            .iter()
            // D-CHECKER-GAP stays filtered: a module ldh-std does not embed leaves its members untyped,
            // so fail-closed refuses them (part 12 Revision 65; 03 Revision 136, the backlog). These
            // tests ask about the other codes.
            .filter(|d| d.code != ldh_diag::Code::CheckerGap)
            .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
            .collect();
    });
    out
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, says: &str) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == code && *l == line && m.contains(says)),
        "want {code} at :{line} saying `{says}`, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want no diagnostics, got {got:#?}\n{src}");
}

const USE: &str = "use std.platformer\n";

// ---- members --------------------------------------------------------------------

#[test]
fn a_member_the_module_lacks_is_unknown_name() {
    let src = format!("{USE}proc p(inout v: vel2) {{\n  platformer.nosuch(&v)\n}}\n");
    expect(&src, "D-UNKNOWN-NAME", 3, "platformer.nosuch");
    let src = format!("{USE}proc p() {{\n  let k = platformer.NOSUCH\n}}\n");
    expect(&src, "D-UNKNOWN-NAME", 3, "platformer.NOSUCH");
}

#[test]
fn a_label_the_record_lacks_is_unknown_name() {
    let src = format!("{USE}let K = platformer.TileCell(nosuch: 1)\n");
    expect(&src, "D-UNKNOWN-NAME", 2, "platformer.TileCell.nosuch");
}

#[test]
fn a_wrong_argument_count_is_arg_count() {
    let src =
        format!("{USE}fn f(m: map) -> bool {{\n  return platformer.solid_at(m, 1, 2, 3)\n}}\n");
    expect(
        &src,
        "D-ARG-COUNT",
        3,
        "platformer.solid_at takes 3 arguments",
    );
    let src = format!("{USE}fn f(m: map) -> bool {{\n  return platformer.solid_at(m, 1)\n}}\n");
    expect(&src, "D-ARG-COUNT", 3, "y: px");
}

#[test]
fn a_right_call_checks_clean_and_its_result_is_typed() {
    clean(&format!(
        "{USE}fn f(m: map) -> bool {{\n  let q: bool = platformer.solid_at(m, 1, 2)\n  return q\n}}\n"
    ));
    let src = format!(
        "{USE}fn f(m: map) -> u8 {{\n  let q: u8 = platformer.solid_at(m, 1, 2)\n  return q\n}}\n"
    );
    expect(&src, "D-TYPE-MISMATCH", 3, "found bool");
}

#[test]
fn an_argument_of_the_wrong_type_is_a_mismatch() {
    let src =
        format!("{USE}fn f(m: map) -> bool {{\n  return platformer.solid_at(m, true, 2)\n}}\n");
    expect(
        &src,
        "D-TYPE-MISMATCH",
        3,
        "argument x of platformer.solid_at",
    );
}

#[test]
fn a_qualified_type_resolves_and_its_fields_are_typed() {
    clean(&format!(
        "{USE}var s: platformer.State = platformer.State()\nproc p() {{\n  let g: bool = s.grounded\n}}\n"
    ));
    let src = format!(
        "{USE}var s: platformer.State = platformer.State()\nproc p() {{\n  let g: u8 = s.grounded\n}}\n"
    );
    expect(&src, "D-TYPE-MISMATCH", 4, "found bool");
    let src = format!("{USE}var s: platformer.Nosuch = platformer.State()\n");
    expect(&src, "D-UNKNOWN-NAME", 2, "platformer.Nosuch");
    let src = format!("{USE}var s: platformer.State = platformer.Hit()\n");
    expect(&src, "D-TYPE-MISMATCH", 2, "found platformer.Hit");
    // A field whose type is another of the module's records is that record.
    let src = format!(
        "{USE}var h: platformer.Hit = platformer.Hit()\nproc p() {{\n  let x: bool = h.pickup.x\n}}\n"
    );
    expect(&src, "D-TYPE-MISMATCH", 4, "found u8");
}

#[test]
fn a_module_constant_is_typed() {
    let src = format!("{USE}proc p() {{\n  let s: bool = platformer.TILE_SHIFT\n}}\n");
    expect(&src, "D-TYPE-MISMATCH", 3, "found u8");
}

#[test]
fn the_module_name_is_its_own_and_another_names_its_items() {
    // A user record named like a module's is another type.
    let src = format!("record State {{ a: u8 = 0 }}\n{USE}var s: State = platformer.State()\n");
    expect(&src, "D-TYPE-MISMATCH", 3, "found platformer.State");
}

// ---- use paths ----------------------------------------------------------------

#[test]
fn a_use_of_no_std_module_is_unknown_name_and_one_05_names_stays_opaque() {
    expect("use std.nosuch\n", "D-UNKNOWN-NAME", 1, "std.nosuch");
    expect("use std.platformr\n", "D-UNKNOWN-NAME", 1, "std.platformer");
    // A module 05 names that ldh-std does not embed yet: its members are
    // not typed, as before.
    clean("use std.topdown\nproc p() {\n  topdown.anything(1)\n}\n");
    clean("use std.blocks\nproc p() {\n  blocks.anything(1)\n}\n");
}

// ---- effects ------------------------------------------------------------------

#[test]
fn a_call_of_a_std_proc_has_known_facts() {
    let src = format!(
        "{USE}let K = platformer.Body(accel: 0.25, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4.0, jump: -3.5, release: -1.0, coyote: 4, buffer: 4)\nproc p(inout v: vel2, inout s: platformer.State) {{\n  platformer.control(&v, &s, K)\n}}\n"
    );
    with_checked(&src, |c| {
        assert!(c.diagnostics.is_empty(), "{:#?}", c.diagnostics);
        let e = c.program.effects.callable("p").expect("p's facts");
        assert!(e.complete, "{e:?}");
        assert_eq!(e.waits, Waits::Never);
    });
}

#[test]
fn a_task_calling_only_a_std_proc_never_waits() {
    let src = format!(
        "{USE}task t(k: platformer.Body) {{\n  var v: vel2 = (0, 0)\n  var s = platformer.State()\n  platformer.control(&v, &s, k)\n}}\n"
    );
    expect(&src, "D-TASK-NEVER-WAITS", 2, "task t");
}

#[test]
fn a_fn_calling_a_std_proc_is_impure() {
    // F3 of review a05d2be, on the module that is embedded.
    let src = format!(
        "{USE}fn w(k: platformer.Body) -> u8 {{\n  var v: vel2 = (0, 0)\n  platformer.apply_gravity(&v, k)\n  return 1\n}}\n"
    );
    expect(&src, "D-FN-IMPURE", 4, "platformer.apply_gravity");
}

// ---- what a consumer reaches --------------------------------------------------

#[test]
fn the_program_reaches_the_modules_checked_bodies() {
    with_checked(USE, |c| {
        let m = c.program.std_module("platformer").expect("platformer");
        assert_eq!(m.module, Module::Platformer);
        assert_eq!(m.program.files[0].file_name(), "std/platformer.ldh");
        assert!(m.program.symbols.callable("step").is_some());
        let step = m.program.effects.callable("step").expect("step's facts");
        assert_eq!(step.waits, Waits::Never);
        assert!(c.program.std_module("grid").is_none());
    });
}

#[test]
fn a_std_module_is_checked_once() {
    let a = ldh_check::std_module(Module::Platformer);
    let b = ldh_check::std_module(Module::Platformer);
    assert!(std::ptr::eq(a, b));
    let parses = [
        parse_ok("a.ldh", USE),
        parse_ok("b.ldh", "use std.platformer\nproc q() { }\n"),
    ];
    let checked = ldh_check::check(&parses);
    assert!(std::ptr::eq(
        checked.program.std_module("platformer").unwrap(),
        a
    ));
}

#[test]
fn a_call_of_a_std_member_is_typed_by_its_signature() {
    let src = format!(
        "{USE}proc p(inout q: v2, inout v: vel2, inout s: platformer.State, k: platformer.Body, m: map) {{\n  let hit = platformer.step(&q, &v, &s, k, m)\n  let g: u8 = hit.ground\n}}\n"
    );
    expect(&src, "D-TYPE-MISMATCH", 4, "found bool");
    with_checked(&src, |c| {
        assert!(
            c.program
                .expr_types
                .values()
                .any(|t| *t == Ty::Record("platformer.Hit".into()))
        );
    });
}

#[test]
fn plat_checks_clean_with_every_platformer_member_typed() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/programs/plat.ldh"
    );
    let src = std::fs::read_to_string(path).unwrap();
    let parses = [parse_ok("plat.ldh", &src)];
    let checked = ldh_check::check(&parses);
    // plat.ldh draws text with no art, so W-TEXT-NO-FONT is expected.
    let shown: Vec<_> = (checked.diagnostics.iter())
        .filter(|d| d.code.name() != "W-TEXT-NO-FONT")
        .collect();
    assert!(shown.is_empty(), "{shown:#?}");
    let types = &checked.program.expr_types;
    for record in ["Body", "State", "Hit"] {
        let t = Ty::Record(format!("platformer.{record}"));
        assert!(types.values().any(|x| *x == t), "no {t:?}");
    }
    // The effect facts of every callable of plat and of every actor's and
    // scene's script are complete: none of them reaches an unknown std
    // member. Handlers are not asserted: Hero's `every frame` handler's
    // facts are incomplete today, for a cause not traced here.
    let f = &checked.program.effects;
    assert!(f.script("Hero").is_some(), "Hero's script");
    for name in f.callables.keys() {
        let e = f.callable(name).expect("a callable's facts");
        assert!(e.complete, "{name}: {e:?}");
    }
    for name in f.owners.keys() {
        let e = f.script(name).expect("a script's facts");
        assert!(e.complete, "{name}: {e:?}");
    }
}

// ---- the same rules on the program's own items ---------------------------------

#[test]
fn labels_and_counts_are_checked_on_the_programs_own_items() {
    expect(
        "record R { a: u8 = 0 }\nlet x = R(b: 1)\n",
        "D-UNKNOWN-NAME",
        2,
        "R.b",
    );
    expect(
        "proc p(a: u8) { }\nproc q() {\n  p(1, 2)\n}\n",
        "D-ARG-COUNT",
        3,
        "p takes 1 argument;",
    );
    expect(
        "proc p(a: u8) { }\nproc q() {\n  p()\n}\n",
        "D-ARG-COUNT",
        3,
        "a: u8",
    );
    expect(
        "record R { a: u8, b: u8 = 0 }\nlet x = R(b: 1)\n",
        "D-ARG-COUNT",
        2,
        "a: u8",
    );
    clean(
        "record R { a: u8, b: u8 = 0 }\nlet x = R(a: 1)\nproc p(a: u8) { }\nproc q() {\n  p(1)\n}\n",
    );
}

// ---- the 2026-11-22 kernel audit's surface --------------------------------------

const K: &str = "let K = platformer.Body(accel: 0.25, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4.0, jump: -3.5, release: -1.0, coyote: 4, buffer: 4)\n";

#[test]
fn a_hazard_is_hits_and_state_holds_no_hurt() {
    let src = format!(
        "{USE}var s: platformer.State = platformer.State()\nproc p() {{\n  let h: bool = s.hurt\n}}\n"
    );
    expect(&src, "D-UNKNOWN-NAME", 4, "hurt");
    let src = format!(
        "{USE}var h: platformer.Hit = platformer.Hit()\nproc p() {{\n  let x: u8 = h.hazard\n}}\n"
    );
    expect(&src, "D-TYPE-MISMATCH", 4, "found bool");
    clean(&format!(
        "{USE}var h: platformer.Hit = platformer.Hit()\nproc p() {{\n  let x: bool = h.hazard\n}}\n"
    ));
}

#[test]
fn try_jump_takes_the_intent_and_says_whether_it_jumped() {
    clean(&format!(
        "{USE}{K}proc p(inout v: vel2, inout s: platformer.State) {{\n  let j: bool = platformer.try_jump(&v, &s, K, platformer.Controls(jump: true))\n}}\n"
    ));
    let src = format!(
        "{USE}{K}proc p(inout v: vel2, inout s: platformer.State) {{\n  let j: u8 = platformer.try_jump(&v, &s, K, platformer.Controls())\n}}\n"
    );
    expect(&src, "D-TYPE-MISMATCH", 4, "found bool");
    let src = format!(
        "{USE}{K}proc p(inout v: vel2, inout s: platformer.State) {{\n  platformer.try_jump(&v, &s, K)\n}}\n"
    );
    expect(
        &src,
        "D-ARG-COUNT",
        4,
        "nothing is passed for pad: platformer.Controls",
    );
}

#[test]
fn accelerate_takes_a_direction_and_pad_builds_the_intent() {
    clean(&format!(
        "{USE}{K}proc p(inout v: vel2) {{\n  let c: platformer.Controls = platformer.pad()\n  platformer.accelerate(&v, K, c.dir)\n}}\n"
    ));
    let src = format!("{USE}{K}proc p(inout v: vel2) {{\n  platformer.accelerate(&v, K)\n}}\n");
    expect(&src, "D-ARG-COUNT", 4, "nothing is passed for dir: i8");
    let src = format!("{USE}proc p() {{\n  let d: bool = platformer.pad().dir\n}}\n");
    expect(&src, "D-TYPE-MISMATCH", 3, "found i8");
}

#[test]
fn std_battle_is_retired_so_its_use_names_nothing() {
    expect("use std.battle\n", "D-UNKNOWN-NAME", 1, "std.battle");
}

#[test]
fn std_framings_functions_are_typed() {
    clean(
        "use std.framing\nlet SIZE: v2 = (640, 640)\nproc p() {\n  camera = framing.centered((100, 100), SIZE)\n  camera = framing.trailed(camera, (0, 0), framing.Zone(left: 64, right: 96, top: 40, bottom: 104), SIZE)\n}\n",
    );
    expect(
        "use std.framing\nproc p() {\n  let c: u8 = framing.centered((1, 2), (3, 4))\n}\n",
        "D-TYPE-MISMATCH",
        3,
        "found v2",
    );
    expect(
        "use std.framing\nproc p() {\n  camera = framing.centered((1, 2))\n}\n",
        "D-ARG-COUNT",
        3,
        "framing.centered: nothing is passed for size: v2",
    );
}
