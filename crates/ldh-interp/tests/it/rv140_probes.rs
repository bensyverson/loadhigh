//! Review rv140's probes of 3d60ad92 (leaf `RZBxRI`, 04 §3 ▸ Lifecycle
//! Revision 560): a reference kept past its scene reads `none` in the
//! interpreter (crates/ldh-interp/src/memory.rs ▸ World::resolve), the ROM
//! refusing such a program (crates/ldh-lower/src/ends.rs). The commit's
//! tests cover a `var`, a `var`'s array and ring, a scene field, a task's
//! `power_cycle` and a stored template. These add the record in a `var`
//! (the general case a place of any shape reaches), the two controls the
//! epoch must not break (a `var`'s reference read in its own scene, and a
//! stored template shown in its own scene), and the ignored red probe of
//! review rv140 F1 (a stale reference's failing message reads `none`).

use crate::support::{input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn last(src: &str, ticks: u32) -> std::collections::BTreeMap<String, i64> {
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(ticks, &[])).unwrap();
    rs.last().unwrap().vars.clone()
}

/// A reference kept in a record in a `var` reads `none` across a `goto`,
/// though the new scene spawns into the same group and slot at generation
/// 0 again: the scene start's epoch is what makes it stale, wherever it is
/// stored.
#[test]
fn a_record_fields_reference_reads_none_after_a_goto() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  n: u8 = 1\n  loop {{ yield }}\n}}\n\
         record Holder {{ b: Ball? }}\nvar h: Holder = Holder(b: none)\nvar after: u8 = 9\n\
         scene S {{\n  h.b = spawn Ball(n: 1)\n  wait 1\n  goto T\n}}\n\
         scene T {{\n  spawn Ball(n: 2)\n  wait 1\n  if let x = h.b {{ after = 1 }} else {{ after = 0 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["after"], 0, "not the new scene's actor");
}

/// The control: a reference kept in a `var` *inside* its own scene, read
/// after a wait there, still reads that actor. The epoch changes only at a
/// scene start, so the fix must not make a live reference stale.
#[test]
fn a_vars_reference_in_its_own_scene_still_reads() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n  n: u8 = 5\n  loop {{ yield }}\n}}\n\
         var r: Ball? = none\nvar after: u8 = 9\n\
         scene S {{\n  r = spawn Ball\n  wait 1\n  if let x = r {{ after = x.n }} else {{ after = 0 }}\n  wait 10\n}}\nstart S\n"
    );
    let v = last(&src, 6);
    assert_eq!(v["after"], 5, "the actor it names is still live here");
}

/// The control: a stored template naming an actor's field, shown in the
/// scene that stored it, still shows the live actor's field (rv110 F2's
/// rule is about a *stale* reference, not every reference).
#[test]
fn a_stored_templates_actor_hole_in_its_own_scene_still_shows() {
    let mut o = crate::waits::outcomes(
        r#"actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
var t: text = ""
scene S {
  spawn Rock(id: 7)
  yield
  let r = Rock
  t = "{r.id}"
  yield
  text t at (0, 0)
  wait 100
}
start S
test X "same scene" {
  tick 6
  expect shown("7")
}
"#,
    );

    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(
        o.remove(0).1,
        ldh_interp::TestOutcome::Passed,
        "the template showed no live actor's field"
    );
}

/// A stale reference's failing `expect` message shows what the language
/// reads — `none` — not the actor that now sits in its slot. The read is
/// `World::resolve`, which this leaf made read `none` past the reference's
/// scene; the message's `show` (harness_show.rs) does not resolve, so it
/// still names the new scene's actor.
#[test]
#[ignore = "red probe: rv140 F2 (a stale reference's message reads none)"]
fn a_stale_references_failing_message_reads_none() {
    let mut o = crate::waits::outcomes(
        r#"actor Ball 8x8 {
  loop { yield }
}
var r: Ball? = none
scene S {
  r = spawn Ball
  yield
  goto T
}
scene T {
  spawn Ball
  yield
  wait 100
}
start S
test X "stale" {
  tick 4
  expect r == Ball
}
"#,
    );
    assert_eq!(o.len(), 1, "{o:?}");
    match o.remove(0).1 {
        ldh_interp::TestOutcome::Failed(f) => {
            assert!(
                f.message.contains("r is none"),
                "the message: {}",
                f.message
            );
        }
        other => panic!("expected a failure, got {other:?}"),
    }
}
