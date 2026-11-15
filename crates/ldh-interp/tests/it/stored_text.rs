//! A stored `text` (03 ▸ Templates; leaf LWnTB7): a place of type `text`,
//! a record's `text` field included, holds a literal or a template, and a
//! stored template keeps its holes' places, read where it is shown. A
//! hole's format pads a number (03 ▸ Templates ▸ Formats), and a hole of
//! type `text` shows that text. Found by the RPG transcription
//! (spikes/s4/rpg.ldh), whose `var party: Member[2] saved` stopped at
//! power-on.

use ldh_interp::RunError;

use crate::support::{input, parse_clean, run, run_shaped};
use crate::waits::passes;

/// What running `src` for 2 ticks stops with, its records carrying
/// `display`, so a text the interpreter cannot draw stops it (draw.rs ▸
/// text_glyphs passes over one elsewhere).
fn stop(src: &str) -> String {
    let files = parse_clean("t.ldh", src);
    let shape = ldh_interp::TraceShape {
        display: true,
        ..Default::default()
    };
    match run_shaped(&files, &input(2, &[]), shape) {
        Err(RunError::Unsupported(u)) => u.what.to_owned(),
        other => panic!("expected a stop, got {other:?}"),
    }
}

/// A record with a `text` field is stored, built and shown; a field left
/// with no initializer starts as the empty text.
#[test]
fn a_record_with_a_text_field_is_stored_and_shown() {
    passes(
        "record M { name: text, hp: u8 }
var m: M
var n: M
scene S {
  m = M(name: \"HERO\", hp: 3)
  text \"[{n.name}]{m.name}\" at (0, 0)
  wait 100
}
start S
test T \"shown\" in S {
  tick 2
  expect shown(\"[]HERO\")
}
",
    );
}

/// A stored template reads its holes where it is shown, not where it is
/// stored (03 ▸ Templates: it keeps references to its holes' sources).
#[test]
fn a_stored_template_reads_its_holes_when_shown() {
    passes(
        "var hp: u8 = 1
var t: text = \"HP {hp}\"
scene S {
  hp = 7
  text t at (0, 0)
  wait 100
}
start S
test T \"late\" in S {
  tick 2
  expect shown(\"HP 7\")
}
",
    );
}

/// A template passed to a task keeps its caller's parameter as a place,
/// read when the callee shows it (the RPG's `msg`), and a hole of a record
/// array's text field shows that text.
#[test]
fn a_template_passed_to_a_task_reads_the_callers_place() {
    passes(
        "record M { name: text, hp: u8 }
var party: M[2]
task show(t: text) {
  text t at (0, 0)
  wait 1
}
task hit(i: party.Index, d: u8) {
  await show(\"{party[i].name} takes {d}\")
}
scene S {
  party[1] = M(name: \"MAGE\", hp: 3)
  await hit(1, 5)
  wait 100
}
start S
test T \"passed\" in S {
  tick 3
  expect shown(\"MAGE takes 5\")
}
",
    );
}

/// A table's text cell copied into a record (the RPG's `member_from`), and
/// a `saved` record's text, which `save` and `restore` round-trip.
#[test]
fn a_table_cell_text_is_copied_and_a_saved_text_round_trips() {
    passes(
        "record G { name: text, hp: u8 }
table cs: G (name, hp) {
  A: \"HERO\" 30
  B: \"MAGE\" 20
}
var m: G saved
scene S {
  m = cs[cs.A]
  save(0)
  m = cs[cs.B]
  let ok = restore(0)
  if ok { text \"{m.name} {m.hp}\" at (0, 0) }
  wait 100
}
start S
test T \"saved\" in S {
  tick 2
  expect shown(\"HERO 30\")
}
",
    );
}

/// A width pads a number with spaces on the left, a zero-padded width with
/// zeros after its sign, and `+` signs it (03 ▸ Templates ▸ Formats); a
/// number wider than its width keeps every digit.
#[test]
fn a_holes_format_pads_and_signs_a_number() {
    passes(
        "var n: u8 = 7
var s: i8 = -5
var w: u16 = 1234
scene S {
  text \"[{n:3}][{n:03}][{n:+}][{s:+}]\" at (0, 0)
  text \"[{s:3}][{s:03}][{w:2}]\" at (0, 1)
  wait 100
}
start S
test T \"formats\" in S {
  tick 2
  expect shown(\"[  7][007][+7][-5]\")
  expect shown(\"[ -5][-05][1234]\")
}
",
    );
}

/// A stored template's formats are kept with its holes.
#[test]
fn a_stored_templates_format_is_kept() {
    passes(
        "var n: u8 = 7
var t: text = \"[{n:3}]\"
scene S {
  n = 42
  text t at (0, 0)
  wait 100
}
start S
test T \"stored format\" in S {
  tick 2
  expect shown(\"[ 42]\")
}
",
    );
}

/// The trace has no form for a text (06 ▸ Trace format holds numbers), so
/// a text field is left out of `vars` and of `wrote`, as an actor
/// reference is; its record's other fields stay.
#[test]
fn a_text_is_left_out_of_the_trace_and_the_write_log() {
    let src = "game G { target: dmg, edition: 1 }
record M { name: text, hp: u8 }
var m: M
scene S {
  m = M(name: \"HERO\", hp: 3)
  wait 100
}
start S
";
    let files = parse_clean("t.ldh", src);
    let shape = ldh_interp::TraceShape {
        lines: true,
        ..Default::default()
    };
    let rs = run_shaped(&files, &input(1, &[]), shape).unwrap();
    let r = &rs[0];
    assert_eq!(r.vars.get("m.hp"), Some(&3));
    assert!(!r.vars.contains_key("m.name"), "{:?}", r.vars);
    let wrote: Vec<&str> = r
        .wrote
        .as_ref()
        .unwrap()
        .iter()
        .map(|w| w.path.as_str())
        .collect();
    assert_eq!(wrote, ["vars.m.hp"]);
}

/// `==` on two texts checks clean (04 §6: `text` with `text`), but what it
/// compares (glyphs, or the stored template) is not stated, so the run
/// stops naming it, alone or inside a record.
#[test]
fn a_text_compared_with_eq_stops_naming_it() {
    for cond in ["t == \"y\"", "a == b"] {
        let src = format!(
            "game G {{ target: dmg, edition: 1 }}
record M {{ name: text, hp: u8 }}
var a: M
var b: M
var t: text = \"x\"
var ok: bool = false
scene S {{
  ok = {cond}
  wait 100
}}
start S
"
        );
        let files = parse_clean("t.ldh", &src);
        match run(&files, &input(1, &[])) {
            Err(RunError::Unsupported(u)) => {
                assert!(u.what.contains("text compared"), "{cond}: {}", u.what);
            }
            other => panic!("{cond}: expected a stop, got {other:?}"),
        }
    }
}

/// A template returned by a `fn` keeps its parameter as a place, which
/// ends with the call: shown later, it stops the run rather than read
/// another frame's slot.
#[test]
fn a_template_that_outlives_its_holes_local_stops() {
    let src = "game G { target: dmg, edition: 1 }
fn f(x: u8) -> text { return \"{x}\" }
var t: text = \"\"
scene S {
  t = f(3)
  text t at (0, 0)
  wait 100
}
start S
";
    let what = stop(src);
    assert!(what.contains("ended"), "{what}");
}

/// A text whose hole names its own place would show without end: the run
/// stops instead.
#[test]
fn a_text_that_shows_itself_stops() {
    let src = "game G { target: dmg, edition: 1 }
var t: text = \"a\"
scene S {
  t = \"x{t}\"
  text t at (0, 0)
  wait 100
}
start S
";
    let what = stop(src);
    assert!(what.contains("itself"), "{what}");
}

/// An enum's hole shows its member's name (03 ▸ Templates ▸ Formats),
/// which the interpreter does not draw yet: it stops rather than draw the
/// member's index, which it drew.
#[test]
fn an_enum_hole_stops_rather_than_show_its_index() {
    let what = stop(
        "game G { target: dmg, edition: 1 }
enum E { a, b }
var e: E = E.b
scene S {
  text \"{e}\" at (0, 0)
  wait 100
}
start S
",
    );
    assert!(what.contains("hole"), "{what}");
}

/// A stored template's holes are read where it is shown, so they do not
/// count at a `var`'s start (03 ▸ Records, Revision 207): a top-level
/// template may name a `var` declared after it.
#[test]
fn a_top_level_template_may_name_a_later_var() {
    passes(
        "var t: text = \"HP {hp}\"
var hp: u8 = 3
scene S {
  text t at (0, 0)
  wait 100
}
start S
test T \"later\" in S {
  tick 2
  expect shown(\"HP 3\")
}
",
    );
}

/// A top-level template may name a scene's field in a hole (03 ▸ Naming a
/// scene's field, Revision 206): it is stored at power-on, before that
/// scene is current, and read when shown inside it. Shown in another
/// scene, it is D-SCENE-NOT-CURRENT (Revision 208), so never run.
#[test]
fn a_top_level_template_names_a_scene_field_read_inside_the_scene() {
    passes(
        "var m: text = \"S {Level.score}\"
scene Title {
  goto Level
}
scene Level {
  score: u8 = 4
  text m at (0, 0)
  wait 100
}
start Title
test T \"scene field\" {
  tick 3
  expect shown(\"S 4\")
}
",
    );
}
