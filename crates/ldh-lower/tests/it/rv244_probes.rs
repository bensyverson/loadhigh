//! Review rv244's probes of commit 7109bfba (leaf 72DtoI): the work RAM
//! a `menu targets` site's block and the copied-hole texts' staging
//! values take. Each probe asserts what the layout must give, so a red
//! probe is a finding.

use ldh_ir::lir::{self, TextWaitRun};

use crate::support::lower_text;

/// A scene whose box types in a variable font, with a `say` in it and a
/// `menu targets` beside it.
const VAR_AND_TARGETS: &str = r#"game P { target: dmg, edition: 1 }
font talk variable from "assets/fonts/talk.yaff"
record Foe { name: text, hp: u8 }
var foes: Foe[3]
var picked: u8 = 0
scene S {
  messages rows 4 at row 14 font talk
  foes[0] = Foe(name: "SLIME", hp: 3)
  foes[1] = Foe(name: "BAT", hp: 2)
  foes[2] = Foe(name: "ORC", hp: 5)
  await say "HI"
  let t = await menu targets foes
  match t {
    .Pick(i) => { picked = i }
    .Back => {}
  }
  loop { yield }
}
start S
"#;

/// F1: ldh-gb text_waits.rs places `wVarType`, the variable-font typer's
/// line buffer, in `wTextWaits`'s last `VAR_TYPE_BYTES` bytes, but
/// ldh-lower text_waits.rs ▸ place puts the targets blocks after the var
/// bytes, so the typer's buffer lies on the last targets block: a say
/// typing while a targets menu is open writes over its items' lines.
#[test]
fn rv244_var_type_buffer_does_not_lie_on_a_targets_block() {
    let p = lower_text("rv244-var-targets", VAR_AND_TARGETS).expect("lowers");
    let waits = p.memory.symbol("wTextWaits").expect("text waits placed");
    let end = waits.address + waits.bytes;
    let var = end - lir::VAR_TYPE_BYTES..end;
    let mut blocks = Vec::new();
    for w in &p.text_waits {
        if let TextWaitRun::Menu(m) = &w.run
            && let Some(t) = &m.targets
        {
            blocks.push(t.block..t.block + t.bytes(m.across));
        }
    }
    assert!(!blocks.is_empty(), "no targets site");
    assert!(
        p.text_waits
            .iter()
            .any(|w| matches!(w.run, TextWaitRun::VarSay(_))),
        "no variable-font say"
    );
    for b in &blocks {
        assert!(
            b.end <= var.start || var.end <= b.start,
            "wVarType {:04X}..{:04X} lies on the targets block {:04X}..{:04X}",
            var.start,
            var.end,
            b.start,
            b.end
        );
    }
}

/// Task `talk(w)`, called from the scene, holding `lines` statements in
/// a row, each staging one template passed to `show` whose hole copies
/// `w`, the task's text parameter.
fn sequence(lines: usize) -> String {
    let mut body = String::new();
    for k in 0..lines {
        body.push_str(&format!("  await show(\"{{w}} L{k} {{n}}\")\n"));
    }
    format!(
        "game P {{ target: dmg, edition: 1 }}\nvar n: u8 = 1\nvar who: text = \"BO\"\ntask show(t: text) {{\n  await say t\n}}\ntask talk(w: text) {{\n{body}}}\nscene S {{\n  messages rows 4 at row 14\n  loop {{\n    await talk(who)\n    n += 1\n  }}\n}}\nstart S\n"
    )
}

fn stage_bytes(src: &str) -> u16 {
    let p = lower_text("rv244-stages", src).unwrap_or_else(|e| panic!("{e}"));
    p.memory
        .symbol("wTextStage")
        .map(|s| s.bytes)
        .expect("the program stages its copies")
}

/// F2: an inlined task's statements never reset the staging counter
/// (ldh-lower code.rs ▸ stmt_unpinned resets it only outside an inlined
/// call), so each statement of a task body that stages a text takes a
/// staging value of its own, though only the caller's values (its
/// parameters, staged before the call) live past one of its statements:
/// one message takes the four values every staging program has (524
/// bytes, 131 each), four in a row take twelve (1,572 bytes), and ten in
/// a row overrun WRAM (`ldh budget --wram` on the same program).
#[test]
#[ignore = "red probe: rv244 F2"]
fn rv244_a_task_body_s_statements_in_a_row_share_staging_values() {
    let one = stage_bytes(&sequence(1));
    let four = stage_bytes(&sequence(4));
    assert_eq!(
        four, one,
        "four statements in a row in a task stage {four} bytes, one {one}"
    );
}

/// F4: a `menu targets` down a box over an array with more entries than
/// the box has rows is refused by name ("down rows partly in its message
/// box", text_targets.rs ▸ targets_wait), though only the living entries
/// take rows: with four of five alive in a four-row box the interpreter
/// draws all four in the box and runs, and with five it stops at the
/// fifth row (`fixed_row_undeclared`), a debug check the ROM need not
/// match.
#[test]
fn rv244_targets_over_more_entries_than_box_rows_lowers() {
    let src = r#"game P { target: dmg, edition: 1 }
record Member { name: text, hp: u8 }
var party: Member[5]
var picked: u8 = 0
scene S {
  messages rows 4 at row 14
  party[0] = Member(name: "A", hp: 1)
  party[1] = Member(name: "B", hp: 1)
  party[2] = Member(name: "C", hp: 0)
  party[3] = Member(name: "D", hp: 1)
  party[4] = Member(name: "E", hp: 1)
  loop {
    let a = await menu targets party
    match a {
      .Pick(i) => { picked = i }
      .Back => {}
    }
  }
}
start S
"#;
    if let Err(e) = lower_text("rv244-five", src) {
        panic!("{e}");
    }
}

const FIVE: &str = r#"game P { target: dmg, edition: 1 }
record Member { name: text, hp: u8 }
var party: Member[5]
var picked: u8 = 0
scene S {
  messages rows 4 at row 13
  HUD
  loop {
    let a = await menu targets party
    match a {
      .Pick(i) => { picked = i }
      .Back => {}
    }
  }
}
start S
"#;

/// F4: down a box the list builds one item for each of the box's rows,
/// the ROM leaving the entries past the last row undrawn (where the
/// interpreter's debug check stops); where a scene shows the row past
/// the box, the items would be drawn there, so that stays refused.
#[test]
fn rv244_targets_over_a_box_get_places_for_its_rows_only() {
    let p = lower_text("rv244-five-places", &FIVE.replace("HUD\n", "")).expect("lowers");
    let t = p
        .text_waits
        .iter()
        .find_map(|w| match &w.run {
            TextWaitRun::Menu(m) => m.targets.clone(),
            _ => None,
        })
        .expect("a targets site");
    assert_eq!((t.count, t.places.len(), t.shown(false)), (5, 4, 4));
    assert_eq!(t.shown(true), 5);
    let e = lower_text("rv244-five-hud", &FIVE.replace("HUD", "hud bottom 1"))
        .map(|_| ())
        .expect_err("refused: the row past the box is shown");
    assert!(e.to_string().contains("partly in its message box"), "{e}");
}
