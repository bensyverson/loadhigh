//! D-DEFAULT-NEEDS-TRAIL (rulings ▸ Hundred-sixteenth round 3, question
//! 952 (a)): an actor's field defaults run at the spawn that makes it and
//! a scene's at the scene's start, outside every trail, so a default may
//! not reach a `goto` (which stops a trail), a `cut` or an `await` (which
//! wait in one), through any depth of procs, record, payload and parameter
//! defaults, and other kinds' spawns that leave a default out. A default
//! holds no statement itself, so every report names the call or
//! construction in the default that leads to one (or the field, for a
//! default it is written without), the statement and the callable that
//! holds it. A `cut` or an `await` in a proc is D-PROC-WAITS there too.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 16: a game, two scenes, a flag and `proc leave`, whose
/// `goto B` is on line 13. A test's own declarations start on line 17.
const BASE: &str = "game T { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = false\nvar n: u8 = 0\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
}

/// Each diagnostic as `line:col CODE: message | remedy`.
fn all(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic as `line:col message`.
fn messages(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn codes(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

fn clean(decls: &str) {
    assert_eq!(all(decls), Vec::<String>::new(), "{decls}");
}

/// A refusal of `{owner}.k`, its default reaching `proc leave`'s `goto B`.
fn refused(line: u32, col: u32, owner: &str, call: &str) -> String {
    format!(
        "{line}:{col} D-DEFAULT-NEEDS-TRAIL: the default of {owner}.k runs {call}, which reaches goto B at :13 in proc leave; a default runs outside every trail | give {owner}.k a default that reaches no goto, cut or await, and write goto B in {owner}'s script instead"
    )
}

/// `actor E` (lines 17 to 20) with field `k` written `{field}`.
fn actor(field: &str) -> String {
    format!("actor E 8x8 {{\n  {field}\n  loop {{ yield }}\n}}\n")
}

// ---- Refused --------------------------------------------------------------------

#[test]
fn an_actors_default_calling_a_proc_that_goes_to_a_scene_is_refused() {
    assert_eq!(
        all(&actor("k: u8 = leave()")),
        [refused(18, 11, "E", "leave()")]
    );
}

#[test]
fn a_scenes_default_calling_a_proc_that_goes_to_a_scene_is_refused() {
    let src = "scene P {\n  k: u8 = leave()\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(18, 11, "P", "leave()")]);
}

#[test]
fn a_goto_two_procs_down_names_the_innermost() {
    let src = format!(
        "proc via() -> u8 {{\n  let v = leave()\n  return v\n}}\n{}",
        actor("k: u8 = via()")
    );
    assert_eq!(all(&src), [refused(22, 11, "E", "via()")]);
}

#[test]
fn a_record_default_the_default_constructs_is_followed() {
    let src = format!("record Q {{ b: u8 = leave() }}\n{}", actor("k: Q = Q()"));
    assert_eq!(all(&src), [refused(19, 10, "E", "Q()")]);
}

#[test]
fn a_parameter_default_the_default_leaves_out_is_followed() {
    let src = format!(
        "record Q {{ b: u8 = leave() }}\nproc two(q: Q = Q()) -> u8 {{\n  return q.b\n}}\n{}",
        actor("k: u8 = two()")
    );
    assert_eq!(
        messages(&src),
        [
            "22:11 the default of E.k runs two(), which reaches goto B at :13 in proc leave; a default runs outside every trail"
        ]
    );
}

/// `E.k` spawns an `F`, leaving out `F.j`, whose default goes to a scene:
/// both defaults reach the `goto`.
#[test]
fn another_kinds_left_out_default_is_followed() {
    let src = format!(
        "proc launch() -> u8 {{\n  spawn F()\n  return 1\n}}\nactor F 8x8 {{\n  j: u8 = leave()\n  loop {{ yield }}\n}}\n{}",
        actor("k: u8 = launch()")
    );
    assert_eq!(
        messages(&src),
        [
            "22:11 the default of F.j runs leave(), which reaches goto B at :13 in proc leave; a default runs outside every trail",
            "26:11 the default of E.k runs launch(), which reaches goto B at :13 in proc leave; a default runs outside every trail",
        ]
    );
}

#[test]
fn each_default_that_reaches_one_is_reported() {
    let src = "actor E 8x8 {\n  k: u8 = leave()\n  m: u8 = leave()\n  loop { yield }\n}\n";
    let at: Vec<(u32, u32)> = diags(src)
        .iter()
        .map(|d| (d.primary.line, d.primary.col))
        .collect();
    assert_eq!(at, [(18, 11), (19, 11)]);
}

/// A `cut` waits, so its proc is D-PROC-WAITS; in a default it has no
/// trail to wait in either.
#[test]
fn a_cut_a_default_reaches_is_refused() {
    let src = format!(
        "proc hold() -> u8 {{\n  cut {{\n    n = 1\n  }}\n  return 1\n}}\n{}",
        actor("k: u8 = hold()")
    );
    let got = messages(&src);
    assert!(
        got.contains(&"24:11 the default of E.k runs hold(), which reaches cut at :18 in proc hold; a default runs outside every trail".to_owned()),
        "{got:?}"
    );
    assert_eq!(codes(&src), ["D-PROC-WAITS", "D-DEFAULT-NEEDS-TRAIL"]);
}

#[test]
fn an_await_a_default_reaches_is_refused() {
    let src = format!(
        "task t() {{\n  wait 1\n}}\nproc w() -> u8 {{\n  await t()\n  return 1\n}}\n{}",
        actor("k: u8 = w()")
    );
    let got = messages(&src);
    assert!(
        got.contains(&"25:11 the default of E.k runs w(), which reaches await t() at :21 in proc w; a default runs outside every trail".to_owned()),
        "{got:?}"
    );
    assert_eq!(codes(&src), ["D-PROC-WAITS", "D-DEFAULT-NEEDS-TRAIL"]);
}

// ---- Implied defaults -------------------------------------------------------------

/// A field written with no default starts at its type's defaults, as if
/// written `Q()` (04 ▸ Power-on; 03 ▸ Records): the report stands at the
/// field, naming the construction it stands for.
fn implied(line: u32, owner: &str, call: &str) -> String {
    format!(
        "{line}:3 the default of {owner}.k runs {call}, which reaches goto B at :13 in proc leave; a default runs outside every trail"
    )
}

#[test]
fn an_actors_record_field_with_no_default_is_followed() {
    let src = format!("record Q {{ b: u8 = leave() }}\n{}", actor("k: Q"));
    assert_eq!(messages(&src), [implied(19, "E", "Q()")]);
}

#[test]
fn a_scenes_record_field_with_no_default_is_followed() {
    let src = "record Q { b: u8 = leave() }\nscene P {\n  k: Q\n  loop { yield }\n}\n";
    assert_eq!(messages(src), [implied(19, "P", "Q()")]);
}

#[test]
fn a_record_nested_in_a_record_is_followed() {
    let src = format!(
        "record Q {{ b: u8 = leave() }}\nrecord O {{ q: Q }}\n{}",
        actor("k: O")
    );
    assert_eq!(messages(&src), [implied(20, "E", "O()")]);
}

#[test]
fn an_array_of_records_with_no_default_is_followed() {
    let src = format!("record Q {{ b: u8 = leave() }}\n{}", actor("k: Q[2]"));
    assert_eq!(messages(&src), [implied(19, "E", "Q()")]);
}

#[test]
fn a_unions_first_payload_is_followed() {
    let src = format!("union U {{ A(b: u8 = leave()), C }}\n{}", actor("k: U"));
    assert_eq!(messages(&src), [implied(19, "E", "U.A()")]);
}

// ---- Not reached -----------------------------------------------------------------

/// The remedy: the script runs on a trail, where a `goto` stops it.
#[test]
fn a_goto_in_the_owners_script_is_clean() {
    clean("actor E 8x8 {\n  k: u8 = 1\n  let v = leave()\n  n = v\n  loop { yield }\n}\n");
}

/// A record whose default goes to a scene, constructed in a statement:
/// the default runs on the statement's trail, which the `goto` stops as
/// any call in an expression does (question 352).
#[test]
fn a_record_default_constructed_in_a_script_is_clean() {
    clean(
        "record Q { b: u8 = leave() }\nscene P {\n  let q = Q()\n  n = q.b\n  loop { yield }\n}\n",
    );
}

#[test]
fn a_default_whose_procs_stay_put_is_clean() {
    clean(&format!(
        "proc bump() -> u8 {{\n  n += 1\n  return n\n}}\n{}",
        actor("k: u8 = bump()")
    ));
}

/// The `F` the default spawns gives `j`, so `F.j`'s default never runs
/// there; `F.j` itself is still refused, where `F` is spawned elsewhere.
#[test]
fn another_kinds_default_the_spawn_gives_is_not_followed() {
    let src = format!(
        "proc launch() -> u8 {{\n  spawn F(j: 1)\n  return 1\n}}\nactor F 8x8 {{\n  j: u8 = leave()\n  loop {{ yield }}\n}}\n{}",
        actor("k: u8 = launch()")
    );
    let got: Vec<String> = diags(&src)
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.code.name()))
        .collect();
    assert_eq!(got, ["22:11 D-DEFAULT-NEEDS-TRAIL"]);
}

/// The field's own default gives `b`, so `Q.b`'s never runs there.
#[test]
fn a_written_default_that_gives_the_field_is_clean() {
    clean(&format!(
        "record Q {{ b: u8 = leave() }}\n{}",
        actor("k: Q = Q(b: 1)")
    ));
}
