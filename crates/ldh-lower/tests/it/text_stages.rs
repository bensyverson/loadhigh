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

/// Procs lowered in place (a `goto` places them) `depth` deep, each
/// passing on a template that copies a hole: a proc's text parameter is
/// its caller's staging value's address, so every level's value stays live
/// while the procs it calls stage theirs (leaf qNgcnE). `chain`'s tasks
/// copy their arguments into their frames, so only their sibling
/// statements' values were ever past four, which review rv244 F2 found
/// was the lowering never sharing them.
fn placed_chain(depth: usize) -> String {
    let mut s = String::from(
        "game P { target: dmg, edition: 1 }\nvar n: u8 = 1\nvar note: text = \"\"\nvar last: text = \"\"\n",
    );
    s.push_str(
        "proc p0(t: text, d: u8) {\n  note = \"{d} K\"\n  last = t\n  if n > 250 { goto T }\n}\n",
    );
    for k in 1..depth {
        s.push_str(&format!(
            "proc p{k}(t: text, d: u8) {{\n  note = \"{{d}} K\"\n  p{}(\"{{d}} X\", d)\n  last = t\n  if n > 250 {{ goto T }}\n}}\n",
            k - 1
        ));
    }
    s.push_str(&format!(
        "scene S {{\n  messages rows 4 at row 14\n  loop {{\n    let d = n\n    p{}(\"{{d}} Z\", d)\n    await say last\n    n += 1\n  }}\n}}\nscene T {{\n  loop {{ yield }}\n}}\nstart S\n",
        depth - 1
    ));
    s
}

fn placed_stage_bytes(depth: usize) -> u16 {
    let p = lower_text("p", &placed_chain(depth)).unwrap_or_else(|e| panic!("{e}"));
    p.memory
        .symbol("wTextStage")
        .map(|s| s.bytes)
        .expect("the program stages its copies")
}

#[test]
fn a_program_past_four_stages_pays_for_each() {
    let four = placed_stage_bytes(1);
    let per = four / 4;
    let deep = placed_stage_bytes(5);
    assert!(deep > four, "{deep} bytes for five deep, {four} for one");
    assert_eq!(deep % per, 0);
    assert!(deep / per >= 6, "{} stages", deep / per);
}

/// Review rv247 F1: the same chain of K1 routines (no `goto`), whose
/// text parameters are their callers' staging values' addresses as a
/// placed proc's are, so each routine stages above every value its
/// callers keep live, and the layout pays for them as for placed procs.
#[test]
fn a_chain_of_routines_stages_above_its_callers() {
    let routines = |depth: usize| {
        let text = placed_chain(depth).replace("  if n > 250 { goto T }\n", "");
        let p = lower_text("p", &text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(p.routines.len(), depth, "every proc is a routine");
        p.memory
            .symbol("wTextStage")
            .map(|s| s.bytes)
            .expect("the program stages its copies")
    };
    let four = routines(1);
    let per = four / 4;
    assert_eq!(four, placed_stage_bytes(1));
    let deep = routines(5);
    assert_eq!(deep, placed_stage_bytes(5), "{} stages", deep / per);
}
