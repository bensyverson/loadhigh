//! Leaf NT1btM: the write queue's visible lane on a built ROM against the
//! interpreter's drain (04 §7), in a program whose record carries
//! `display` (its layout lists `$display`, as every program that writes
//! does). Its `allow tear` scenes write groups over B, so a drain stops
//! inside a group (a tear, counted) and a backlog carries into the next
//! ticks; a text crosses a page (two entries); and each scene's first
//! tick, and the `goto`'s, land unbudgeted with the LCD off.

use ldh_ir::Input;

use crate::rv114_probes::{must_agree, ticks};
use crate::support::{Case, interpret};

const DRAIN: &str = r#"game Drain { target: dmg, edition: 1 }
var n: u8 = 0
scene Main allow tear {
  text "TICK ZERO" at (0, 0)
  wait 1
  text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 1)
  text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 2)
  text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 3)
  text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 4)
  text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 5)
  n += 1
  wait 1
  text "B{n}BBBBBBBBBBBBBBBBBBBBBBBBBBBBB" at (0, 6)
  text "B{n}BBBBBBBBBBBBBBBBBBBBBBBBBBBBB" at (0, 7)
  text "B{n}BBBBBBBBBBBBBBBBBBBBBBBBBBBBB" at (0, 8)
  text "B{n}BBBBBBBBBBBBBBBBBBBBBBBBBBBBB" at (0, 9)
  text "B{n}BBBBBBBBBBBBBBBBBBBBBBBBBBBBB" at (0, 10)
  wait 1
  text "CCCC{n}C" at (28, 15)
  wait 5
  goto Next
}
scene Next allow tear {
  text "NEXT" at (0, 0)
  wait 1
  text "DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD" at (0, 1)
  text "DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD" at (0, 2)
  text "DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD" at (0, 3)
  text "DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD" at (0, 4)
  text "DDDDDDDDDDDDDDDDDDDDDDDDDDDDDD" at (0, 5)
  loop { yield }
}
start Main
"#;

const TICKS: u32 = 16;

/// The interpreter's own run drives the drain past one frame's budget:
/// a backlog after some tick, and tears counted. So the comparison below
/// compares a lane that is doing something.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_probe_drives_the_drain_past_one_frames_budget() {
    let parses = vec![ldh_syntax::check("drain.ldh", DRAIN)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("the probe lowers");
    let c = Case {
        name: "drain".into(),
        program: "drain".into(),
        input: Input::from_json(&ticks(TICKS)).unwrap(),
        layout: ldh_lower::layout_map(&lir),
    };
    let records = interpret(&c, DRAIN);
    let display: Vec<_> = records
        .iter()
        .map(|r| r.display.expect("the record carries display"))
        .collect();
    // Tick 1: H + 5 × (30 + E) = 183 > 170, so 35 wait; tick 2's group
    // leaves two of its entries, 72; tick 3 drains the rest.
    let backlog: Vec<u32> = display.iter().map(|d| d.backlog.visible).collect();
    assert_eq!(&backlog[..4], &[0, 35, 72, 0], "{backlog:?}");
    assert!(display.last().unwrap().tear >= 3, "{display:?}");
}

/// The built ROM's records, `display` included, agree with the
/// interpreter's at every tick.
#[test]
fn the_drain_agrees_with_the_interpreter_on_the_built_rom() {
    must_agree("textdrain", DRAIN, &ticks(TICKS));
}
