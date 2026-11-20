//! A full queue stalls the tick on the ROM as in the interpreter (04 §7;
//! leaf f9OhQn): an append that finds the ring full asks the next VBlank
//! for one budgeted drain and waits (queue.asm ▸ QBlock) instead of
//! stopping at QFull, and the interpreter places every record in the same
//! ring (ldh-target's `QueueRing`) and runs the same drain, so the
//! backlog, the tears and the cells agree tick for tick.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// From tick 1 each tick queues two 128-glyph texts, 274 charged against
/// B = 170 and 276 bytes of records, in a scene that allows tearing, so
/// the backlog grows by 104 a tick until the ring is full, and then each
/// tick's appends block behind the drains they ask for.
fn steady() -> String {
    let line = |c: char| c.to_string().repeat(128);
    format!(
        "game QBlocked {{ target: dmg, edition: 1 }}\nvar k: u8 = 0\nscene Main allow tear {{\n  wait 1\n  loop {{\n    text \"{}\" at (0, 0)\n    text \"{}\" at (0, 4)\n    k += 1\n    wait 1\n  }}\n}}\nstart Main\n",
        line('A'),
        line('B')
    )
}

#[test]
fn a_steady_backlog_past_the_lane_blocks_and_agrees() {
    must_agree("qblock-steady", &steady(), &ticks(40));
}

#[test]
fn a_blocked_backlogs_cells_agree() {
    let Some(differ) = cell_differences("qblock-cells", &steady(), 30) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// A seamless start's draw of a 20 × 32 map: 4 + 32 × 28 = 900 bytes of
/// records, past the 640 the lowering refused while a full lane stopped
/// the ROM; it now waits behind the old scene's backlog.
fn big_seamless() -> String {
    let row = |i: usize| -> String {
        (0..20)
            .map(|j| if (i + j).is_multiple_of(3) { '#' } else { '.' })
            .collect()
    };
    let big: Vec<String> = (0..32).map(row).collect();
    let line = "C".repeat(128);
    format!(
        r#"game QBlockSeam {{ target: dmg, edition: 1 }}
tiles tt (empty, wall)
map big cell 8 legend {{ '.': empty, '#': wall }} """
{}
"""
var n: u8 = 0
scene A allow tear {{
  every frame {{ n += 1 }}
  wait 1
  text "{line}" at (0, 0)
  text "{line}" at (0, 4)
  goto B seamless
}}
scene B {{
  map big
  every frame {{ n += 1 }}
  wait 20
  goto A seamless fade 1
}}
start A
"#,
        big.join("\n")
    )
}

#[test]
fn a_seamless_draw_past_640_bytes_builds_and_agrees() {
    must_agree("qblock-seam", &big_seamless(), &ticks(30));
}
