//! Leaf 2xlkxd, part 2 (patterns.md Errata 466): a loop copying a constant
//! array into work RAM is one block copy on the ROM, in a banked game
//! through `FarCopy`, which switches the table's bank in once. A game
//! placed by hand, its scene's script, its routine and its tables each in a
//! bank of their own, copies lengths either side of the loop's 256 from
//! both, at computed offsets, and goes on running in its own bank after.

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::lir::{Program, ScriptOwner};

use crate::banks_rom::{agrees, lowered};
use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// Copies of 600, 256, 257, 90 and 4 bytes, one of wider elements, one at
/// a constant place and the rest at computed ones, in a scene and a proc.
const COPIES: &str = r"game BlockCopies { target: dmg, edition: 1 }
let LONG: u8[600] = [for i in 0..600: (i % 251) as u8]
let WORDS: u16[40] = [for i in 0..40: (i as u16) * 1021]
var long: u8[600]
var page: u8[256]
var more: u8[257]
var some: u8[200]
var words: u16[48]
var seen: u16 = 0
var k: u8 = 0
var calls: u8 = 0
proc put(from: u8, at: u16) {
  let base = (from as u16) * 90
  for i in 0..90 { some[at + (i as u16)] = LONG[base + (i as u16)] }
  for i in 0..=3 { words[i + from] = WORDS[i + 36] }
  calls +%= 1
}
scene S {
  loop {
    for i in 0..600 { long[i] = LONG[i] }
    for i in 0..256 { page[i] = LONG[(i as u16) + (k as u16)] }
    for (i, x) in WORDS { words[(i as u8) + 8] = x }
    for i in 0..257 { more[i] = LONG[(i as u16) + (k as u16) + 3] }
    put(k % 3, (k % 2) as u16 * 100)
    seen +%= long[599] as u16 +% long[0] as u16 +% page[255] as u16 +% more[256] as u16
    seen +%= some[0] as u16 +% some[189] as u16 +% words[(k % 8) as u8] +% words[47]
    k +%= 7
    long[k] +%= 1
    page[k] +%= 1
    yield
  }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_block_copies_in_an_unbanked_game_agree() {
    must_agree("block-copies", COPIES, &ticks(12));
}

/// Every script in bank 2, `put` in bank 3 and each table in a bank of its
/// own from 4.
fn hand_plan(p: &Program) -> BankPlan {
    let mut places = BTreeMap::new();
    for (s, script) in p.scripts.iter().enumerate() {
        assert!(matches!(script.owner, ScriptOwner::Scene(0)));
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    let put = p
        .routines
        .iter()
        .position(|r| r.name == "put")
        .expect("put stays a routine with no passes");
    places.insert(Unit::Routine(put), Place::Bank(3));
    assert_eq!(p.tables.len(), 2, "LONG and WORDS");
    for n in 0..p.tables.len() {
        places.insert(Unit::Table(n), Place::Bank(4 + n as u16));
    }
    BankPlan {
        scene_banks: vec![2],
        places,
        used: Vec::new(),
    }
}

#[test]
fn block_copies_from_tables_in_other_banks_agree() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("blockcopy", COPIES, false);
    let asm = ldh_gb::emit_banked(&p, &hand_plan(&p)).expect("banked assembly");
    assert_eq!(asm.matches("\tcall FarCopy\n").count(), 6, "one a copy");
    assert!(!asm.contains("\tcall FarRead\n"), "no element read");
    let work = workdir("block_copies", "hand");
    let Some(rom) = build(&bin, &work, "blockcopy", &asm) else {
        return;
    };
    agrees(&bin, &work, "blockcopy", COPIES, &p, &rom, 12);
}

/// A frame's array as the destination, in a program with no record or
/// table a cursor would serve: element by element, the lowering stopped
/// with "a table with no cursors". And copies in an actor's code and in a
/// walk over a pool, where `DE` is a record's base around each.
const FRAMED: &str = r"game BlockFramed { target: dmg, edition: 1 }
let LONG: u8[64] = [for i in 0..64: (i * 3) as u8]
var quick: u8[16]
var own: u8[8]
var walked: u8[8]
var seen: u16 = 0
var k: u8 = 0
actor A 8x8 {
  at: u8 = 3
  n: u8 = 0
  every frame {
    for i in 0..4 { own[i + at % 5] = LONG[i + n % 32] }
    n +%= 7
    at +%= 1
  }
}
pool few: A[2]
proc put(from: u8) {
  var buf: u8[16] = quick
  for i in 0..16 { buf[i] = LONG[i + from] }
  seen +%= buf[0] as u16 +% buf[15] as u16
  quick = buf
}
scene S {
  spawn A() in few
  spawn A(at: 1) in few
  loop {
    put(k % 48)
    for a in few {
      let past = a.at % 5
      let first = a.n % 32
      for i in 0..3 { walked[i + past] = LONG[i + first] }
      a.n +%= 1
    }
    seen +%= own[k % 8] as u16 +% walked[k % 8] as u16
    k +%= 5
    yield
  }
}
start S
";

/// A table a cursor also reads is kept in ROM0, so its block copy maps the
/// bank `BANK()` gives it, 0, and reads the same bytes.
const PINNED_TABLE: &str = r"game BlockPinned { target: dmg, edition: 1 }
record R { a: u8 = 0 }
let LONG: u8[64] = [for i in 0..64: (i * 3) as u8]
var rs: R[2]
var long: u8[64]
var some: u8[8]
var seen: u16 = 0
var k: u8 = 0
proc put(from: u8) {
  var buf: u8[8] = some
  buf[from % 8] = LONG[from]
  some = buf
}
scene S {
  loop {
    put(k % 48)
    for i in 0..64 { long[i] = LONG[i] }
    seen +%= long[k % 64] as u16 +% some[k % 8] as u16 +% rs[k % 2].a as u16
    k +%= 5
    yield
  }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_block_copy_into_a_frames_array_agrees() {
    let p = lowered("blockframed", FRAMED, true);
    let asm = ldh_gb::emit(&p).expect("assembly");
    assert!(
        asm.matches("\tld [de], a\n").count() >= 3,
        "the proc's, the actor's and the walk's loops are block copies"
    );
    must_agree("block-framed", FRAMED, &ticks(8));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_block_copy_from_a_table_kept_in_rom0_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("blockpinned", PINNED_TABLE, false);
    let mut places = BTreeMap::new();
    for s in 0..p.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    let plan = BankPlan {
        scene_banks: vec![2],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    assert!(asm.contains("\tcall FarCopy\n"), "a banked copy");
    let work = workdir("block_copies", "pinned");
    let Some(rom) = build(&bin, &work, "blockpinned", &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    assert!(
        sym.lines()
            .any(|l| l.starts_with("00:") && l.ends_with(" Table0")),
        "the table is in ROM0: {sym}"
    );
    agrees(&bin, &work, "blockpinned", PINNED_TABLE, &p, &rom, 12);
}

/// Review of 79f23935: a loop that also made a read it did not store was
/// still taken as a copy, so the ROM never ran that read's index: no call
/// of the `fn` that writes through `inout`, and no random draw of the
/// record's default.
const UNSTORED_READS: &str = r"game BlockUnstored { target: dmg, edition: 1 }
record R { a: u8 = rand(0, 7) }
let SRC: u8[8] = [1, 2, 3, 4, 5, 6, 7, 8]
var dst: u8[8]
var calls: u8 = 0
var drawn: u8 = 0
fn bump(inout n: u8) -> u8 {
  n +%= 1
  return 0
}
scene S {
  loop {
    for i in 0..8 {
      let x = SRC[i]
      let spare = SRC[bump(&calls)]
      dst[i] = x
    }
    for (i, x) in SRC {
      let spare = SRC[R().a]
      dst[i as u8] = x
    }
    drawn = rand(0, 255)
    yield
  }
}
start S
";

#[test]
fn a_read_the_loop_does_not_store_still_runs() {
    must_agree("block-unstored", UNSTORED_READS, &ticks(4));
}

/// Leaf hLp7oz: a constant the lowering cannot fold is kept in a work RAM
/// cell power-on computes (power_on.rs), not a ROM table, so a loop copying
/// it is lowered element by element. Taken for a table, it stopped the
/// build with "a table it cannot fold": numbers and enums from a `fn` with
/// a loop, and an array of `none` references.
const FROM_CELLS: &str = r"game BlockCells { target: dmg, edition: 1 }
enum E { a, b, c }
fn upto(x: u8) -> u8 {
  var t: u8 = x
  for i in 0..4 { t +%= i }
  return t
}
fn kind(x: u8) -> E {
  var e: E = .a
  for i in 0..x { e = if i % 2 == 0 { .b } else { .c } }
  return e
}
let NUMS: u8[4] = [upto(1), upto(2), 3, upto(200)]
let WIDE: u16[4] = [upto(5) as u16 * 300, 2, upto(9) as u16, 40000]
let KINDS: E[4] = [kind(0), kind(1), kind(2), .c]
actor C 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool ps: C[4]
let NOBODY: C?[3] = [none, none, none]
var rs: C?[3] = [none, none, none]
var nums: u8[6]
var wide: u16[6]
var kinds: E[4]
var seen: u16 = 0
var k: u8 = 0
proc own(from: u8) {
  var buf: u8[4] = [9, 9, 9, 9]
  for i in 0..3 { buf[i] = NUMS[i + from] }
  seen +%= buf[0] as u16 +% buf[2] as u16 *% 3 +% buf[3] as u16
}
scene S {
  spawn C(hp: 10) in ps
  yield
  every frame {
    for i in 0..4 { nums[i + k % 3] = NUMS[i] }
    for (i, x) in WIDE { wide[(i as u8) + 1] = x }
    for i in 0..4 { kinds[i] = KINDS[i] }
    rs[0] = ps[0]
    rs[2] = ps[0]
    for i in 0..2 { rs[i] = NOBODY[i] }
    if let c = rs[0] { seen +%= c.hp as u16 } else { seen +%= 1 }
    if let c = rs[2] { seen +%= c.hp as u16 *% 7 }
    own(k % 2)
    seen = seen *% 31 +% nums[k % 6] as u16 +% wide[k % 6]
    if kinds[k % 4] == .b { seen +%= 5 }
    k +%= 1
  }
  loop { yield }
}
start S
";

#[test]
fn block_copies_from_constants_kept_in_cells_agree() {
    must_agree("block-cells", FROM_CELLS, &ticks(10));
}

/// An unbanked game copies in line, with no routine and no switch.
#[test]
fn an_unbanked_block_copy_calls_nothing() {
    let p = lowered("blockcopy", COPIES, true);
    let asm = ldh_gb::emit(&p).expect("assembly");
    assert!(!asm.contains("FarCopy"), "no far routine");
    assert!(asm.contains("\tld [de], a\n"), "a copy loop");
}
