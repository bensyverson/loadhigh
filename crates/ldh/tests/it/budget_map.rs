//! Leaf NL5BTy (07 ▸ Verbs, `ldh budget`; 06 ▸ Budgets): ldh-gb's budget
//! model, with no gbcli. A ROM's bytes by bank and by class, and its WRAM
//! and HRAM, read from an rgblink `.map`; the bank switches a banked
//! game's assembly makes, each site's cost counted from the instruction
//! timings of the code that switches.

use std::collections::BTreeMap;

use ldh_gb::{
    BudgetClass, ClassBytes, FAR_COPY_BYTE_M, FAR_COPY_M, FAR_READ_BYTE_M, FAR_READ_M,
    NEAR_READ_BYTE_M, Place, SCENE_BANK_M, Switch, TRAMPOLINE_M, Unit, budget_class, map_use,
    switch_sites,
};

/// A map of two ROM banks, both RAM kinds, a union and a zero-size
/// section, in rgblink's shape.
const MAP: &str = "SUMMARY:
\tROM0: 96 bytes used / 16288 free
\tROMX: 18 bytes used / 16366 free in 1 bank
\tWRAM0: 1172 bytes used / 2924 free
\tWRAMX: 16 bytes used / 4080 free in 1 bank
\tHRAM: 5 bytes used / 122 free

ROM0 bank #0:
\tSECTION: $0000 ($0000 bytes) [\"g.ldh:5:S dispatch\"]
\tSECTION: $0100-$014f ($0050 bytes) [\"runtime.asm:21:header\"]
\tSECTION: $0150-$0157 ($0008 bytes) [\"g.ldh:1:sprite tiles\"]
\t         $0150 = SpriteTiles
\tSECTION: $0158-$015b ($0004 bytes) [\"g.ldh:1:text\"]
\tSECTION: $015c-$015e ($0003 bytes) [\"g.ldh:1:map table\"]
\tSECTION: $015f-$015f ($0001 byte) [\"g.ldh:1:constant arrays\"]
\tEMPTY: $0160-$3fff ($3ea0 bytes)
\tTOTAL EMPTY: $3fa0 bytes
ROMX bank #1:
\tSECTION: $4000-$4011 ($0012 bytes) [\"g.ldh:3:S.main\"]
\tEMPTY: $4012-$7fff ($3fee bytes)
\tTOTAL EMPTY: $3fee bytes
WRAM0 bank #0:
\tSECTION: $c000-$c013 ($0014 bytes) [\"g.ldh:1:state\"]
\tSECTION: $c100-$c4ff ($0400 bytes) [\"g.ldh:1:hardware layer wQueue\"]
\tSECTION: $c500-$c57f ($0080 bytes) [\"g.ldh:1:scene union\"]
\tTOTAL EMPTY: $0aec bytes
WRAMX bank #1:
\tSECTION: $d000-$d00f ($0010 bytes) [\"g.ldh:1:state hi\"]
\tTOTAL EMPTY: $0ff0 bytes
HRAM bank #0:
\tSECTION: $ff80-$ff84 ($0005 bytes) [\"runtime.asm:66:hram\"]
\tTOTAL EMPTY: $007a bytes
";

#[test]
fn sections_class_as_code_tables_tiles_text_or_maps() {
    assert_eq!(budget_class("g.ldh:1:sprite tiles"), BudgetClass::Tiles);
    assert_eq!(budget_class("g.ldh:1:text"), BudgetClass::Text);
    for m in [
        "g.ldh:1:map table",
        "g.ldh:1:map flags 0",
        "g.ldh:1:map flags 3#2",
        "g.ldh:1:stream maps",
        "g.ldh:1:camera bounds",
    ] {
        assert_eq!(budget_class(m), BudgetClass::Maps, "{m}");
    }
    for t in [
        "g.ldh:1:sprite ball",
        "g.ldh:1:constant arrays",
        "g.ldh:1:constant records",
        "g.ldh:1:ring descriptors",
        "g.ldh:1:animation tables",
        "g.ldh:1:table 4",
    ] {
        assert_eq!(budget_class(t), BudgetClass::Tables, "{t}");
    }
    for c in [
        "g.ldh:3:S0.main",
        "g.ldh:9:text walk",
        "g.ldh:1:scene picture",
        "g.ldh:1:trampolines",
        "banks.asm:14:far read",
        "runtime.asm:21:header",
    ] {
        assert_eq!(budget_class(c), BudgetClass::Code, "{c}");
    }
}

/// The two map tables rom_class called code (the refusal's split): each is
/// data, so a `rom: 32k` refusal now counts it under tables.
#[test]
fn rom_class_counts_the_camera_bounds_and_stream_maps_as_tables() {
    for t in ["g.ldh:1:camera bounds", "g.ldh:1:stream maps"] {
        assert_eq!(ldh_gb::rom_class(t), ldh_gb::RomClass::Tables, "{t}");
    }
}

/// The save record's header and table (ldh-gb saves.rs) are data.
#[test]
fn rom_class_counts_the_save_record_as_tables() {
    assert_eq!(
        ldh_gb::rom_class("g.ldh:1:save record"),
        ldh_gb::RomClass::Tables
    );
}

#[test]
fn map_use_reads_each_bank_by_class_and_the_ram_regions() {
    let u = map_use(MAP, 8192, 127).expect("a map with ROM banks");
    assert_eq!(u.rom.len(), 2);
    let b0 = &u.rom[0];
    assert_eq!((b0.bank, b0.used, b0.capacity), (0, 96, 16384));
    assert_eq!(
        b0.classes,
        ClassBytes {
            code: 0x50,
            tables: 1,
            tiles: 8,
            text: 4,
            maps: 3,
        }
    );
    let b1 = &u.rom[1];
    assert_eq!((b1.bank, b1.used, b1.capacity), (1, 18, 16384));
    assert_eq!(b1.classes.code, 18);
    assert_eq!(u.rom_classes().total(), 96 + 18);
    assert_eq!(u.wram.used, 0x14 + 0x400 + 0x80 + 0x10);
    assert_eq!(u.wram.capacity, 8192);
    assert_eq!(
        u.wram.sections[0],
        ("g.ldh:1:hardware layer wQueue".to_owned(), 0x400),
        "largest first"
    );
    assert_eq!(u.wram.sections.len(), 4);
    assert_eq!((u.hram.used, u.hram.capacity), (5, 127));
    assert_eq!(map_use("SUMMARY:\n", 8192, 127), None);
}

/// rgblink's summary is its own sum; the sections must add up to it.
#[test]
fn map_use_agrees_with_the_maps_summary() {
    let u = map_use(MAP, 8192, 127).unwrap();
    let s = ldh_gb::map_summary(MAP);
    assert_eq!(s.get("ROM0"), Some(&u.rom[0].used));
    assert_eq!(s.get("ROMX"), Some(&u.rom[1].used));
    assert_eq!(
        s.get("WRAM0").copied().unwrap_or(0) + s.get("WRAMX").copied().unwrap_or(0),
        u.wram.used
    );
    assert_eq!(s.get("HRAM"), Some(&u.hram.used));
}

/// A flat 32 KB link (`rgblink -t`, a `rom: 32k` game past ROM0) lists
/// one ROM0 bank of 32 KB: its capacity is what the map says.
#[test]
fn a_flat_rom0_is_as_big_as_its_map_says() {
    let map = "SUMMARY:\n\tROM0: 20000 bytes used / 12768 free\n\nROM0 bank #0:\n\tSECTION: $0000-$4e1f ($4e20 bytes) [\"g.ldh:3:S.main\"]\n\tTOTAL EMPTY: $31e0 bytes\n";
    let u = map_use(map, 8192, 127).unwrap();
    assert_eq!((u.rom[0].used, u.rom[0].capacity), (20000, 32768));
}

const HAND: &str = r"game Hand { target: dmg, edition: 1 }
let A: u16[8] = [11, 22, 33, 44, 55, 66, 77, 88]
let B: u8[4] = [9, 8, 7, 6]
var i: u8 = 0
var got: u16 = 0
var low: u8 = 0
var calls: u8 = 0
proc bump(n: u8) {
  calls += n
  low = B[calls % 4]
}
scene One {
  loop {
    got = A[i % 8]
    bump(1)
    i += 1
    if i == 6 { goto Two }
    yield
  }
}
scene Two {
  loop {
    got = A[(i + 3) % 8]
    bump(2)
    i += 1
    if i == 13 {
      i = 0
      goto One
    }
    yield
  }
}
start One
";

/// HAND lowered with no passes (so `bump` stays a routine), and banked
/// by hand: One in bank 2, Two in bank 3, `bump` in bank 4, the tables in
/// bank 5.
fn hand_asm() -> (ldh_ir::lir::Program, String) {
    let parses = vec![ldh_syntax::check("hand.ldh", HAND)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("HAND lowers");
    let mut places = BTreeMap::new();
    for (s, script) in lir.scripts.iter().enumerate() {
        let bank = match script.owner {
            ldh_ir::lir::ScriptOwner::Scene(0) => 2,
            _ => 3,
        };
        places.insert(Unit::Script(s), Place::Bank(bank));
    }
    let bump = lir.routines.iter().position(|r| r.name == "bump").unwrap();
    places.insert(Unit::Routine(bump), Place::Bank(4));
    for n in 0..lir.tables.len() {
        places.insert(Unit::Table(n), Place::Bank(5));
    }
    let plan = ldh_gb::BankPlan {
        scene_banks: vec![2, 3],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&lir, &plan).expect("banked assembly");
    (lir, asm)
}

#[test]
fn switch_sites_lists_scene_starts_trampoline_calls_and_far_reads() {
    let (lir, asm) = hand_asm();
    let sites = switch_sites(&lir, &asm);
    let scene_starts: Vec<_> = sites
        .iter()
        .filter_map(|s| match &s.switch {
            Switch::SceneStart { scene } => Some(scene.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(scene_starts, ["One", "Two"], "{sites:#?}");
    let calls: Vec<_> = sites
        .iter()
        .filter(|s| matches!(&s.switch, Switch::Trampoline { routine } if routine == "bump"))
        .collect();
    assert_eq!(calls.len(), 2, "one call site in each scene: {sites:#?}");
    assert!(calls.iter().all(|s| s.sites == 1));
    assert!(
        calls.iter().any(|s| s.section.ends_with(":One.main")),
        "{calls:#?}"
    );
    assert!(
        calls.iter().any(|s| s.section.ends_with(":Two.main")),
        "{calls:#?}"
    );
    // A is read as u16 in each scene, B as u8 in bump.
    let reads = |bytes: u8, owner: &str| {
        sites
            .iter()
            .filter(|s| s.switch == Switch::FarRead { bytes } && s.section.ends_with(owner))
            .map(|s| s.sites)
            .sum::<u32>()
    };
    assert_eq!(reads(2, ":One.main"), 1, "{sites:#?}");
    assert_eq!(reads(2, ":Two.main"), 1, "{sites:#?}");
    assert_eq!(reads(1, ":bump"), 1, "{sites:#?}");
    // An unbanked program switches nothing.
    let flat = ldh_gb::emit(&lir).unwrap();
    assert!(switch_sites(&lir, &flat).is_empty());
}

#[test]
fn each_switch_costs_its_counted_cycles() {
    assert_eq!(
        Switch::SceneStart { scene: "S".into() }.cost_m(),
        SCENE_BANK_M
    );
    let t = Switch::Trampoline {
        routine: "r".into(),
    };
    assert_eq!((t.cost_m(), t.over_m()), (TRAMPOLINE_M, TRAMPOLINE_M));
    let r = Switch::FarRead { bytes: 4 };
    assert_eq!(r.cost_m(), FAR_READ_M + 4 * FAR_READ_BYTE_M);
    assert_eq!(r.over_m(), r.cost_m() - 4 * NEAR_READ_BYTE_M);
}

/// M-cycles of each instruction the switching code uses (Pan Docs ▸ CPU
/// instruction set; `jr nz` taken).
fn timing(op: &str) -> u32 {
    let op = op.trim();
    let first = op.split([' ', ',']).next().unwrap_or("");
    match op {
        "push af" => 4,
        "pop af" => 3,
        "ret" => 4,
        "inc c" | "dec b" | "dec c" | "ld c, a" | "ld a, c" | "ld b, a" | "ld a, b" => 1,
        "ld a, [hl+]" | "ldh [c], a" | "ld [de], a" | "inc de" => 2,
        "push bc" => 4,
        "pop bc" => 3,
        _ if op.starts_with("ldh a, [") || op.starts_with("ldh [") => 3,
        _ if op.starts_with("ld [") => 4,
        _ if first == "call" => 6,
        _ if op.starts_with("jr nz") => 3,
        // ld r, n8
        _ if op.starts_with("ld a, ") || op.starts_with("ld b, ") || op.starts_with("ld c, ") => 2,
        _ => panic!("no timing for `{op}`"),
    }
}

/// The instructions of `label`'s body in `asm`, to its `ret`.
fn body<'a>(asm: &'a str, label: &str) -> Vec<&'a str> {
    let mut lines = asm.lines().skip_while(|l| l.trim() != label);
    lines.next().expect("the label");
    let mut out = Vec::new();
    for l in lines {
        let l = l.split(';').next().unwrap_or("").trim();
        if l.is_empty() || l.starts_with('.') {
            continue;
        }
        out.push(l);
        if l == "ret" {
            break;
        }
    }
    out
}

/// The figures are the instructions' own: a trampoline is its 36 M over a
/// direct call, a scene start's switch 9 M, and `FarRead` 41 M plus 12 M
/// a byte, caller's share included, against 2 M a byte unbanked.
#[test]
fn the_cycle_figures_are_counted_from_the_switching_code() {
    let (lir, asm) = hand_asm();
    let bump = lir.routines.iter().position(|r| r.name == "bump").unwrap();
    let tramp: u32 = body(&asm, &format!("Far{bump}:"))
        .iter()
        .map(|op| timing(op))
        .sum();
    // Over a direct call: the trampoline's own instructions, its call of
    // the routine and its ret included, each the caller's call stands for.
    assert_eq!(tramp, TRAMPOLINE_M);
    let start = body(&asm, "SceneStart_0:");
    assert_eq!(
        &start[..3],
        ["ld a, 2", "ldh [hCurBank], a", "ld [rROMB0], a"]
    );
    assert_eq!(
        start[..3].iter().map(|op| timing(op)).sum::<u32>(),
        SCENE_BANK_M
    );
    let banks = include_str!("../../../ldh-gb/src/banks.asm");
    let far: Vec<&str> = body(banks, "FarRead::");
    let (loop_ops, fixed): (Vec<&str>, Vec<&str>) = {
        let at = far.iter().position(|op| *op == "ld a, [hl+]").unwrap();
        let end = far.iter().position(|op| op.starts_with("jr nz")).unwrap();
        let looped = far[at..=end].to_vec();
        let rest = far[..at].iter().chain(&far[end + 1..]).copied().collect();
        (looped, rest)
    };
    let per_byte_loop: u32 = loop_ops.iter().map(|op| timing(op)).sum();
    let fixed: u32 = fixed.iter().map(|op| timing(op)).sum();
    // The caller: `ld a, BANK(..)`, `ld b, w`, `call FarRead`, then an
    // `ldh a, [hFar + i]` a byte; the last pass's `jr nz` falls through.
    let caller = 2 + 2 + 6;
    assert_eq!(caller + fixed - 1, FAR_READ_M);
    assert_eq!(per_byte_loop + 3, FAR_READ_BYTE_M);
    // Unbanked, a byte is one `ld a, [hl+]` (or `ld a, [hl]`).
    assert_eq!(timing("ld a, [hl+]"), NEAR_READ_BYTE_M);
}

const COPYING: &str = r"game Copying { target: dmg, edition: 1 }
let LONG: u8[600] = [for i in 0..600: (i % 251) as u8]
var long: u8[600]
var some: u8[600]
scene One {
  loop {
    for i in 0..600 { long[i] = LONG[i] }
    for i in 0..256 { some[i] = LONG[i] }
    yield
  }
}
start One
";

/// A banked block copy is a switch site of its own, with its bytes, and
/// its figures are the instructions' own: `FarCopy` and its caller's
/// `ld a, BANK(..)` and `call`, then 10 M a byte, which the unbanked loop
/// costs too.
#[test]
fn a_banked_block_copy_is_listed_and_costed_from_its_code() {
    let parses = vec![ldh_syntax::check("copying.ldh", COPYING)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("COPYING lowers");
    let plan = ldh_gb::BankPlan {
        scene_banks: vec![2],
        places: BTreeMap::from([
            (Unit::Script(0), Place::Bank(2)),
            (Unit::Table(0), Place::Bank(3)),
        ]),
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&lir, &plan).expect("banked assembly");
    let sites = switch_sites(&lir, &asm);
    let copies: Vec<u16> = sites
        .iter()
        .filter_map(|s| match s.switch {
            Switch::FarCopy { bytes } => Some(bytes),
            _ => None,
        })
        .collect();
    assert_eq!(copies, [600, 256], "{sites:#?}");
    // 47 M past the unbanked copy, which is 2 M past its bytes: `dec b`
    // and a `jr nz` not taken, less the inner loop's last `jr nz`.
    let copy = Switch::FarCopy { bytes: 600 };
    assert_eq!(copy.over_m(), 47);
    assert_eq!(copy.cost_m(), 49 + 600 * FAR_COPY_BYTE_M);
    assert_eq!(copy.over_m(), FAR_COPY_M);

    let far: Vec<&str> = body(include_str!("../../../ldh-gb/src/farcopy.asm"), "FarCopy::");
    let at = far.iter().position(|op| *op == "ld a, [hl+]").unwrap();
    let end = far.iter().position(|op| op.starts_with("jr nz")).unwrap();
    let a_byte: u32 = far[at..=end].iter().map(|op| timing(op)).sum();
    assert_eq!(a_byte, FAR_COPY_BYTE_M);
    // The unbanked loop ends in the same two instructions, so only what is
    // around the loop and its caller's `ld a, BANK(..)` and `call` are
    // over it.
    assert_eq!(far[end + 1..end + 3], ["dec b", "jr nz, .byte"]);
    let around: u32 = far[..at]
        .iter()
        .chain(&far[end + 3..])
        .map(|op| timing(op))
        .sum();
    assert_eq!(2 + 6 + around, FAR_COPY_M);
}

#[test]
fn a_layout_holds_its_banks_and_a_region_past_its_size_is_over() {
    use ldh_ir::lir::RomLayout;
    assert_eq!(ldh_gb::layout_banks(RomLayout::Mbc5), 256);
    assert_eq!(ldh_gb::layout_banks(RomLayout::Plain32k), 2);
    let mut u = map_use(MAP, 8192, 127).unwrap();
    assert_eq!(u.rom_used(), 96 + 18);
    assert!(!u.over(256));
    // The stack's bytes count against the WRAM.
    assert!(u.over(8192 - u.wram.used + 1));
    u.hram.used = 128;
    assert!(u.over(0));
    let mut u = map_use(MAP, 8192, 127).unwrap();
    u.rom[1].used = 16385;
    assert!(u.over(0));
}
