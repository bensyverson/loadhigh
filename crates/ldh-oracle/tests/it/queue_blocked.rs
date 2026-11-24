//! A full queue stalls the tick on the ROM as in the interpreter (04 §7;
//! leaf f9OhQn): an append that finds the ring full asks the next VBlank
//! for one budgeted drain and waits (queue.asm ▸ QBlock) instead of
//! stopping at QFull, and the interpreter places every record in the same
//! ring (ldh-target's `QueueRing`) and runs the same drain, so the
//! backlog, the tears and the cells agree tick for tick.

use ldh_ir::{Input, TraceRecord};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{Case, gbcli, interpret, workdir};
use crate::text_cells::cell_differences;

/// `source` built and run `n` ticks, its records beside the interpreter's
/// and the comparison's verdict, empty when they agree; None when the test
/// skips (no gbcli or RGBDS).
fn both(name: &str, source: &str, n: u32) -> Option<(Vec<TraceRecord>, Vec<TraceRecord>, String)> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("queue-blocked", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input {
        ticks: n,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let on_rom = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let interp = interpret(&c, source);
    let v = compare(&interp, &on_rom, &plan.scope(), "rom");
    let verdict = if v.agrees() {
        String::new()
    } else {
        v.to_string()
    };
    Some((interp, on_rom, verdict))
}

/// Question 813 (b): each executor counts the drains its blocked appends
/// ask for, the ROM the requests its VBlank serves (`display.blocked`),
/// and the oracle compares the count: here it grows past 0 on both, tick
/// for tick alike.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_blocked_count_agrees_on_both_executors() {
    let Some((interp, on_rom, verdict)) = both("qblock-count", &steady(), 40) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    let count = |r: &[TraceRecord]| -> Vec<u32> {
        r.iter()
            .map(|r| r.display.expect("display").blocked)
            .collect()
    };
    let (a, b) = (count(&interp), count(&on_rom));
    assert!(a[39] > 0, "the interpreter's: {a:?}");
    assert_eq!(a, b, "interpreter, then ROM");
    assert!(verdict.is_empty(), "{verdict}");
}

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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_steady_backlog_past_the_lane_blocks_and_agrees() {
    must_agree("qblock-steady", &steady(), &ticks(40));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_blocked_backlogs_cells_agree() {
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
