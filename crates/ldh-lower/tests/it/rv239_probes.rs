//! Review rv239's probes of `fc87bde0` (a guard's `else` closes by what a
//! path reaches) and `74dacba7` (a wide text's value refused where a wide
//! place is built).
//!
//! The goal these guard: a guard's `else` body must not run after an
//! all-leaving construct on every path, and must not be skipped where a
//! path reaches its end; a legal wide text must not be refused at build
//! time, and no truncating staging may be accepted.

use ldh_ir::lir::{Block, BlockId, Op, Operand, Term};

use crate::support::lower_text;

/// The head every probe shares: a protocol no kind conforms to (`Q?` is
/// always `none`), which makes `poke(none)` take the guard's `else`.
const HEAD: &str = "game Rv239 { target: dmg, edition: 1 }\nrecord Cell { x: i8, y: i8 }\nprotocol Q { cell: Cell }\nvar seen: u8 = 0\nvar k: u8 = 2\n";

/// The checker may refuse a shape (D-ELSE-MUST-LEAVE is its rule); when it
/// accepts it, the lowering must not answer an internal error — the one
/// failure of `fc87bde0`'s pair was the two disagreeing. Returns whether
/// the checker accepted the program (so the probe can say the battery
/// exercised the lowering, not only the checker).
fn accepted_lowers(name: &str, text: &str) -> bool {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    if checked.runnable().is_none() {
        // The checker's own refusal is the design's; nothing to lower.
        return false;
    }
    if let Err(e) = ldh_lower::lower(&checked) {
        if e.to_string().contains("internal lowering error") {
            panic!(
                "{name}: the checker accepts the program and the lowering calls it a defect: {e}"
            );
        }
        // Any other refusal is the lowering's by-name business, reported
        // so a probe's reader can see which shape it was.
        eprintln!("{name}: refused by name: {e}");
    }
    true
}

/// A `guard let`'s `else` holding `tail`, in a proc that then runs the
/// continuation. The checker refuses a `tail` that falls through.
fn guard(tail: &str) -> String {
    format!(
        "{HEAD}proc poke(p: Q?) {{\n  guard let s = p else {{\n    {tail}\n  }}\n  s.cell = Cell(x: 1, y: 2)\n  seen = 2\n}}\nscene S {{\n  poke(none)\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The shapes whose `else` leaves in every path, each of which must lower
/// when the checker accepts it (08's D-ELSE-MUST-LEAVE, Revisions 1201,
/// 1202 and 1260; the `.else` reaching the guard's checks in
/// `matches.rs`, `spawn_values.rs` and `rings.rs`).
#[test]
fn every_all_leaving_else_the_checker_accepts_lowers() {
    let shapes: [(&str, String); 16] = [
        (
            "if-both-return",
            guard("if seen == 0 { return } else { return }"),
        ),
        (
            "if-both-goto",
            guard("if seen == 0 { goto S } else { goto S }"),
        ),
        (
            "nested-if",
            guard("if seen == 0 { if seen == 1 { return } else { return } } else { return }"),
        ),
        ("repeat-1", guard("repeat 1 { return }")),
        (
            "repeat-2-both-leave",
            guard("repeat 2 { if seen == 0 { return } else { return } }"),
        ),
        ("repeat-nested", guard("repeat 2 { repeat 1 { return } }")),
        ("repeat-kill", guard("repeat 1 { kill self }")),
        ("for-3", guard("for i in 0..3 { return }")),
        (
            "for-nested",
            guard("for i in 0..2 { for j in 0..2 { return } }"),
        ),
        (
            "for-if-else",
            guard("for i in 0..3 { if i == 1 { return } else { return } }"),
        ),
        ("loop", guard("loop { return }")),
        (
            "loop-nested-if",
            guard("loop { if seen == 0 { yield } else { return } }"),
        ),
        (
            "match",
            guard("match k {\n      0 => { return }\n      _ => { return }\n    }"),
        ),
        ("par", guard("par { return } with { return }")),
        ("race", guard("race { return } with { return }")),
        ("call", guard("away()")),
    ];
    let mut lowered = 0;
    for (name, text) in shapes {
        let text = if name == "call" {
            text.replace(
                "proc poke(p: Q?)",
                "proc away() { goto S }\nproc poke(p: Q?)",
            )
        } else {
            text
        };
        lowered += usize::from(accepted_lowers(&format!("rv239-else-{name}"), &text));
    }
    assert!(
        lowered >= 10,
        "only {lowered} of the all-leaving shapes reached the lowering: the checker refused the \
         rest, so this probe says little about the lowering's own checks"
    );
}

/// The shapes whose `else` reaches its end on some path. The checker
/// should refuse each (D-ELSE-MUST-LEAVE); a shape it accepts must still
/// not be silent about it here, so this probe records one that got
/// through, with the program, rather than passing quietly.
#[test]
fn every_falling_else_is_refused_by_one_of_the_two() {
    let shapes: [(&str, String); 10] = [
        ("empty", guard("")),
        ("if-no-else", guard("if seen == 0 { return }")),
        ("repeat-0", guard("repeat 0 { return }")),
        ("repeat-2-if", guard("repeat 2 { if seen == 0 { return } }")),
        ("repeat-2-break", guard("repeat 2 { break }")),
        ("for-empty", guard("for i in 0..0 { return }")),
        ("for-2-break", guard("for i in 0..2 { break }")),
        ("while", guard("while seen == 0 { return }")),
        ("loop-break", guard("loop { break }")),
        (
            "match-arm-falls",
            guard("match k {\n      0 => { return }\n      _ => { seen = 3 }\n    }"),
        ),
    ];
    for (name, text) in shapes {
        let parses = vec![ldh_syntax::check(&format!("rv239-fall-{name}.ldh"), &text)];
        let checked = ldh_check::check(&parses);
        if checked.runnable().is_some() {
            // The checker let it through: the lowering must refuse it, or
            // a program the interpreter leaves would fall into the code
            // after the guard on the ROM.
            match ldh_lower::lower(&checked) {
                Err(e) if e.to_string().contains("falls through") => {}
                Err(e) => panic!("rv239-fall-{name}: refused, but not for falling through: {e}"),
                Ok(_) => panic!(
                    "rv239-fall-{name}: a `guard let` `else` that reaches its end was lowered"
                ),
            }
        }
    }
}

/// The blocks a path from `entry` reaches, by the terminators alone (a
/// runtime-entered block is not a terminator's target, which is the point
/// of the `reach` calls this checks).
fn reached(blocks: &[Block], entry: BlockId) -> Vec<bool> {
    let mut seen = vec![false; blocks.len()];
    let mut work = vec![entry];
    while let Some(b) = work.pop() {
        if std::mem::replace(&mut seen[b], true) {
            continue;
        }
        match &blocks[b].term {
            Term::Goto(t) | Term::Yield { resume: t } => work.push(*t),
            Term::If {
                then, otherwise, ..
            } => work.extend([*then, *otherwise]),
            Term::ForPool { body, done, .. } | Term::ForNext { body, done, .. } => {
                work.extend([*body, *done])
            }
            Term::WaitUntil { cond, resume } => work.extend([*cond, *resume]),
            Term::WaitEdge { edge, resume } => work.extend([*edge, *resume]),
            Term::WaitTicks { resume, .. }
            | Term::WaitTicksOf { resume, .. }
            | Term::WaitBetween { resume, .. } => work.push(*resume),
            Term::Rejoin { join, .. } => work.push(*join),
            Term::Return | Term::End(_) | Term::GotoScene { .. } => {}
        }
    }
    seen
}

/// `continue` on every pass of a `repeat` whose body never falls out is
/// still a way to the block after it: the loop's head test runs again and
/// its count runs out. The `jumped` flag is what keeps that exit live; a
/// rule that closed the loop by its body alone would skip `seen = 7`.
///
/// A scene's script, where the blocks are in
/// `Program::scripts` and the entry is known: the continuation must be
/// reached by a path, since every pass of the `repeat` only continues.
#[test]
fn a_scene_repeat_all_of_whose_passes_continue_reaches_what_follows_it() {
    let text = format!(
        "{HEAD}scene S {{\n  repeat 2 {{\n    if k == 0 {{ continue }} else {{ goto B }}\n  }}\n  seen = 7\n  loop {{ yield }}\n}}\nscene B {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lower_text("rv239-scene-repeat-continue", &text)
        .unwrap_or_else(|e| panic!("a legal program is refused: {e}"));
    let script = p
        .scripts
        .iter()
        .find(|s| {
            s.blocks.iter().any(|b| {
                b.ops.iter().any(|op| {
                    matches!(
                        op,
                        Op::Copy {
                            src: Operand::Imm { value: 7, .. },
                            ..
                        }
                    )
                })
            })
        })
        .expect("the script with `seen = 7`");
    let at = script
        .blocks
        .iter()
        .position(|b| {
            b.ops.iter().any(|op| {
                matches!(
                    op,
                    Op::Copy {
                        src: Operand::Imm { value: 7, .. },
                        ..
                    }
                )
            })
        })
        .expect("the block of `seen = 7`");
    assert!(
        reached(&script.blocks, script.entry)[at],
        "a path from the script's entry reaches `seen = 7`: the repeat's every pass continues, \
         so the head's count runs out and the loop exits"
    );
}

/// The same for a `for` over a folded range: every pass `continue`s, so
/// the range's step and head test run and the exit is reached.
#[test]
fn a_range_all_of_whose_passes_continue_reaches_what_follows_it() {
    let text = format!(
        "{HEAD}scene S {{\n  for i in 0..2 {{\n    if k == 0 {{ continue }} else {{ goto B }}\n  }}\n  seen = 7\n  loop {{ yield }}\n}}\nscene B {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lower_text("rv239-range-continue", &text)
        .unwrap_or_else(|e| panic!("a legal program is refused: {e}"));
    let script = p
        .scripts
        .iter()
        .find(|s| {
            s.blocks.iter().any(|b| {
                b.ops.iter().any(|op| {
                    matches!(
                        op,
                        Op::Copy {
                            src: Operand::Imm { value: 7, .. },
                            ..
                        }
                    )
                })
            })
        })
        .expect("the script with `seen = 7`");
    let at = script
        .blocks
        .iter()
        .position(|b| {
            b.ops.iter().any(|op| {
                matches!(
                    op,
                    Op::Copy {
                        src: Operand::Imm { value: 7, .. },
                        ..
                    }
                )
            })
        })
        .expect("the block of `seen = 7`");
    assert!(
        reached(&script.blocks, script.entry)[at],
        "a path from the script's entry reaches `seen = 7`"
    );
}

// ---- 3016abd4: a crossing frame's value past offset 255 ----

/// `rv239_probes.rs` in ldh-oracle's `FAR` proves the ROM agrees on a
/// two-byte value at offset 508 of a crossing task frame. This checks the
/// probe reaches the shape it means to: the frame really is past a page,
/// and an `Ind` read of a two-byte value at an offset past 255 goes
/// through a pointer the emitter carries (a frame that fits the page
/// would make that ROM probe prove nothing).
#[test]
fn a_crossing_frames_far_two_byte_read_goes_through_a_carried_pointer() {
    let text = "game Rv239Far { target: dmg, edition: 1 }
record Wide2 { pad: u8[508], z: u16 = 3 }
var src: Wide2
var got: u16 = 0

proc poke(inout w: Wide2) {
  w.z = 700
}

task deep(w: Wide2) {
  var mine: Wide2 = w
  got = w.z
  yield
  poke(&mine)
  got = got + mine.z
  yield
}

scene S {
  every frame {
    src.z +%= 1
    await deep(src)
  }
  loop { yield }
}
start S
";
    let p = lower_text("rv239-far", text).unwrap_or_else(|e| panic!("refused: {e}"));
    let frames: Vec<_> = p
        .memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wTask"))
        .collect();
    assert!(!frames.is_empty(), "the task's frame");
    for f in &frames {
        assert!(f.bytes > 256, "{} is {} bytes", f.name, f.bytes);
        assert_eq!(f.address % 256, 0, "{} is not page-aligned", f.name);
    }
    let far = |o: &Operand| {
        matches!(o, Operand::Ind { ptr, offset, ty }
            if *offset >= 256 && ty.bytes() == 2 && p.crossing.contains(ptr))
    };
    let mut reads = 0;
    for op in p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
    {
        match op {
            Op::Copy { src, dst } | Op::Bin { a: src, dst, .. } => {
                reads += usize::from(far(src) || far(dst));
            }
            _ => {}
        }
    }
    assert!(
        reads > 0,
        "no two-byte value at an `Ind` offset past 255 through a crossing pointer: {:?}",
        p.crossing
    );
}

// ---- 74dacba7: the wide run's exact room is legal ----
const NARROW: &str = "a saved text's glyphs into a narrower text place (05 ▸ Save/SRAM)";

/// A frame is now let past a page, and nothing bounds how far: `place`
/// moves an item wider than the WRAM half to the half's start, so a frame
/// past half of WRAM would name bytes past `$DFFF` (echo RAM). The
/// program must be refused, not laid out there.
#[test]
fn a_frame_wider_than_wrams_second_half_is_refused() {
    let zeros = vec!["0"; 4200].join(", ");
    let text = format!(
        "game Rv239Huge {{ target: dmg, edition: 1 }}
var seen: u8 = 0
proc huge() {{
  var big: u8[4200] = [{zeros}]
  seen = 1
}}
scene S {{
  huge()
  loop {{ yield }}
}}
start S
"
    );
    match lower_text("rv239-huge", &text) {
        Err(_) => {}
        Ok(p) => {
            let frames: Vec<_> = p
                .memory
                .symbols
                .iter()
                .filter(|s| s.name.starts_with("wFr"))
                .collect();
            panic!("a 4200-byte frame lowered, not refused: {frames:#?} (WRAM ends at $DFFF)");
        }
    }
}

/// 64 `u16` holes are 128 copy bytes and 65 are 130; 129 is the exact
/// room of the wide place's copy bytes (a descriptor's two, then 129).
/// A value laid out at 129 is the widest that fits, and each build site
/// must take it: a refusal one byte early would turn a legal program away.
#[test]
fn a_template_at_the_wide_runs_exact_room_lowers_at_every_build_site() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nrecord N { name: text, hp: u8 }\nvar party: N[2] saved\nvar lone: text = \"\" saved\n";
    // 64 `u16` holes then one `u8` hole: 129 copy bytes.
    let template = format!("{}{{m}}", "{x:1}".repeat(64));
    for site in [
        format!("party[0].name = \"{template}\""),
        format!("party[0] = N(name: \"{template}\", hp: 1)"),
        format!("lone = \"{template}\""),
    ] {
        let text = format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  let m: u8 = 1\n  {site}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        match lower_text("rv239-exact-room", &text) {
            Ok(p) => {
                // The template really is 129 copy bytes: the last copy
                // starts at 128 and is one byte wide (a `u8` hole).
                let end = p
                    .text_descs
                    .iter()
                    .flatten()
                    .filter_map(|piece| match piece {
                        ldh_ir::lir::DescPiece::CopyU8 { offset } => Some(offset + 1),
                        ldh_ir::lir::DescPiece::CopyU16 { offset, .. } => Some(offset + 2),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(0);
                assert_eq!(
                    end, 129,
                    "`{site}`: the template's copies end at {end} bytes, not the 129 this probe means"
                );
            }
            Err(e) => {
                panic!("129 copy bytes is the wide run's exact room, and `{site}` refuses: {e}")
            }
        }
    }
}

/// The control one byte past it: 65 `u16` holes are 130 copy bytes, which
/// no wide place holds, and both sites refuse by the copy sites' name.
#[test]
fn a_template_one_byte_past_the_wide_run_refuses_by_name() {
    const HEAD: &str = "game P { target: dmg, edition: 1, sram: 8192 }\nrecord N { name: text, hp: u8 }\nvar party: N[2] saved\n";
    let template = "{x:1}".repeat(65);
    for site in [
        format!("party[0].name = \"{template}\""),
        format!("party[0] = N(name: \"{template}\", hp: 1)"),
    ] {
        let text = format!(
            "{HEAD}scene S {{\n  let x: u16 = 300\n  {site}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        let e = lower_text("rv239-past-room", &text)
            .err()
            .unwrap_or_else(|| panic!("`{site}` lowered a 130-copy-byte value"));
        assert!(
            e.to_string().contains(NARROW),
            "the refusal names the width: {e}"
        );
    }
}
