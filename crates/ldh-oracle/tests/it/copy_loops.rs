//! Leaf frERfm (patterns.md Errata 430): a run of LIR copies that moves
//! consecutive bytes to consecutive absolute bytes, from absolute bytes or
//! through one pointer, is emitted as one loop (`ld a, [hl+]` / `ld [bc], a`
//! / `inc bc` / `ld a, c` / `cp end` / `jr nz`) once it is long enough,
//! where every byte took a load and a store of its own: the RPG's
//! Battle.main spent 1,697 bytes on one 282-byte snapshot copy. A run from
//! absolute bytes loops from 16 bytes, one through a pointer from 3 (where
//! the loop is no slower than the inline bytes); shorter runs stay inline.
//! Each shape is built and run against the interpreter.

use ldh_ir::lir::{Op, Operand};
use ldh_tables::Scalar;

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// The code of the script whose section is named for `owner`, up to the
/// next section.
fn section(asm: &str, owner: &str) -> String {
    let at = asm
        .find(&format!(":{owner}\", ROMX"))
        .unwrap_or_else(|| panic!("no section for {owner}"));
    let rest = &asm[at..];
    let end = rest[1..].find("\nSECTION").map_or(rest.len(), |e| e + 1);
    rest[..end].to_owned()
}

/// How many copy loops `code` holds: one `ld [bc], a` each.
fn loops(code: &str) -> usize {
    code.matches("\tld [bc], a\n").count()
}

/// Copies of 300 bytes (past one loop's 256), 16 and 15 bytes between
/// arrays, after writes that reach both ends and both sides of byte 256.
const ARRAYS: &str = r"game CopyLoopArrays { target: dmg, edition: 1 }
let init: u8[300] = [for i in 0..300: (i % 251) as u8]
var a: u8[300] = init
var b: u8[300] = [for i in 0..300: 0]
var c: u8[16] = [for i in 0..16: 1]
var d: u8[16] = [for i in 0..16: 0]
var e: u8[15] = [for i in 0..15: 2]
var f: u8[15] = [for i in 0..15: 0]
scene S {
  every frame {
    a[0] +%= 1
    a[299] +%= 3
    a[255] +%= 5
    a[256] +%= 7
    b = a
    c[15] +%= 1
    c[0] +%= 2
    d = c
    e[14] +%= 2
    f = e
  }
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_copy_of_16_bytes_or_more_is_a_loop_and_a_shorter_one_stays_inline() {
    let asm = lowered("copyloop-arrays", ARRAYS).expect("emits").1;
    let code = section(&asm, "S.every frame");
    // 300 bytes are two loops (256 and 44), 16 bytes one, 15 bytes none.
    assert_eq!(loops(&code), 3, "{code}");
    // What stays a store a byte: the 15-byte copy and the four writes.
    let stores = code.matches("\tld [$").count();
    assert!((15..40).contains(&stores), "{stores} stores:\n{code}");
}

#[test]
fn copies_between_arrays_agree() {
    must_agree("copyloop-arrays", ARRAYS, &ticks(4));
}

/// A walk over a record array whose body waits and writes it: each item is
/// read through a pointer into the walk's snapshot, its bytes past the
/// eight temporaries into a spill area, then stored into the trail's
/// storage. `fields` record fields of `u8`.
fn records(fields: usize) -> String {
    let names: Vec<String> = (0..fields).map(|i| format!("f{i}")).collect();
    let decl: Vec<String> = names.iter().map(|n| format!("{n}: u8")).collect();
    let item = |base: usize| {
        let args: Vec<String> = names
            .iter()
            .enumerate()
            .map(|(i, n)| format!("{n}: {}", base + i))
            .collect();
        format!("R({})", args.join(", "))
    };
    let last = &names[fields - 1];
    format!(
        "game CopyLoopRecords {{ target: dmg, edition: 1 }}
record R {{ {} }}
var party: R[2] = [{}, {}]
var seen: u16 = 0
scene S {{
  loop {{
    for (i, m) in party {{
      party[i].f0 +%= 1
      party[i].{last} +%= 2
      wait 1
      seen = m.f0 as u16 + m.f1 as u16 * 2 + m.{last} as u16 * 3 + m.f6 as u16 * 5
    }}
  }}
}}
start S
",
        decl.join(", "),
        item(1),
        item(100)
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_read_through_a_pointer_loops_from_three_bytes() {
    // Each walk first copies the array into its snapshot: 2 × 24 bytes, a
    // loop. Then 24 fields: 18 bytes past the temporaries, read through
    // the pointer into the spill area, and 18 absolute bytes from there
    // into storage, a loop each.
    let code = section(
        &lowered("copyloop-r24", &records(24)).expect("emits").1,
        "S.main",
    );
    assert_eq!(loops(&code), 3, "{code}");
    // 9 fields: the 18-byte snapshot and 3 bytes through the pointer loop;
    // their 3 absolute bytes into storage stay inline.
    let code = section(
        &lowered("copyloop-r9", &records(9)).expect("emits").1,
        "S.main",
    );
    assert_eq!(loops(&code), 2, "{code}");
    // 8 fields: the 16-byte snapshot loops; 2 bytes through the pointer
    // stay inline.
    let code = section(
        &lowered("copyloop-r8", &records(8)).expect("emits").1,
        "S.main",
    );
    assert_eq!(loops(&code), 1, "{code}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_records_copied_through_a_pointer_agree() {
    must_agree("copyloop-r24", &records(24), &ticks(8));
    must_agree("copyloop-r9", &records(9), &ticks(8));
}

fn abs(address: u16) -> Operand {
    Operand::Abs {
        address,
        ty: Scalar::U8,
    }
}

fn ind(ptr: u16, offset: u16) -> Operand {
    Operand::Ind {
        ptr,
        offset,
        ty: Scalar::U8,
    }
}

fn copy(dst: Operand, src: Operand) -> Op {
    Op::Copy { dst, src }
}

/// A run ends before a copy whose destination is a byte of the pointer it
/// reads through, since the bytes after it are read through the pointer
/// it wrote; and it never takes a byte past work RAM.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_run_stops_at_a_store_to_its_own_pointer_and_at_high_ram() {
    let ptr = 0xC100;
    let through: Vec<Op> = (0..6).map(|i| copy(abs(0xC200 + i), ind(ptr, i))).collect();
    assert_eq!(ldh_gb::copy_run(&through), Some((6, 6)));
    let mut hits = through.clone();
    hits[4] = copy(abs(ptr + 1), ind(ptr, 4));
    assert_eq!(ldh_gb::copy_run(&hits), Some((4, 4)));
    hits[2] = copy(abs(ptr), ind(ptr, 2));
    assert_eq!(ldh_gb::copy_run(&hits), None, "2 bytes stay inline");

    let flat: Vec<Op> = (0..20)
        .map(|i| copy(abs(0xC300 + i), abs(0xC400 + i)))
        .collect();
    assert_eq!(ldh_gb::copy_run(&flat), Some((20, 20)));
    assert_eq!(ldh_gb::copy_run(&flat[..15]), None, "15 bytes stay inline");
    let high: Vec<Op> = (0..20)
        .map(|i| copy(abs(0xFF80 + i), abs(0xC400 + i)))
        .collect();
    assert_eq!(ldh_gb::copy_run(&high), None);
    // A gap ends the run: the 10 bytes before it stay inline.
    let mut gap = flat.clone();
    gap[10] = copy(abs(0xC300 + 11), abs(0xC400 + 10));
    assert_eq!(ldh_gb::copy_run(&gap), None);
}

/// A copy between scalars of one width and different fractions never
/// joins a run, since the inline path refuses it rather than copy the
/// bytes raw (review rv248).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_copy_across_fractions_never_joins_a_run() {
    let wide = |address, ty| Operand::Abs { address, ty };
    let mixed: Vec<Op> = (0..10)
        .map(|i| {
            copy(
                wide(0xC300 + 2 * i, Scalar::Fx),
                wide(0xC400 + 2 * i, Scalar::I16),
            )
        })
        .collect();
    assert_eq!(ldh_gb::copy_run(&mixed), None);
    let same: Vec<Op> = (0..10)
        .map(|i| {
            copy(
                wide(0xC300 + 2 * i, Scalar::Fx),
                wide(0xC400 + 2 * i, Scalar::Fx),
            )
        })
        .collect();
    assert_eq!(ldh_gb::copy_run(&same), Some((10, 20)));
}
