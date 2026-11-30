//! Leaf 2xlkxd, part 2 (patterns.md Errata 466): a range `for` whose body
//! only copies consecutive elements of a constant array into consecutive
//! elements of a `var` or a frame's array is one block copy, which in a
//! banked game switches the table's bank in once, not at every element.

use ldh_ir::lir::{self, Op};

use crate::support::lower_text;

const HEAD: &str = r"game Blocks { target: dmg, edition: 1 }
let BYTES: u8[360] = [for i in 0..360: (i % 251) as u8]
let WORDS: u16[20] = [for i in 0..20: (i as u16) * 300]
var seen: u8[360]
var words: u16[20]
var small: u8[16]
var s: u8 = 1
var n: u8 = 4
";

fn lowered(body: &str) -> lir::Program {
    let text = format!(
        "{HEAD}proc f(k: u8) {{\n{body}\n}}\nscene S {{\n  loop {{\n    f(s)\n    yield\n  }}\n}}\nstart S\n"
    );
    lower_text("blocks", &text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn ops(p: &lir::Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

/// The bytes of each block copy.
fn blocks(p: &lir::Program) -> Vec<u16> {
    ops(p)
        .filter_map(|o| {
            let d = format!("{o:?}");
            let rest = d.strip_prefix("CopyTable")?;
            let at = rest.find("bytes: ")? + "bytes: ".len();
            rest[at..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .ok()
        })
        .collect()
}

/// The elements read from a constant one at a time.
fn element_reads(p: &lir::Program) -> usize {
    ops(p)
        .filter(|o| {
            let d = format!("{o:?}");
            d.starts_with("LoadAt") && d.contains("Rom(")
        })
        .count()
}

/// `body` is one block copy of `bytes` bytes and no element read.
#[track_caller]
fn copies(body: &str, bytes: u16) {
    let p = lowered(body);
    assert_eq!(blocks(&p), [bytes], "{body}");
    assert_eq!(element_reads(&p), 0, "{body}");
}

/// `body` keeps its element-by-element loop.
#[track_caller]
fn keeps_its_loop(body: &str) {
    let p = lowered(body);
    assert_eq!(blocks(&p), Vec::<u16>::new(), "{body}");
}

#[test]
fn a_loop_copying_a_constant_array_into_a_var_is_one_block_copy() {
    copies("  for i in 0..16 { small[i] = BYTES[i] }", 16);
    copies("  for i in 0..=15 { small[i] = BYTES[i] }", 16);
    copies("  for i in 4..12 { small[i] = BYTES[i + 40] }", 8);
}

#[test]
fn offsets_the_loop_does_not_change_join_the_copy() {
    copies(
        "  let from = (k as u16) * 90\n  for i in 0..90 { seen[from + (i as u16)] = BYTES[from + (i as u16)] }",
        90,
    );
    copies(
        "  for i in 0..8 { small[i + k] = BYTES[(i as u16) + 300] }",
        8,
    );
    copies(
        "  for i in 0..8 { small[8 + i] = BYTES[(k as u16) + (i as u16)] }",
        8,
    );
    // A bounded offset, by whichever arithmetic.
    copies("  for i in 0..8 { small[i + (k % 8)] = BYTES[i] }", 8);
    copies(
        "  for i in 0..8 { small[i + (k & 7)] = BYTES[(i as u16) + ((k >> 2) as u16)] }",
        8,
    );
    copies("  for i in 0..8 { small[i + (k +% 3) / 40] = BYTES[i] }", 8);
}

#[test]
fn a_copy_of_wider_elements_counts_their_bytes() {
    copies("  for i in 0..20 { words[i] = WORDS[i] }", 40);
}

#[test]
fn a_walk_over_the_constant_that_stores_each_item_is_one_block_copy() {
    copies("  for (i, x) in WORDS { words[i as u8] = x }", 40);
}

#[test]
fn a_frames_array_takes_a_block_copy_too() {
    copies(
        "  var buf: u8[16] = small\n  for i in 0..16 { buf[i] = BYTES[i] }\n  small[0] = buf[3]",
        16,
    );
}

#[test]
fn any_other_shape_keeps_its_loop() {
    // A source that can change.
    keeps_its_loop("  for i in 0..16 { small[i] = seen[i] }");
    // A second statement.
    keeps_its_loop("  for i in 0..16 {\n    small[i] = BYTES[i]\n    n +%= 1\n  }");
    // A stride, a reversal, a wrapping or narrowed index.
    keeps_its_loop("  for i in 0..8 { small[i * 2] = BYTES[i] }");
    keeps_its_loop("  for i in 0..8 { small[i] = BYTES[7 - i] }");
    keeps_its_loop("  for i in 0..8 { small[i +% n] = BYTES[i] }");
    keeps_its_loop("  for i in 0..8 { small[i] = BYTES[((i as u16) +| 355)] }");
    keeps_its_loop("  for i in 0..8 { small[((i as u16) + 250) as! u8] = BYTES[i] }");
    keeps_its_loop("  for i in 0..8 { small[i] = BYTES[i + i] }");
    // An offset that reads what the loop writes.
    keeps_its_loop("  for i in 0..8 { small[i + small[0]] = BYTES[i] }");
    // A value that is not the element as it is.
    keeps_its_loop("  for i in 0..16 { small[i] = BYTES[i] +% 1 }");
    keeps_its_loop("  for i in 0..20 { words[i] = BYTES[i] as u16 }");
    // Bounds read at run time.
    keeps_its_loop("  for i in 0..n { small[i] = BYTES[i] }");
    // One element, which the loop does as well.
    keeps_its_loop("  for i in 0..1 { small[i] = BYTES[i] }");
    // Constant indexes past an end, which the interpreter stops at.
    keeps_its_loop("  for i in 0..8 { small[i + 12] = BYTES[i] }");
    keeps_its_loop("  for i in 0..8 { small[i] = BYTES[(i as u16) + 355] }");
}

/// A read the loop makes and does not store can run a call or draw a
/// random number, which a block copy would drop with it.
#[test]
fn a_read_that_is_not_stored_keeps_the_loop() {
    keeps_its_loop(
        "  for i in 0..8 {\n    let x = BYTES[i]\n    let spare = BYTES[n]\n    small[i] = x\n  }",
    );
    keeps_its_loop(
        "  for (i, x) in WORDS {\n    let spare = BYTES[n]\n    words[i as u8] = x\n  }",
    );
    // Another name for the counter reads nothing, and keeps the copy.
    copies(
        "  for i in 0..8 {\n    let j = i\n    let x = BYTES[j]\n    small[j] = x\n  }",
        8,
    );
}

/// An offset through an `inout` parameter may name a byte of the array the
/// copy writes, so the loop reads it each time.
#[test]
fn an_offset_through_a_pointer_keeps_its_loop() {
    let text = format!(
        "{HEAD}proc f(inout k: u8) {{\n  for i in 0..8 {{ small[i + k] = BYTES[i] }}\n}}\nscene S {{\n  loop {{\n    f(&s)\n    yield\n  }}\n}}\nstart S\n"
    );
    let p = lower_text("blocks", &text).expect("lowers");
    assert_eq!(blocks(&p), Vec::<u16>::new());
}
