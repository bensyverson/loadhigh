//! Question 812 (b): the write queue's fill record on the ROM (ldh-gb
//! queue.asm ▸ QAppendFill and the fill copier), before any lowering
//! emits one. The ROM is built from a program whose tick 1 queues one
//! text, and its assembly is changed so that call queues the whole
//! hardware map as 32 fills of one byte instead; the interpreter runs the
//! same program with `clear(bg)` there, which it queues as the same 32
//! fills (ldh-target's `QueueRing`), so the two traces' `display` agree
//! tick for tick, and the ROM's map holds the byte in every cell once the
//! backlog has drained.

use gbcli_protocol::{Op, ReadArgs};
use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

const ON_ROM: &str = "game QFill { target: dmg, edition: 1 }\nvar k: u8 = 0\nscene Main allow tear {\n  wait 1\n  text \"A\" at (0, 0)\n  loop {\n    k += 1\n    wait 1\n  }\n}\nstart Main\n";

/// The byte every cell is filled with: no glyph's number, and not the
/// blank tile start-up leaves.
const FILL: u8 = 0x77;

/// Queues each of the hardware map's 32 rows as a fill of [`FILL`], in
/// place of the text's TextQueue; DE kept, as TextQueue keeps it.
fn probe() -> String {
    format!(
        "SECTION \"queue_fill probe\", ROM0\n\
FillProbe:\n\
\tpush de\n\
\tld de, $9800\n\
.row\n\
\tld a, ${FILL:02X}\n\
\tld b, 32\n\
\tcall QAppendFill\n\
\tld a, d\n\
\tcp $9C\n\
\tjr nz, .row\n\
\tpop de\n\
\tret\n"
    )
}

#[test]
fn a_whole_map_of_fills_drains_as_the_interpreters_clear_and_lands_every_cell() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let name = "qfill";
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), ON_ROM)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    assert_eq!(asm.matches("call TextQueue").count(), 1, "one text");
    assert!(asm.contains("DEF QUEUE EQU 1"), "a queue");
    let asm = asm
        .replace("DEF QUEUE EQU 1", "DEF QUEUE EQU 1\nDEF QUEUE_FILL EQU 1")
        .replace("call TextQueue", "call FillProbe")
        + &probe();
    let work = workdir("queue-fill", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input {
        ticks: 12,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let on_rom = run_rom(&mut serve, &plan, &input).expect("the ROM runs");

    let backlog: Vec<u32> = on_rom
        .iter()
        .map(|r| r.display.expect("display").backlog.visible)
        .collect();
    assert_eq!(backlog[1], 1036, "8 + 32 × 37 less one drain: {backlog:?}");
    assert_eq!(backlog[11], 0, "drained: {backlog:?}");

    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
        rom: String::new(),
    };
    let twin = ON_ROM.replace("text \"A\" at (0, 0)", "clear(bg)");
    let v = compare(&interpret(&c, &twin), &on_rom, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");

    let reads = (0..1024u16)
        .map(|i| format!("u8[${:04X}]", 0x9800 + i))
        .collect();
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .expect("the map's bytes");
    let wrong: Vec<String> = body
        .reads
        .expect("reads")
        .into_iter()
        .enumerate()
        .filter(|(_, r)| r.value != Some(i64::from(FILL)))
        .map(|(i, r)| format!("${:04X}={:?}", 0x9800 + i, r.value))
        .collect();
    assert!(wrong.is_empty(), "cells not filled: {wrong:?}");
}
