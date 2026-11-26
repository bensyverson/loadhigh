//! Review rv241's probes of commit 7d3fa9b9: the bank plan's ROM0 routine
//! fill stops at the first routine that does not fit, in a fixed order of
//! the calls a tick per net byte (`ldh-gb/src/bank_plan.rs`; 06 ▸ Banking,
//! Revision 1303; patterns.md Errata 409 and 410). So the set placed is a
//! prefix of that order: it can only grow with ROM0's room, and no byte
//! another change frees or spends can bank a routine it kept (review
//! rv235 F1).
//!
//! ldh-gb carries no test target of its own, so this sits beside
//! `banks_plan.rs`, whose helpers it repeats: sizes come from a `.map` of
//! the measuring build with hand-written bytes, as that module's do.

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

/// An rgblink `.map` listing every ROM section of `banked`, each the bytes
/// `size` gives its name.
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

/// `p`'s plan with ROM0's fixed sections 1 byte each but its start-up, which
/// fills all but `room` bytes, and every unit sized by `unit_bytes`.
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

/// Four routines whose value per byte and whose weight disagree: `warm` is
/// called once a tick and needs 5 net bytes, `big_hot` three times and 80.
/// Plain weight order would fill `big_hot` first; value per byte puts the
/// two routines needing no net byte first, then `warm`, then `big_hot`.
/// Every proc takes a parameter, so the lowering makes it a K1 routine
/// rather than inlining it in place.
const PIN: &str = r"game Pin { target: dmg, edition: 1 }
var x: u8 = 0
proc free_hot(n: u8) { x +%= n }
proc free_cold(n: u8) { x +%= n }
proc warm(n: u8) { x +%= n }
proc big_hot(n: u8) { x +%= n }
actor K 8x8 {
  every frame {
    free_hot(1)
    free_cold(1)
    warm(1)
    big_hot(1)
    big_hot(2)
    big_hot(3)
  }
}
scene One {
  spawn K()
  loop { yield }
}
start One
";

/// The routines ROM0 holds at a given room, with the four sized by hand:
/// the two needing no net byte at 8 and 12, `warm` at 25 (5 net) and
/// `big_hot` at 100 (80 net).
fn kept_by_room(p: &Program) -> impl Fn(u32) -> BTreeSet<usize> + '_ {
    let (free_hot, free_cold, warm, big_hot) = (
        routine(p, "free_hot"),
        routine(p, "free_cold"),
        routine(p, "warm"),
        routine(p, "big_hot"),
    );
    let sizes = move |u: Unit| match u {
        Unit::Routine(r) if r == free_hot => 8,
        Unit::Routine(r) if r == free_cold => 12,
        Unit::Routine(r) if r == warm => 25,
        Unit::Routine(r) if r == big_hot => 100,
        Unit::Routine(_) => 40,
        _ => 200,
    };
    move |room: u32| {
        let plan = with_room(p, room, sizes).unwrap_or_else(|e| panic!("room {room}: {e:?}"));
        (0..p.routines.len())
            .filter(|&r| plan.place(Unit::Routine(r)) == Place::Rom0)
            .collect()
    }
}

/// The documented order, as boundaries: the two routines needing no net
/// byte always fit (their reserve is their size), `warm` joins as soon as
/// its 5 net bytes fit, and `big_hot` waits for all 85.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_value_per_byte_order_decides_rom0s_routines() {
    let p = lowered(PIN);
    assert_eq!(
        p.routines.len(),
        4,
        "{:?}",
        p.routines.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    let (free_hot, free_cold, warm, big_hot) = (
        routine(&p, "free_hot"),
        routine(&p, "free_cold"),
        routine(&p, "warm"),
        routine(&p, "big_hot"),
    );
    let at = kept_by_room(&p);
    assert_eq!(
        at(0),
        BTreeSet::from([free_hot, free_cold]),
        "a routine needing no net byte fits ROM0 with no room at all"
    );
    assert_eq!(
        at(4),
        BTreeSet::from([free_hot, free_cold]),
        "`warm` needs 5"
    );
    assert_eq!(
        at(5),
        BTreeSet::from([free_hot, free_cold, warm]),
        "`warm`'s 5 net bytes are kept ahead of `big_hot`'s weight of 3"
    );
    assert_eq!(
        at(84),
        BTreeSet::from([free_hot, free_cold, warm]),
        "`big_hot` needs all 85"
    );
    assert_eq!(
        at(85),
        BTreeSet::from([free_hot, free_cold, warm, big_hot]),
        "all four at 85"
    );
}

/// The same program swept a byte at a time: ROM0's set is a prefix of one
/// fixed order, so it never loses a routine as the room grows, and the
/// weight banked never rises.
#[test]
fn the_routine_fill_only_grows_with_rom0s_room() {
    let p = lowered(PIN);
    let weights: Vec<u32> = (0..p.routines.len())
        .map(|r| match p.routines[r].name.as_str() {
            "big_hot" => 3,
            "warm" | "free_hot" | "free_cold" => 1,
            other => panic!("unexpected routine {other}"),
        })
        .collect();
    let at = kept_by_room(&p);
    let mut before: Option<BTreeSet<usize>> = None;
    let mut last_banked = u32::MAX;
    for room in 0..=120 {
        let rom0 = at(room);
        let banked: u32 = (0..p.routines.len())
            .filter(|r| !rom0.contains(r))
            .map(|r| weights[r])
            .sum();
        assert!(
            banked <= last_banked,
            "room {room} banks weight {banked}, up from {last_banked}"
        );
        if let Some(kept) = &before {
            assert!(
                kept.is_subset(&rom0),
                "room {room} banked a routine it kept at a smaller room: {kept:?} -> {rom0:?}"
            );
        }
        before = Some(rom0);
        last_banked = banked;
    }
    assert_eq!(
        last_banked, 0,
        "the sweep reaches a room that holds all four"
    );
}

/// The refusal patterns.md Errata 410 restates, in its own shape: a 300-byte
/// routine, a 300-byte shared kind script and two 9,000-byte scene scripts.
/// The entry says they "build with 700 bytes of ROM0's room (all in ROM0)";
/// the two 9,000-byte scene scripts cannot be in 700 bytes of ROM0, and the
/// plan banks them, which is what lets the program build at 700 at all
/// (rv241 F2: the parenthetical, not the refusal).
const HOG: &str = r"game Hog { target: dmg, edition: 1 }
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
fn prerelease_the_700_byte_plan_banks_the_two_scene_scripts() {
    let p = lowered(HOG);
    let script = |name: &str| {
        p.scripts
            .iter()
            .position(|s| s.name == name)
            .unwrap_or_else(|| panic!("no script {name}"))
    };
    let (one, two, shared) = (
        script("One.main"),
        script("Two.main"),
        script("K.every frame"),
    );
    let sizes = |u: Unit| match u {
        Unit::Routine(_) => 300,
        Unit::Script(s) if s == one || s == two => 9_000,
        Unit::Script(_) => 300,
        _ => 1,
    };
    let plan = with_room(&p, 700, sizes).expect("both fit ROM0");
    assert_eq!(
        plan.place(Unit::Script(shared)),
        Place::Rom0,
        "the 300-byte shared script is in ROM0: {plan:?}"
    );
    for (name, s) in [("One.main", one), ("Two.main", two)] {
        assert!(
            matches!(plan.place(Unit::Script(s)), Place::Bank(_)),
            "the 9,000-byte {name} is in a bank, not ROM0: {plan:?}"
        );
    }
}
