//! Leaf GjOO2A (06 ▸ Banking; patterns.md Errata 100): ldh-gb's bank plan
//! on sizes given by hand, as a measuring build's `.map` would give them,
//! and the banked assembly's shape. No gbcli: banks_rom.rs builds.

use std::collections::BTreeSet;

use ldh_gb::{BANK_BYTES, Banked, Place, TRAMPOLINE_BYTES, Unit};
use ldh_ir::lir::Program;

/// `source` checked and lowered, with no optimization pass (so a `proc`
/// stays a routine).
fn lowered(source: &str) -> Program {
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

/// An rgblink `.map` listing every ROM section of `banked`, each of the
/// bytes `size` gives its name (in one bank: the plan reads sizes only).
fn map(banked: &Banked, size: impl Fn(&str) -> u32) -> String {
    let mut out = String::from("SUMMARY:\n\nROMX bank #1:\n");
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        if line.contains("WRAM") || line.contains("HRAM") {
            continue;
        }
        let name = line.split('"').nth(1).unwrap();
        out.push_str(&format!(
            "\tSECTION: $4000-$4000 (${:04x} bytes) [\"{name}\"]\n",
            size(name)
        ));
    }
    out.push_str("\nWRAM0 bank #0:\n\tSECTION: $c000-$c0ff ($0100 bytes) [\"p.ldh:1:state\"]\n");
    out
}

/// The unit a section of `banked` holds.
fn unit(banked: &Banked, name: &str) -> Option<Unit> {
    banked
        .units
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, u)| *u)
}

/// The script of `p` named `name`.
fn script(p: &Program, name: &str) -> usize {
    p.scripts.iter().position(|s| s.name == name).unwrap()
}

const TWO: &str = r"game Two { target: dmg, edition: 1 }
let A: u8[4] = [1, 2, 3, 4]
let B: u8[4] = [5, 6, 7, 8]
var x: u8 = 0
var i: u8 = 0
proc bump(n: u8) {
  x += n
}
actor K 8x8 {
  every frame { x += 1 }
}
actor L 8x8 {
  every frame { x += 2 }
}
scene One {
  spawn K()
  spawn L()
  loop {
    x = A[i % 4]
    bump(1)
    i += 1
    if i == 4 { goto Two }
    yield
  }
}
scene Two {
  spawn K()
  loop {
    x = B[i % 4]
    bump(2)
    i += 1
    yield
  }
}
start One
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_maps_rom_sections_sizes_are_read_by_name() {
    let m = "SUMMARY:\n\nROM0 bank #0:\n\tSECTION: $0100-$014f ($0050 bytes) [\"runtime.asm:20:header\"]\n\tSECTION: $0000 ($0000 bytes) [\"g.ldh:5:S dispatch\"]\n\nROMX bank #3:\n\tSECTION: $4000-$4001 ($0002 bytes) [\"g.ldh:3:S.main\"]\n\nWRAM0 bank #0:\n\tSECTION: $c000-$c0ff ($0100 bytes) [\"g.ldh:1:state\"]\n\nHRAM bank #0:\n\tSECTION: $ff80-$ff80 ($0001 byte) [\"runtime.asm:52:hram\"]\n";
    let s = ldh_gb::section_sizes(m);
    assert_eq!(s.get("runtime.asm:20:header"), Some(&0x50));
    assert_eq!(s.get("g.ldh:5:S dispatch"), Some(&0));
    assert_eq!(s.get("g.ldh:3:S.main"), Some(&2));
    assert_eq!(s.get("g.ldh:1:state"), None);
    assert_eq!(s.get("runtime.asm:52:hram"), None);
}

/// A kind both scenes hold runs in both: its script's scenes are both;
/// a kind one scene holds, and each scene's own script, run in one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scripts_scenes_are_its_owners() {
    let p = lowered(TWO);
    let scenes = ldh_gb::script_scenes(&p);
    assert_eq!(scenes[script(&p, "K.every frame")].len(), 2);
    assert_eq!(
        scenes[script(&p, "L.every frame")]
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![0]
    );
    assert_eq!(
        scenes[script(&p, "Two.main")]
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![1]
    );
}

/// The measuring assembly gives each script, routine, table and scene
/// walk (Errata 431) a section of its own, floats every one in ROMX, and calls every routine through
/// its trampoline; the unbanked assembly has none of the banking words.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_measuring_assembly_floats_each_unit_alone() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let units: Vec<Unit> = banked.units.iter().map(|(_, u)| *u).collect();
    assert_eq!(
        units.len(),
        p.scripts.len() + p.routines.len() + p.tables.len() + p.scenes.len()
    );
    for (name, _) in &banked.units {
        let line = banked
            .asm
            .lines()
            .find(|l| l.starts_with(&format!("SECTION \"{name}\"")))
            .unwrap();
        assert!(line.ends_with(", ROMX"), "{line}");
    }
    assert!(banked.asm.contains("\tcall Far0\n"));
    assert!(banked.asm.contains("\tcall FarRead\n"));
    let plain = ldh_gb::emit(&p).unwrap();
    for word in ["hCurBank", "FarRead", "Far0", "rROMB0"] {
        assert!(!plain.contains(word), "{word} in the unbanked assembly");
    }
}

/// Small units: the shared kind's script goes to ROM0, each scene's own
/// scripts and the table only it reads share the scene's bank, the
/// routine goes to ROM0 (called directly), and the placed assembly says
/// so, each scene's start switching its bank in.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_small_units_keep_each_scenes_working_set_together() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, |_| 100)).unwrap();
    assert_eq!(
        plan.place(Unit::Script(script(&p, "K.every frame"))),
        Place::Rom0
    );
    let (b1, b2) = (plan.scene_banks[0], plan.scene_banks[1]);
    assert_eq!(
        plan.place(Unit::Script(script(&p, "One.main"))),
        Place::Bank(b1)
    );
    assert_eq!(
        plan.place(Unit::Script(script(&p, "L.every frame"))),
        Place::Bank(b1)
    );
    assert_eq!(
        plan.place(Unit::Script(script(&p, "Two.main"))),
        Place::Bank(b2)
    );
    assert_eq!(plan.place(Unit::Table(0)), Place::Bank(b1));
    assert_eq!(plan.place(Unit::Table(1)), Place::Bank(b2));
    assert_eq!(plan.place(Unit::Routine(0)), Place::Rom0);
    assert!(!plan.far(0));
    let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
    assert!(!asm.contains("Far0"), "a ROM0 routine needs no trampoline");
    assert!(asm.contains(&format!(
        "SceneStart_1:\n\tld a, {b2}\n\tldh [hCurBank], a\n\tld [rROMB0], a\n"
    )));
    let one = banked
        .units
        .iter()
        .find(|(_, u)| *u == Unit::Script(script(&p, "One.main")))
        .unwrap();
    assert!(asm.contains(&format!("SECTION \"{}\", ROMX, BANK[{b1}]\n", one.0)));
}

/// With ROM0 full but for a few bytes, the shared kind's script does not
/// fit, so the two scenes holding it share one bank with it, and the
/// routine goes to that bank too, with a trampoline for ROM0's callers.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_shared_script_past_rom0_joins_its_scenes_in_one_bank() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let start_up = banked
        .asm
        .lines()
        .find(|l| l.starts_with("SECTION \"p.ldh:1:start-up\""))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .to_owned();
    // ROM0's other sections at 1 byte each; start-up fills all but 150
    // bytes beyond the headroom, the trampolines and the alignment.
    let others = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && !l.contains("RAM"))
        .count() as u32;
    let aligned = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && l.contains("ALIGN["))
        .count() as u32;
    let fill = BANK_BYTES - 150 - 256 - TRAMPOLINE_BYTES - 255 * aligned - others;
    let size = |name: &str| match unit(&banked, name) {
        Some(_) => 200,
        None if name == start_up => fill,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    assert_eq!(plan.scene_banks[0], plan.scene_banks[1], "{plan:?}");
    let b = Place::Bank(plan.scene_banks[0]);
    assert_eq!(plan.place(Unit::Script(script(&p, "K.every frame"))), b);
    assert!(plan.far(0), "{plan:?}");
    let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
    assert!(asm.contains("Far0:\n\tldh a, [hCurBank]\n\tpush af\n"));
    // The routine shares the scenes' bank, so their scripts call its
    // entry, not the trampoline (leaf SiXL77, design ▸ Step 4.1); off,
    // they call the trampoline, as before.
    assert_eq!(plan.place(Unit::Routine(0)), b, "{plan:?}");
    let entry = format!("\tcall S{}_B{}\n", p.scripts.len(), p.routines[0].entry);
    assert!(asm.contains(&entry), "{entry}");
    assert!(!asm.contains("\tcall Far0\n"));
    let off = ldh_gb::banks_with(ldh_gb::BankSwitches::OFF, || {
        ldh_gb::emit_banked(&p, &plan).unwrap()
    });
    assert!(off.contains("\tcall Far0\n"));
}

/// ROM0's fixed sections past 16 KB: D-ROM-OVERFLOW of bank 0, naming the
/// largest.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rom0_past_its_bank_is_an_overflow_of_bank_0() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(_) => 10,
        None if name.ends_with(":start-up") && name.starts_with("p.ldh") => 17_000,
        None => 1,
    };
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!(e.bank, 0);
    assert!(e.over > 600, "{e:?}");
    assert_eq!(e.contents[0].1, 17_000, "{e:?}");
}

/// One scene's own scripts past one bank: D-ROM-OVERFLOW of the bank they
/// would share, naming them and the scene.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scenes_scripts_past_a_bank_are_an_overflow() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let one = script(&p, "One.main");
    let l = script(&p, "L.every frame");
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Script(s)) if s == one || s == l => 9_000,
        Some(_) => 10,
        None => 1,
    };
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!(e.bank, 1);
    // One's walk (10 bytes) shares its bank (Errata 431).
    assert_eq!(e.over, 2 * 9_000 + 10 - BANK_BYTES);
    assert_eq!(e.group, "One");
    let names: Vec<&str> = e.contents.iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        names.contains(&"One.main") && names.contains(&"L.every frame"),
        "{e:?}"
    );
}

/// Tables past one bank together spill into the next, each whole.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tables_first_fit_and_open_banks_as_needed() {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Table(_)) => 12_000,
        Some(_) => 50,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    let (Place::Bank(a), Place::Bank(b)) = (plan.place(Unit::Table(0)), plan.place(Unit::Table(1)))
    else {
        panic!("{plan:?}");
    };
    assert_ne!(a, b);
    assert!(
        plan.used.iter().skip(1).all(|&u| u <= BANK_BYTES),
        "{plan:?}"
    );
}

/// The corpus programs the backend builds: the platformer, 01's Pong (its
/// tones reach std.sound's effect player), Sokoban, the scroller and the
/// adventure (its says in a variable font).
fn corpus() -> Vec<(&'static str, Program)> {
    let root = crate::support::repo();
    [
        ("plat", "fixtures/programs/plat.ldh"),
        ("pong01", "examples/pong/pong.ldh"),
        ("sokoban", "examples/sokoban/sokoban.ldh"),
        ("scroller", "examples/scroller/scroller.ldh"),
        ("adventure", "examples/adventure/adventure.ldh"),
    ]
    .into_iter()
    .map(|(name, path)| {
        let source = std::fs::read_to_string(root.join(path)).unwrap();
        let parses = vec![ldh_syntax::check(path, &source)];
        let checked = ldh_check::check(&parses);
        let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
        (name, crate::built_roms::optimized(lir))
    })
    .collect()
}

/// In the measuring assembly every routine is outside ROM0, so nothing
/// but its trampoline may name its entry: a direct `call` from ROM0 code
/// (std.sound's effect player, called by `SoundPublish` from the main
/// loop) would run whatever bank is mapped. Red before `SoundPublish`
/// called the effect player through its trampoline.
#[test]
fn only_a_routines_trampoline_names_its_entry_in_a_banked_game() {
    for (name, p) in corpus() {
        let banked = ldh_gb::emit_measuring(&p).unwrap();
        for (ri, r) in p.routines.iter().enumerate() {
            let entry = format!("S{}_B{}", p.scripts.len() + ri, r.entry);
            let mut section = "";
            for line in banked.asm.lines() {
                if line.starts_with("SECTION ") {
                    section = line;
                    continue;
                }
                let names = line
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .any(|w| w == entry);
                if names && !line.starts_with(&format!("{entry}:")) {
                    assert!(
                        section.contains(":trampolines\""),
                        "{name}: `{line}` names routine {} ({entry}) in {section}",
                        r.name
                    );
                }
            }
        }
    }
}

/// Every script in bank 2, every routine in bank 3, every table in bank
/// 4, every scene's bank 2: a plan under which bank 1 is never mapped.
fn past_bank_1(p: &Program) -> ldh_gb::BankPlan {
    let mut places = std::collections::BTreeMap::new();
    for s in 0..p.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    for r in 0..p.routines.len() {
        places.insert(Unit::Routine(r), Place::Bank(3));
    }
    for t in 0..p.tables.len() {
        places.insert(Unit::Table(t), Place::Bank(4));
    }
    ldh_gb::BankPlan {
        scene_banks: vec![2; p.scenes.len()],
        places,
        used: Vec::new(),
    }
}

/// The section lines of `asm` pinned to bank 1.
fn in_bank_1(asm: &str) -> Vec<&str> {
    asm.lines()
        .filter(|l| l.starts_with("SECTION ") && l.ends_with(", ROMX, BANK[1]"))
        .collect()
}

/// A banked game maps bank 1 only while a scene the plan put there is
/// current, so nothing it calls from every scene may sit there: placed
/// past bank 1, the corpus's banked assembly pins no section to it (rv160
/// F1: the scroller's spawn-points code, points.asm, stayed there, and
/// the plan charged it to ROM0). The unbanked layout keeps it in bank 1,
/// its bytes unchanged.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_banked_assembly_pins_no_section_to_bank_1() {
    for (name, p) in corpus() {
        let asm = ldh_gb::emit_banked(&p, &past_bank_1(&p)).unwrap();
        let pinned = in_bank_1(&asm);
        assert!(pinned.is_empty(), "{name}: {pinned:?}");
        let measuring = ldh_gb::emit_measuring(&p).unwrap().asm;
        let pinned = in_bank_1(&measuring);
        assert!(pinned.is_empty(), "{name} measuring: {pinned:?}");
        if name == "scroller" {
            let plain = ldh_gb::emit(&p).unwrap();
            assert!(
                plain.contains("\nSECTION \"points.asm:44:points\", ROMX, BANK[1]\n"),
                "the unbanked scroller's spawn-points code stays in bank 1"
            );
            assert!(
                asm.contains("\nSECTION \"points.asm:44:points\", ROM0\n"),
                "the banked scroller's spawn-points code goes to ROM0"
            );
        }
    }
}

/// TWO's measuring build sized so that ROM0 has `free` bytes left after
/// its fixed sections, headroom and alignment, before any trampoline:
/// every unit 200 bytes but its routine, `routine` bytes.
fn rom0_with_free(free: u32, routine: u32) -> Result<ldh_gb::BankPlan, ldh_gb::RomOverflow> {
    let p = lowered(TWO);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let fixed: Vec<&str> = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && !l.contains("RAM"))
        .filter(|l| {
            let name = l.split('"').nth(1).unwrap();
            unit(&banked, name).is_none() && !name.ends_with(":trampolines")
        })
        .collect();
    let aligned = fixed.iter().filter(|l| l.contains("ALIGN[")).count() as u32;
    let start_up = fixed
        .iter()
        .find(|l| l.starts_with("SECTION \"p.ldh:1:start-up\""))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .to_owned();
    let fill = BANK_BYTES - free - (fixed.len() as u32 - 1) - 255 * aligned - 256;
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Routine(_)) => routine,
        Some(_) => 200,
        None if name == start_up => fill,
        None => 1,
    };
    ldh_gb::plan_banks(&p, &banked, &map(&banked, size))
}

/// rv160 S1: a routine smaller than its trampoline costs ROM0 less where
/// it is than behind one, so ROM0 with room for it but not for a
/// trampoline is no overflow: the routine goes there.
#[test]
fn a_routine_smaller_than_a_trampoline_fits_rom0_with_no_room_for_one() {
    let plan = rom0_with_free(10, 5).unwrap();
    assert_eq!(plan.place(Unit::Routine(0)), Place::Rom0, "{plan:?}");
    assert!(plan.used[0] <= BANK_BYTES, "{plan:?}");
}

/// rv160 S1: a routine placed in ROM0 needs no trampoline, so the bytes
/// reserved for its trampoline are room for it.
#[test]
fn a_routine_may_use_its_own_trampolines_reserve_in_rom0() {
    let plan = rom0_with_free(40, 30).unwrap();
    assert_eq!(plan.place(Unit::Routine(0)), Place::Rom0, "{plan:?}");
    assert!(!plan.far(0));
    assert!(plan.used[0] <= BANK_BYTES, "{plan:?}");
}

/// `p`'s plan with ROM0's fixed sections 1 byte each but its start-up, which
/// fills all but `room` bytes, and every unit sized by `unit_bytes`. `room`
/// is ROM0's room for units past its fixed sections, headroom, alignment
/// and every routine's trampoline reserve (rv160 S1: a routine may use its
/// own reserve).
fn with_room(
    p: &Program,
    room: u32,
    unit_bytes: impl Fn(Unit) -> u32,
) -> Result<ldh_gb::BankPlan, ldh_gb::RomOverflow> {
    let banked = ldh_gb::emit_measuring(p).unwrap();
    let reserved: u32 = (0..p.routines.len())
        .map(|r| unit_bytes(Unit::Routine(r)).min(TRAMPOLINE_BYTES))
        .sum();
    let fixed: Vec<&str> = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && !l.contains("RAM"))
        .filter(|l| {
            let name = l.split('"').nth(1).unwrap();
            unit(&banked, name).is_none() && !name.ends_with(":trampolines")
        })
        .collect();
    let aligned = fixed.iter().filter(|l| l.contains("ALIGN[")).count() as u32;
    let start_up = fixed
        .iter()
        .find(|l| l.starts_with("SECTION \"p.ldh:1:start-up\""))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .to_owned();
    let fill = BANK_BYTES - room - reserved - (fixed.len() as u32 - 1) - 255 * aligned - 256;
    let size = |name: &str| match unit(&banked, name) {
        Some(u) => unit_bytes(u),
        None if name == start_up => fill,
        None => 1,
    };
    ldh_gb::plan_banks(p, &banked, &map(&banked, size))
}

/// The routine of `p` named `name`.
fn routine(p: &Program, name: &str) -> usize {
    p.routines
        .iter()
        .position(|r| r.name == name)
        .unwrap_or_else(|| panic!("no routine {name}"))
}

/// A hot routine is called four times a tick from an every-frame body; a
/// cold one once, from a press handler.
const HOT: &str = r"game Hot { target: dmg, edition: 1 }
var x: u8 = 0
proc cold(n: u8) { x +%= n }
proc hot(n: u8) { x +%= n }
actor K 8x8 {
  every frame {
    hot(1)
    hot(2)
    hot(3)
    hot(4)
  }
}
scene One {
  spawn K()
  on press a { cold(1) }
  loop {
    x +%= 1
    yield
  }
}
start One
";

/// The per-tick call weight decides ROM0, not size: the hot 40-byte routine
/// keeps it and the cold 100-byte one, which largest-first fills with
/// first, takes its trampoline (leaf lVjAuF; patterns.md Errata 409).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_hot_routine_keeps_rom0_over_a_colder_one_that_is_larger() {
    let p = lowered(HOT);
    let (hot, cold) = (routine(&p, "hot"), routine(&p, "cold"));
    assert!(hot != cold);
    // ROM0 has room for the cold routine (100, 20 of them its reserve) or
    // for the hot one (40), never both.
    let plan = with_room(&p, 85, |u| match u {
        Unit::Routine(r) if r == hot => 40,
        Unit::Routine(_) => 100,
        _ => 200,
    })
    .unwrap();
    assert_eq!(plan.place(Unit::Routine(hot)), Place::Rom0, "{plan:?}");
    assert!(plan.far(cold), "{plan:?}");
    assert!(!plan.far(hot), "{plan:?}");
}

/// A shared script's room is worth no M-cycles a tick, so a byte more ROM0
/// can never bank a routine it kept: the hot routine stays in ROM0 as the
/// room grows, and a shared script takes only what is left (leaf lVjAuF).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_byte_of_rom0_never_banks_a_routine_it_kept() {
    let p = lowered(SHARED);
    let hot = routine(&p, "hot");
    let mut before: Option<BTreeSet<usize>> = None;
    let mut last = None;
    for room in 0..=200u32 {
        let plan = with_room(&p, room, |u| match u {
            Unit::Routine(_) => 40,
            Unit::Script(_) => 60,
            _ => 200,
        })
        .unwrap();
        let rom0: BTreeSet<usize> = (0..p.routines.len())
            .filter(|&r| plan.place(Unit::Routine(r)) == Place::Rom0)
            .collect();
        if let Some(kept) = &before {
            assert!(
                kept.is_subset(&rom0),
                "room {room} banked {kept:?} -> {rom0:?}: {plan:?}"
            );
        }
        // A 40-byte routine needs 20 of ROM0 past its own reserve.
        if room >= 20 {
            assert!(rom0.contains(&hot), "room {room}: {plan:?}");
        }
        before = Some(rom0);
        last = Some(plan);
    }
    // The scripts still fill ROM0's leftovers: the hot routine's 20 bytes
    // and the shared script's 60 fit together.
    let plan = last.unwrap();
    assert_eq!(
        plan.place(Unit::Script(script(&p, "K.every frame"))),
        Place::Rom0,
        "{plan:?}"
    );
}

/// rv235 F1: ROM0's routine set must not shrink as its room grows. The
/// fix's pass stops at the first routine that does not fit, so the set is
/// a prefix of the order (weight per net byte, then weight, then bytes,
/// then index) and can only grow with room. The probe's boundary: `a` is
/// called ten times a tick and is 60 bytes (40 net), `b` and `c` nine
/// times and 25 (5 net), so `b` and `c` come first by value per byte. At
/// 39 bytes `a` does not fit and `b` and `c` do; at 40 the old pass let
/// `a` in and banked both, weight 10 to 18 banked (+288 M-cycles a tick
/// for one byte). Now `b` and `c` stay and `a` waits for room for all
/// three (50), so the banked weight is 10 at both and never rises.
const WEIGHED: &str = r"game Weighed { target: dmg, edition: 1 }
var x: u8 = 0
proc a(n: u8) { x +%= n }
proc b(n: u8) { x +%= n }
proc c(n: u8) { x +%= n }
actor K 8x8 {
  every frame {
    a(1)
    a(2)
    a(3)
    a(4)
    a(5)
    a(6)
    a(7)
    a(8)
    a(9)
    a(10)
    b(1)
    b(2)
    b(3)
    b(4)
    b(5)
    b(6)
    b(7)
    b(8)
    b(9)
    c(1)
    c(2)
    c(3)
    c(4)
    c(5)
    c(6)
    c(7)
    c(8)
    c(9)
  }
}
scene One {
  spawn K()
  loop { yield }
}
start One
";

#[test]
fn the_routine_fill_is_monotone_in_rom0s_room() {
    let p = lowered(WEIGHED);
    let (a, b, c) = (routine(&p, "a"), routine(&p, "b"), routine(&p, "c"));
    assert_eq!(
        p.routines.len(),
        3,
        "{:?}",
        p.routines.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    let sizes = |u: Unit| match u {
        Unit::Routine(r) if r == a => 60,
        Unit::Routine(_) => 25,
        _ => 200,
    };
    let at = |room: u32| -> BTreeSet<usize> {
        let plan = with_room(&p, room, sizes).unwrap();
        (0..p.routines.len())
            .filter(|&r| plan.place(Unit::Routine(r)) == Place::Rom0)
            .collect()
    };
    // The boundary: at 39 `a` does not fit and `b` and `c` do; at 40 `a`
    // still does not, and both stay.
    assert_eq!(at(39), BTreeSet::from([b, c]), "the premise: `a` banks");
    assert_eq!(at(40), BTreeSet::from([b, c]), "one byte more kept both");
    assert_eq!(at(49), BTreeSet::from([b, c]), "`a` needs 50");
    assert_eq!(at(50), BTreeSet::from([a, b, c]), "all three fit at 50");
    // Swept a byte at a time, the set never loses a routine, so the weight
    // banked never rises.
    let weight = |r: usize| if r == a { 10u32 } else { 9 };
    let mut before: Option<BTreeSet<usize>> = None;
    let mut last_banked = u32::MAX;
    for room in 0..=100 {
        let rom0 = at(room);
        let banked: u32 = (0..p.routines.len())
            .filter(|r| !rom0.contains(r))
            .map(weight)
            .sum();
        assert!(
            banked <= last_banked,
            "room {room} banks weight {banked}, up from {last_banked}"
        );
        if let Some(kept) = &before {
            assert!(
                kept.is_subset(&rom0),
                "room {room} banked a routine it kept: {kept:?} -> {rom0:?}"
            );
        }
        before = Some(rom0);
        last_banked = banked;
    }
}

/// rv235 F2: placing routines before the shared scripts is an accepted
/// trade — it can refuse a program whose units all fit. The shared
/// 300-byte `K.every frame` and the 300-byte `hog` routine fit ROM0's 700
/// together; at 350 `hog` takes the room, the shared script no longer
/// fits, its two scenes' family merges (9,000 + 9,000 + 300), and the
/// plan refuses with D-ROM-OVERFLOW although a valid plan exists (the
/// script in ROM0, `hog` behind its trampoline). No backtracking: the
/// trade buys routines the room a script cannot cost a tick
/// (patterns.md Errata 410; the refusal's shape is this test).
const HOG_MERGE: &str = r"game HogMerge { target: dmg, edition: 1 }
var x: u8 = 0
proc hog(n: u8) { x +%= n }
actor K 8x8 {
  every frame { x +%= 1 }
}
scene One {
  spawn K()
  hog(1)
  loop { yield }
}
scene Two {
  spawn K()
  loop { yield }
}
start One
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_routines_before_the_shared_scripts_can_refuse_a_program_that_fits() {
    let p = lowered(HOG_MERGE);
    let (one, two) = (script(&p, "One.main"), script(&p, "Two.main"));
    let shared = script(&p, "K.every frame");
    assert_eq!(
        ldh_gb::script_scenes(&p)[shared].len(),
        2,
        "the kind's script runs in both scenes"
    );
    let sizes = |u: Unit| match u {
        Unit::Routine(_) => 300,
        Unit::Script(s) if s == one || s == two => 9_000,
        Unit::Script(_) => 300,
        _ => 1,
    };
    // The shared script (300) and the routine (300) fit ROM0's 700 alone.
    assert!(with_room(&p, 700, sizes).is_ok(), "both fit ROM0");
    // At 350 only the routine fits; the script's scenes merge past a bank,
    // and the plan refuses where the family merge would not be needed if
    // the script had ROM0 and the routine a trampoline.
    let e = with_room(&p, 350, sizes).unwrap_err();
    assert_eq!(e.group, "One", "{e:?}");
    assert_eq!(e.bank, 1, "{e:?}");
}

/// Two scenes spawn the same kind, so its script is shared and a ROM0
/// candidate; its 60 bytes and the hot routine's 40 compete for ROM0.
const SHARED: &str = r"game Shared { target: dmg, edition: 1 }
var x: u8 = 0
proc hot(n: u8) { x +%= n }
actor K 8x8 {
  every frame {
    hot(1)
    hot(2)
  }
}
scene One {
  spawn K()
  loop {
    x +%= 1
    yield
  }
}
scene Two {
  spawn K()
  loop { yield }
}
start One
";

/// A game with a map, whose flag table is a page-aligned ROM0 section.
const MAPPED: &str = r#"game Mapped { target: dmg, edition: 1 }
tiles ts (a, b)
tileprops ts { solid: [b] }
map m cell 8 legend { 'a': a, 'b': b } """
ab
ba
"""
var x: u8 = 0
proc bump(n: u8) { x += n }
scene S {
  map m
  loop {
    bump(1)
    yield
  }
}
start S
"#;

/// `banked`'s measuring `.map` as the real linker writes it: every aligned
/// ROM0 section at its own page from `first_page`, the rest in ROMX.
fn map_with_aligned_in_rom0(
    banked: &Banked,
    first_page: u32,
    size: impl Fn(&str) -> u32,
) -> String {
    let mut rom0 = String::from("SUMMARY:\n\nROM0 bank #0:\n");
    let mut romx = String::from("\nROMX bank #1:\n");
    let mut page = first_page;
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        if line.contains("RAM") {
            continue;
        }
        let name = line.split('"').nth(1).unwrap();
        let bytes = size(name);
        if line.contains("ROM0, ALIGN[8]") {
            rom0.push_str(&format!(
                "\tSECTION: ${page:02x}00-${page:02x}{:02x} (${bytes:04x} bytes) [\"{name}\"]\n",
                bytes.saturating_sub(1)
            ));
            page += 1;
        } else {
            romx.push_str(&format!(
                "\tSECTION: $4000-$4000 (${bytes:04x} bytes) [\"{name}\"]\n"
            ));
        }
    }
    format!(
        "{rom0}{romx}\nWRAM0 bank #0:\n\tSECTION: $c000-$c0ff ($0100 bytes) [\"p.ldh:1:state\"]\n"
    )
}

/// The estimate counts the padding the map shows, not 255 bytes for every
/// aligned section: a page-aligned section's hole is only the gap below
/// it, and the real link fills it with the sections that fit (leaf zirPjv;
/// the rogue with a `show` band was refused by 204 bytes it did not
/// overflow by). MAPPED is sized to pass the old estimate's limit by 50.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_aligned_sections_cost_the_padding_the_map_shows() {
    let p = lowered(MAPPED);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let fixed: Vec<&str> = banked
        .asm
        .lines()
        .filter(|l| l.starts_with("SECTION ") && !l.contains("RAM"))
        .filter(|l| {
            let name = l.split('"').nth(1).unwrap();
            unit(&banked, name).is_none() && !name.ends_with(":trampolines")
        })
        .collect();
    let aligned = fixed.iter().filter(|l| l.contains("ALIGN[8]")).count() as u32;
    assert!(aligned >= 1, "MAPPED has no aligned section to test");
    let start_up = fixed
        .iter()
        .find(|l| l.starts_with("SECTION \"p.ldh:1:start-up\""))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .to_owned();
    let reserved = TRAMPOLINE_BYTES * p.routines.len() as u32;
    let fill = BANK_BYTES + 50 - reserved - (fixed.len() as u32 - 1) - 255 * aligned - 256;
    let size = |name: &str| match unit(&banked, name) {
        Some(_) => 200,
        None if name == start_up => fill,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map_with_aligned_in_rom0(&banked, 0, size));
    let plan = plan.unwrap_or_else(|e| panic!("{e:?}"));
    assert!(plan.used[0] <= BANK_BYTES, "{plan:?}");
    // A hole no section fills costs at most the worst case, never more.
    let holey = map_with_aligned_in_rom0(&banked, 2, size);
    let e = ldh_gb::plan_banks(&p, &banked, &holey).unwrap_err();
    assert_eq!((e.bank, e.over), (0, 50), "{e:?}");
    // The same sizes with the map giving the aligned sections no address
    // keep the worst-case padding, so the fallback still refuses.
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!((e.bank, e.over), (0, 50), "{e:?}");
}
