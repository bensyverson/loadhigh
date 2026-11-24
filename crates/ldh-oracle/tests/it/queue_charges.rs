//! The write queue's charges, on a tick whose writes back the visible lane
//! up (04 §7 ▸ Commit groups): 29 one-byte `settile` entries and one text
//! in a group over B = 170, so the tick's `display.backlog.visible` is the
//! sum of its entries' charges less the drain's one budget and its `tear`
//! is 1. The existing `settile` case in maps.rs says its writes are too
//! few for `display` to see a wrong charge; this case makes the numbers
//! visible, so a change to the append path that moves an entry's charge
//! (`length + E`), the group header's H, the reserved 8 bytes of an
//! entry, or the tear's first-entry test fails against the interpreter's
//! drain rather than passing unobserved.
//!
//! H = 8 and E = 5 (ldh-target's dmg profile): the group is
//! 8 + 29 × (1 + 5) + (10 + 5) = 197, the drain applies the header and 27
//! entries (170) and stops before the 28th, so the backlog is 27.

use ldh_ir::Input;

use crate::rv114_probes::{must_agree, ticks};
use crate::support::{Case, interpret};

const QCHARGES: &str = r#"game QCharges { target: dmg, edition: 1 }
tiles tt (empty, coin)
map lv cell 8 ram legend { '.': empty, 'o': coin } """
................
................
"""
var n: u8 = 0
scene Level allow tear {
  map lv
  every frame {
    n += 1
    if n == 2 {
      settile(lv, 0, 0, tt.coin)
      settile(lv, 1, 0, tt.coin)
      settile(lv, 2, 0, tt.coin)
      settile(lv, 3, 0, tt.coin)
      settile(lv, 4, 0, tt.coin)
      settile(lv, 5, 0, tt.coin)
      settile(lv, 6, 0, tt.coin)
      settile(lv, 7, 0, tt.coin)
      settile(lv, 8, 0, tt.coin)
      settile(lv, 9, 0, tt.coin)
      settile(lv, 10, 0, tt.coin)
      settile(lv, 11, 0, tt.coin)
      settile(lv, 12, 0, tt.coin)
      settile(lv, 13, 0, tt.coin)
      settile(lv, 14, 0, tt.coin)
      settile(lv, 15, 0, tt.coin)
      settile(lv, 0, 1, tt.coin)
      settile(lv, 1, 1, tt.coin)
      settile(lv, 2, 1, tt.coin)
      settile(lv, 3, 1, tt.coin)
      settile(lv, 4, 1, tt.coin)
      settile(lv, 5, 1, tt.coin)
      settile(lv, 6, 1, tt.coin)
      settile(lv, 7, 1, tt.coin)
      settile(lv, 8, 1, tt.coin)
      settile(lv, 9, 1, tt.coin)
      settile(lv, 10, 1, tt.coin)
      settile(lv, 11, 1, tt.coin)
      settile(lv, 12, 1, tt.coin)
      text "CHARGES 12" at (0, 2)
    }
  }
}
start Level
"#;

/// The interpreter's own drain of this group leaves a backlog and counts a
/// tear, so `display` below compares a lane that is doing something.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_probe_leaves_a_backlog_and_a_tear() {
    let parses = vec![ldh_syntax::check("qcharges.ldh", QCHARGES)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("the probe lowers");
    let c = Case {
        name: "qcharges".into(),
        program: "qcharges".into(),
        input: Input::from_json(&ticks(12)).unwrap(),
        layout: ldh_lower::layout_map(&lir),
    };
    let records = interpret(&c, QCHARGES);
    let display: Vec<_> = records
        .iter()
        .map(|r| r.display.expect("the record carries display"))
        .collect();
    let backlog: Vec<u32> = display.iter().map(|d| d.backlog.visible).collect();
    assert_eq!(&backlog[..3], &[0, 27, 0], "{backlog:?}");
    assert_eq!(display[1].tear, 1, "{display:?}");
}

#[test]
fn the_charges_agree_with_the_interpreter() {
    must_agree("qcharges", QCHARGES, &ticks(12));
}
