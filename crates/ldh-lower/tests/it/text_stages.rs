//! Leaf lteG9C: the staging values a statement's copied-hole texts take
//! (text_store.rs ▸ text_stage) are placed as many as the most any
//! statement takes, never fewer than four: a program within four keeps
//! its old layout, and one past them pays for each in WRAM, under
//! `wTextStage`, which `ldh budget --wram` lists.

use crate::support::lower_text;

/// Tasks inlined `depth` deep, each staging a template it passes on and
/// reading its own parameter after.
fn chain(depth: usize) -> String {
    let mut s = String::from(
        "game P { target: dmg, edition: 1 }\nvar n: u8 = 1\nvar who: text = \"BO\"\ntask show(t: text) {\n  race { await say t } with { wait 20 }\n}\n",
    );
    s.push_str("task l0(t: text) {\n  await show(\"{who} X {n}\")\n  await show(t)\n}\n");
    for k in 1..depth {
        s.push_str(&format!(
            "task l{k}(t: text) {{\n  await l{}(\"{{who}} X {{n}}\")\n  await show(t)\n}}\n",
            k - 1
        ));
    }
    s.push_str(&format!(
        "scene S {{\n  messages rows 4 at row 14\n  loop {{\n    await l{}(\"{{who}} X {{n}}\")\n    n += 1\n  }}\n}}\nstart S\n",
        depth - 1
    ));
    s
}

fn stage_bytes(depth: usize) -> u16 {
    let p = lower_text("p", &chain(depth)).unwrap_or_else(|e| panic!("{e}"));
    p.memory
        .symbol("wTextStage")
        .map(|s| s.bytes)
        .expect("the program stages its copies")
}

#[test]
fn a_program_within_four_stages_keeps_four() {
    assert_eq!(stage_bytes(1) % 4, 0);
    assert_eq!(stage_bytes(1), stage_bytes(2));
}

#[test]
fn a_program_past_four_stages_pays_for_each() {
    let four = stage_bytes(1);
    let per = four / 4;
    let deep = stage_bytes(5);
    assert!(deep > four, "{deep} bytes for five deep, {four} for one");
    assert_eq!(deep % per, 0);
    assert!(deep / per >= 6, "{} stages", deep / per);
}
