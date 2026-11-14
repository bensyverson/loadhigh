//! Review rv82's probes of commit 755de8d5 (the platformer traces re-frozen
//! with the ruled animation counter).

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const ASSETS: &str = "game G { target: dmg, edition: 1 }
sprite hero 8x8 (idle, a1, a2, b1) {
  go: [a1, a2] every 2
}
";

fn frames(body: &str, ticks: u32) -> Vec<i64> {
    let src = format!(
        "{ASSETS}actor Hero 8x8 sprite hero {{\n{body}\n}}\nscene Level {{\n  spawn Hero\n  wait 99\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r: Vec<TraceRecord> = run(&files, &input(ticks + 1, &[])).unwrap();
    r.iter()
        .skip(1)
        .map(|r| r.actors[0].fields["frame"])
        .collect()
}

/// spikes/s2/interp.py ▸ Machine.animate skips an actor that is not
/// visible (its counter holds), and the re-frozen traces were made by it;
/// ldh-interp's anim_step (assets.rs) steps it. The traces never hide an
/// animating actor, so plat_lines.rs cannot see the difference, and 04 §7 ▸
/// Animation's readings (Revision 148) do not say which is meant.
#[test]
#[ignore = "rv82 S1: an invisible actor's animation steps in ldh-interp but holds in interp.py"]
fn rv82_an_invisible_actors_counter_holds_as_in_the_spike() {
    // Visible for tick 1 (a1), hidden for ticks 2 to 4, shown at tick 5.
    let hidden = frames(
        "  anim go\n  wait 1\n  visible = false\n  wait 3\n  visible = true\n  wait 99",
        5,
    );
    // The spike's counter steps at ticks 1 and 5 only: t = 1, then 2.
    assert_eq!(hidden, [1, 1, 1, 1, 2]);
}
