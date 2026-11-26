//! Leaf FbcPRD: the text waits of one trail share a state and a `menu
//! targets` block (ldh-lower wait_slots.rs), and the ROM agrees with the
//! interpreter, built with every pass and with none: sequential says, a
//! dialog's choice, menus and targets menus in a scene's trail, beside a
//! menu in an actor's trail and one in a handler's, which wait at once.
//! `TextMarks` walks the slots, not the sites. Names carry the `sw-`
//! prefix: must_agree's work folder is shared by name.

use ldh_ir::lir::TEXT_WAIT_STATE;

use crate::rv114_probes::must_agree;
use crate::text_waits::input;

const MIX: &str = r#"game SwMix { target: dmg, edition: 1 }
record M { name: text, hp: u8 }
var party: M[3]
var picked: u16 = 0
var n: u8 = 0
var side: u8 = 0
actor Side 8x8 {
  loop {
    let c = await menu ["UP", "DN"] at (15, 14)
    match c {
      .Pick(i) => { side = side *% 3 +% i }
      .Back => { side += 7 }
    }
  }
}
scene S {
  messages rows 4 at row 14
  on press select {
    await menu ["X", "Y"] at (15, 16)
    n += 1
  }
  party[0] = M(name: "ANNA", hp: 1)
  party[1] = M(name: "BO", hp: 2)
  party[2] = M(name: "CY", hp: 0)
  spawn Side(pos: (0, 0))
  wait 1
  loop {
    await say "HELLO THERE, A SAY OF TWO LINES IN THE BOX." speed max
    let d = await dialog "PICK ONE" choice ["YES", "NO"]
    match d {
      .Pick(i) => { n += i }
      .Back => {}
    }
    let t = await menu targets party
    match t {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        party[2].hp = 1 - party[2].hp
      }
      .Back => { n += 2 }
    }
    let m = await menu ["AA", "BB", "CC"] wrap
    match m {
      .Pick(i) => { picked = picked *% 7 +% i as u16 }
      .Back => {}
    }
    let u = await menu targets party axis horizontal
    match u {
      .Pick(i) => { picked = picked *% 3 +% i as u16 }
      .Back => { n += 3 }
    }
    await say "AND AGAIN." speed max
    n += 1
  }
}
start S
"#;

const GAP: u32 = 8;

fn presses() -> Vec<(u32, &'static [&'static str])> {
    let keys: [&[&str]; 22] = [
        &["a"],
        &["a"],
        &["right"],
        &["a"],
        &["down"],
        &["select"],
        &["a"],
        &["up"],
        &["a"],
        &["right"],
        &["right"],
        &["a"],
        &["a"],
        &["a"],
        &["b"],
        &["a"],
        &["down"],
        &["a"],
        &["b"],
        &["select"],
        &["a"],
        &["a"],
    ];
    (1..).map(|k| k * GAP).zip(keys).collect()
}

#[test]
fn shared_and_concurrent_text_waits_agree() {
    must_agree("sw-mix", MIX, &input(24 * GAP, &presses()));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_shared_and_concurrent_text_waits_agree_with_no_passes() {
    use ldh_oracle::compare;

    use crate::built_roms::built_trace_with;
    use crate::support::{Case, interpret};

    let c = Case {
        name: "sw-mix".into(),
        program: "sw-mix".into(),
        input: ldh_ir::Input::from_json(&input(24 * GAP, &presses())).unwrap(),
        layout: ldh_ir::Layout::default(),
    };
    let (records, scope, shaped) =
        match built_trace_with("sw-mix-none", &c, MIX, &ldh_opt::Passes::none()) {
            Ok(Some(built)) => built,
            Ok(None) => return,
            Err(e) => panic!("sw-mix: {e}"),
        };
    let v = compare(&interpret(&shaped, MIX), &records, &scope, "rom");
    assert!(v.fields > 0, "sw-mix: nothing compared");
    assert!(v.agrees(), "sw-mix, no passes:\n{v}");
}

/// The scene's trail, the handler's and the actor's: three states, and
/// `TextMarks` stops after the third (ldh-gb text_waits.rs ▸ marks), so
/// it never reads the latches, buffers and blocks after them as states.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_marks_walk_stops_after_the_last_slot() {
    let parses = vec![ldh_syntax::check("sw-mix.ldh", MIX)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"));
    let mut states: Vec<u16> = lir.text_waits.iter().map(|w| w.state).collect();
    states.sort_unstable();
    states.dedup();
    assert_eq!(states.len(), 3, "{states:?}");
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("{e}"));
    let marks = asm.find("TextMarks").expect("TextMarks");
    // textwait.asm ▸ TW_MARKP, 11 bytes into a state.
    let end = states[0] + 11 + 3 * TEXT_WAIT_STATE;
    let stop = format!("cp LOW(${end:04X})");
    assert!(asm[marks..].contains(&stop), "no `{stop}` in TextMarks");
}
