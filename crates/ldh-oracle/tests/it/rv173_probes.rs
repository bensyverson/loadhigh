//! Review rv173 (commit 74eb1aeb, leaf lIr5KS): stored texts and held
//! rings on the ROM against the interpreter, drawn cells included (the
//! trace holds no text). Names carry the `rv173-` prefix: must_agree's
//! work folder is shared by name across modules.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};
use crate::text_cells::cell_differences;

/// Question 602 (b)'s refusal (leaf xAvAtg): the lowering does not build
/// a hole that indexes a place read when shown by a local, or a local by
/// such a place, and refuses it by name rather than show another value.
const MIXED: &str = "question 602 (b)";

/// The program agrees with the interpreter, its cells included, or the
/// lowering refuses it by `why`.
fn cells_agree_or_refused(name: &str, source: &str, n: u32, why: &str) {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    if let Err(e) = ldh_lower::lower(&checked) {
        assert!(e.to_string().contains(why), "{name}: {e}");
        return;
    }
    agrees_or_is_refused(name, source, &ticks(n), why);
    cells_agree(name, source, n);
}

/// The drawn cells agree with the interpreter's screen after `n` ticks;
/// a skip (no gbcli) passes, as stored_text.rs's does.
fn cells_agree(name: &str, source: &str, n: u32) {
    if let Some(d) = cell_differences(name, source, n) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

const VAR_AT_LOCAL: &str = r#"game Rv173VarAtLocal { target: dmg, edition: 1 }
var hps: u8[3] = [1, 2, 3]
var msg: text
proc note(k: u8) {
  msg = "HP{hps[k]}"
}
scene S {
  text "ABCDEFGHIJKLMNOPQRST" at (0, 10)
  text "ABCDEFGHIJKLMNOPQRST" at (0, 11)
  note(1)
  hps[1] = 9
  text msg at (1, 1)
  loop { yield }
}
start S
"#;

/// 04 ▸ A stored text (Revision 245; ldh-interp text_store.rs ▸
/// find_source): `{hps[k]}`, `hps` a `var` and `k` a parameter, copies
/// the index `k` when stored and reads the element `hps[k]` when shown,
/// so it shows `HP9`. text_store.rs ▸ names_local counts the whole hole
/// as naming a local and copies the element's value at the store: the
/// ROM shows `HP2`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv173_a_var_element_at_a_local_index_is_read_when_shown() {
    cells_agree_or_refused("rv173-varatlocal", VAR_AT_LOCAL, 4, MIXED);
}

const LOCAL_AT_VAR: &str = r#"game Rv173LocalAtVar { target: dmg, edition: 1 }
var sel: u8 = 0
var msg: text
proc note() {
  let loc: u8[3] = [4, 5, 6]
  msg = "L{loc[sel]}"
}
scene S {
  text "ABCDEFGHIJKLMNOPQRST" at (0, 10)
  text "ABCDEFGHIJKLMNOPQRST" at (0, 11)
  note()
  sel = 2
  text msg at (1, 1)
  loop { yield }
}
start S
"#;

/// The other half: `{loc[sel]}`, `loc` a local and `sel` a `var`, keeps
/// the whole local and reads `sel` when shown ("an index read when shown
/// copies the whole local"), so it shows `L6`; the ROM copies `loc[0]`
/// at the store and shows `L4`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv173_a_local_element_at_a_var_index_reads_the_index_when_shown() {
    cells_agree_or_refused("rv173-localatvar", LOCAL_AT_VAR, 4, MIXED);
}

const ROOM: &str = r#"game Rv173Room { target: dmg, edition: 1 }
enum Big { b, abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnop }
var e: Big = .b
var s: text = "HELLO WORLD"
scene S {
  text "ABCDEFGHIJKLMNOPQRST" at (0, 10)
  text "ABCDEFGHIJKLMNOPQRST" at (0, 11)
  text "{e}{s}" at (0, 1)
  loop { yield }
}
start S
"#;

/// ldh-gb text.rs ▸ text cuts a stored text at the room the other pieces
/// leave at their widest (a name hole its longest name, 120 glyphs here),
/// not at what they show: `bHELLO WORLD` is 12 glyphs, well under
/// question 862's 128, and the interpreter draws it whole; the ROM
/// leaves 8 cells for `s` and textstore.asm ▸ TsFits drops its 11-glyph
/// literal whole, drawing `b` alone.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv173_a_stored_text_beside_a_wide_hole_is_drawn_whole_under_128() {
    cells_agree("rv173-room", ROOM, 4);
}

const RING_LOCAL: &str = r#"game Rv173RingLocal { target: dmg, edition: 1 }
record Pair { a: u16, b: u16, c: u16, d: u16, e: u16, f: u16, g: u16, h: u16, i: u16, j: u16 }
record Holder { q: ring<Pair, 2> }
var small: ring<u8, 4>
var got: u16 = 0
var after: u8 = 0
proc f(x: Holder) {
  var l: Holder = x
  l.q.push(Pair(a: 300, b: 400, c: 1, d: 2, e: 3, f: 4, g: 5, h: 4660, i: 4660, j: 4660))
  let v = l.q.pop() else { return }
  got = v.h
}
scene S {
  z: u8 = 7
  w: u8 = 9
  h: Holder
  loop {
    small.push(1)
    after = z + w
    f(h)
    yield
  }
}
start S
"#;

/// ldh-lower rings.rs ▸ place sizes wRingBuf (1 byte, from `small`)
/// without the ring a proc's local record holds (20-byte items), which
/// held_ring accepts: the push writes 19 bytes past the buffer, over the scene's fields `z` and `w`. ldh-lower
/// rv173_probes ▸ rv173_a_ring_in_a_procs_local_record_fits_the_ring_buffer
/// shows the size; this shows what the ROM then does.
#[test]
fn rv173_a_ring_in_a_procs_local_record_agrees() {
    must_agree("rv173-ringlocal", RING_LOCAL, &ticks(6));
}
