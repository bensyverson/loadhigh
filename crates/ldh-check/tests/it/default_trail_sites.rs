//! D-DEFAULT-NEEDS-TRAIL at the expressions the runtime evaluates outside
//! every trail besides a default and a spawn's arguments (review rv189
//! F4): a handler's condition (a `when` trigger's, and the guard after
//! another trigger's `when`), a `wait until` condition, which the
//! scheduler tests again each tick before the trail resumes, a scene's
//! `map LEVELS[i]` index and a map legend spawn's argument, which run at
//! the scene's start. The interpreter stopped the run at a `goto` reached
//! from each (ldh-interp scheduler.rs ▸ edge, guard_holds and due, race.rs
//! ▸ branch_due, lifecycle.rs and legend.rs at the scene's start). The
//! report stands at the first construction or call in the expression whose
//! code leads to one, with 08's third wording.

use super::rv101_probes::diags_files;

/// Lines 1 to 16: a game, two scenes, a flag and `proc leave`, whose
/// `goto B` is on line 13; line 17 is `record Q`, whose default calls it.
/// A test's own declarations start on line 18.
const BASE: &str = "game T { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = false\nvar n: u8 = 0\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\nrecord Q { b: u8 = leave() }\n";

/// Each diagnostic as `line:col CODE: message | remedy`.
fn all(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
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

fn clean(decls: &str) {
    assert_eq!(all(decls), Vec::<String>::new(), "{decls}");
}

/// The refusal of `call` at `line:col` in `place`, reaching `proc leave`'s
/// `goto B`.
fn refused(line: u32, col: u32, call: &str, place: &str) -> String {
    format!(
        "{line}:{col} D-DEFAULT-NEEDS-TRAIL: {call} in {place} reaches goto B at :13 in proc leave; it is evaluated outside every trail | compute {call} in a script, where it runs on the trail, keep it in a var, and name the var here"
    )
}

const CONDITION: &str = "a handler's condition";
const UNTIL: &str = "a wait until condition";

// ---- A handler's condition ------------------------------------------------------

#[test]
fn a_when_triggers_condition_is_refused() {
    let src = "scene P {\n  when Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(19, 8, "Q()", CONDITION)]);
}

#[test]
fn an_every_frame_guard_is_refused() {
    let src = "scene P {\n  every frame when Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(19, 20, "Q()", CONDITION)]);
}

#[test]
fn an_actors_press_guard_is_refused() {
    let src = "actor A 8x8 {\n  on press a when Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\nscene P {\n  spawn A()\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(19, 19, "Q()", CONDITION)]);
}

/// A call in the condition that leaves out a parameter's default: the
/// default runs in the condition.
#[test]
fn a_parameter_default_left_out_in_a_condition_is_refused() {
    let src = "fn pick(q: Q = Q()) -> u8 {\n  return q.b\n}\nscene P {\n  when pick() >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n";
    assert!(
        all(src).contains(&refused(22, 8, "pick()", CONDITION)),
        "{:#?}",
        all(src)
    );
}

/// Two constructions in one condition: one report, at the first.
#[test]
fn a_condition_is_reported_once() {
    let src = "scene P {\n  when Q().b + Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(19, 8, "Q()", CONDITION)]);
}

// ---- A wait until condition -----------------------------------------------------

#[test]
fn a_wait_until_in_a_script_is_refused() {
    let src = "scene P {\n  wait until Q().b >= 9\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(19, 14, "Q()", UNTIL)]);
}

#[test]
fn a_wait_until_in_a_race_branch_is_refused() {
    let src = "scene P {\n  race {\n    wait until Q().b >= 9\n  } with {\n    wait 9\n  }\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(20, 16, "Q()", UNTIL)]);
}

#[test]
fn a_wait_until_in_a_task_is_refused() {
    let src =
        "task t() {\n  wait until Q().b >= 9\n}\nscene P {\n  await t()\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(19, 14, "Q()", UNTIL)]);
}

#[test]
fn a_wait_until_in_a_handler_is_refused() {
    let src = "scene P {\n  every frame {\n    wait until Q().b >= 9\n  }\n  loop { yield }\n}\n";
    assert_eq!(all(src), [refused(20, 16, "Q()", UNTIL)]);
}

// ---- At the scene's start -------------------------------------------------------

const MAPS: &str = "tiles ts (empty)\nmap l1 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nmap l2 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nlet LEVELS = [l1, l2]\n";

/// The proc the default calls is D-PROC-IN-EXPRESSION there too, as at a
/// `var`'s start (leaf `ouYbuq`); only this report names the `goto`.
fn proc_in_start(line: u32, col: u32, place: &str) -> String {
    format!(
        "{line}:{col} D-PROC-IN-EXPRESSION: leave() in the default of Q.b would run in {place}, outside every trail | set Q.b to a constant in the construction, and call leave() in a script"
    )
}

#[test]
fn a_scenes_map_index_is_refused() {
    let src = format!("{MAPS}scene P {{\n  map LEVELS[Q().b - 1]\n  loop {{ yield }}\n}}\n");
    assert_eq!(
        all(&src),
        [
            refused(27, 14, "Q()", "a scene's map index"),
            proc_in_start(27, 14, "scene P's map index")
        ]
    );
}

/// A proc called in the index whole reaches the `goto` itself.
#[test]
fn a_proc_in_a_scenes_map_index_is_refused() {
    let src = format!("{MAPS}scene P {{\n  map LEVELS[leave() - 1]\n  loop {{ yield }}\n}}\n");
    assert!(
        all(&src).contains(&refused(27, 14, "leave()", "a scene's map index")),
        "{:#?}",
        all(&src)
    );
}

const LEGEND: &str = "tiles ts (empty)\nactor K 8x8 {\n  x: u8 = 0\n  loop { yield }\n}\nmap lvl cell 8 legend { '.': empty, 'k': empty spawn K(x: ARG) } \"\"\"\n.k\n\"\"\"\nscene P {\n  map lvl\n  loop { yield }\n}\n";

#[test]
fn a_legend_spawns_argument_is_refused() {
    let src = LEGEND.replace("ARG", "Q().b");
    assert_eq!(
        all(&src),
        [
            refused(23, 59, "Q()", "a legend spawn's argument"),
            proc_in_start(23, 59, "a legend spawn's argument in map lvl")
        ]
    );
}

// ---- Not off the trail ----------------------------------------------------------

/// The construction gives every field, so `Q.b`'s default never runs.
#[test]
fn a_condition_giving_every_field_is_clean() {
    clean("scene P {\n  when Q(b: 1).b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n");
}

/// A default whose proc goes to no scene may run off the trail.
#[test]
fn a_condition_whose_default_stays_put_is_clean() {
    clean(
        "proc bump() -> u8 {\n  n += 1\n  return n\n}\nrecord R { b: u8 = bump() }\nscene P {\n  when R().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n",
    );
}

/// `wait N`'s count is evaluated once, by the statement, on the trail
/// (question 352), and so is a `while` condition.
#[test]
fn a_wait_count_and_a_while_condition_are_clean() {
    clean(
        "scene P {\n  wait Q().b\n  while Q().b >= 1 max 3 {\n    yield\n  }\n  loop { yield }\n}\n",
    );
}

#[test]
fn a_legend_argument_giving_a_constant_is_clean() {
    clean(&LEGEND.replace("ARG", "3"));
}
