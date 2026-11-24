//! Review rv119's probes of commit 390999d4 (the write queue's visible
//! lane): small programs built through gbcli and compared with the
//! interpreter. Each asserts what the language requires, so a red probe
//! is a finding. Leaf XaCYck made the three red ones pass (F1, the queue
//! a ring of whole records; F2, a tick run with the LCD off landing what
//! the queue holds when it fills); they stay as regressions.

use ldh_ir::Input;

use crate::rv114_probes::{must_agree, ticks};
use crate::support::{Case, interpret};

/// A steady backlog that never empties: tick 1's group is over B (two
/// 128-glyph texts, a tear the scene allows), so the second entry waits;
/// from then on each tick writes one 128-glyph text, whose group (H + 133
/// = 141) lands behind the waiting 133, so every drain applies the old
/// entry and the new header and leaves the new entry waiting. The
/// interpreter's backlog stays 133 and no further tear is counted; the
/// ROM's linear queue restarts only when it is empty (QTickBegin), so its
/// tail grows 140 bytes a tick and traps at QFull after about seven.
const STEADY: &str = r#"game R119Steady { target: dmg, edition: 1 }
scene Main allow tear {
  wait 1
  text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 0)
  text "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB" at (0, 4)
  loop {
    wait 1
    text "CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC" at (0, 8)
  }
}
start Main
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv119_a_steady_backlog_never_restarts_the_queue() {
    must_agree("r119steady", STEADY, &ticks(24));
}

/// The interpreter's side of the probe above: the backlog settles at one
/// waiting 133-byte entry and stays there, so the program is bounded.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv119_the_steady_backlog_is_bounded_on_the_interpreter() {
    let parses = vec![ldh_syntax::check("steady.ldh", STEADY)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("the probe lowers");
    let c = Case {
        name: "steady".into(),
        program: "steady".into(),
        input: Input::from_json(&ticks(24)).unwrap(),
        layout: ldh_lower::layout_map(&lir),
    };
    let backlog: Vec<u32> = interpret(&c, STEADY)
        .iter()
        .map(|r| r.display.expect("display").backlog.visible)
        .collect();
    assert!(backlog[3..].iter().all(|&b| b == 133), "{backlog:?}");
}

/// A scene's first tick lands unbudgeted with the LCD off (04 §7 ▸ Scene
/// start), so it may write as much as it likes: here 26 rows of 32 glyphs,
/// 26 × 40 record bytes + a 4-byte header = 1,044, past the 1,024-byte
/// queue, though no drain is charged and no tear is possible. The
/// interpreter flushes it; the ROM traps at QFull in tick 0.
#[test]
fn rv119_a_first_tick_past_the_queue_bytes() {
    let mut src = String::from("game R119First { target: dmg, edition: 1 }\nscene Main {\n");
    for r in 0..26 {
        src.push_str(&format!(
            "  text \"................................\" at (0, {r})\n"
        ));
    }
    src.push_str("  loop { yield }\n}\nstart Main\n");
    must_agree("r119first", &src, &ticks(4));
}

/// The same overflow in a scene that is not the first: `goto`'s tick and
/// the new scene's first tick are flushed too (view.rs ▸ drain).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv119_a_goto_tick_past_the_queue_bytes() {
    let mut src = String::from(
        "game R119Goto { target: dmg, edition: 1 }\nscene Main {\n  wait 2\n  goto Next\n}\nscene Next {\n",
    );
    for r in 0..26 {
        src.push_str(&format!(
            "  text \"................................\" at (0, {r})\n"
        ));
    }
    src.push_str("  loop { yield }\n}\nstart Main\n");
    must_agree("r119goto", &src, &ticks(8));
}

/// A text in an actor's script, its hole the actor's own field, between
/// writes of that field (DE, the owner's base, must survive the queue's
/// routines), and a text in an `if` of the scene.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv119_text_in_an_actor_keeps_its_base() {
    must_agree(
        "r119actor",
        r#"game R119Actor { target: dmg, edition: 1 }
var i: u8 = 0
sprite dot 8x8 (d)
actor A 8x8 sprite dot {
  k: u8 = 3
  j: u8 = 0
  loop {
    text "K{k}" at (0, 0)
    k += 1
    text "J{j}{k}" at (0, 1)
    j += 2
    wait 1
  }
}
scene S {
  spawn A(pos: (10, 10))
  spawn A(pos: (20, 10))
  loop {
    if i == 1 || i == 4 {
      text "T{i}" at (5, 5)
    }
    i += 1
    wait 1
  }
}
start S
"#,
        &ticks(12),
    );
}

/// Holes at the u8 edges, two holes in one text, centered texts of odd
/// and even width, and two texts in one tick: the charges agree (the
/// oracle compares no cell; see the report for the VRAM read).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv119_holes_and_centers_agree() {
    must_agree(
        "r119holes",
        r#"game R119Holes { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 9
var c: u8 = 10
var d: u8 = 99
var e: u8 = 100
var f: u8 = 255
scene Main {
  wait 1
  text "A{a}" at (0, 0)
  text "B{b}" at (0, 1)
  text "C{c}" at (0, 2)
  text "D{d}" at (0, 3)
  text "E{e}" at (0, 4)
  text "F{f}" at (0, 5)
  text "{f}{e}{a}" at (0, 6)
  center("ODD", 7)
  center("EVEN", 8)
  wait 1
  a += 1
  f -= 1
  text "{a}{f}" at (30, 7)
  loop { yield }
}
start Main
"#,
        &ticks(8),
    );
}
