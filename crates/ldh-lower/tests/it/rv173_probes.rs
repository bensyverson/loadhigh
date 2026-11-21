//! Review rv173 (commit 74eb1aeb, leaf lIr5KS): stored texts, held rings
//! and the two-pass text layout, probed in the lowering alone (no gbcli).

use ldh_ir::lir::{self, TextWaitRun};

use crate::support::lower_text;

/// Each stored say's pages: (rows a page, page → line → glyph numbers),
/// in the order the program's text waits are numbered.
fn stored_pages(p: &lir::Program) -> Vec<Vec<Vec<Vec<u8>>>> {
    p.text_waits
        .iter()
        .filter_map(|w| match &w.run {
            TextWaitRun::Say(s) => s.stored.as_ref(),
            TextWaitRun::Menu(_) | TextWaitRun::VarSay(_) => None,
        })
        .map(|st| {
            // Descriptor 1 is `msg`'s start value.
            st.pages[1]
                .iter()
                .map(|page| page.iter().map(|&(_, l)| p.texts[l].clone()).collect())
                .collect()
        })
        .collect()
}

const TWO_BOXES: &str = r#"game TwoBoxes { target: dmg, edition: 1 }
var msg: text = "ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN TWELVE THIRTEEN FOURTEEN FIFTEEN SIXTEEN"
scene A {
  messages rows 2 at row 16
  wait 1
  await say msg speed max
  goto B
}
scene B {
  messages rows 4 at row 14
  wait 1
  await say msg speed max
  loop { yield }
}
start A
"#;

/// stored_says.rs ▸ fill_stored_says keys each page line's literal by
/// (the say's origin, descriptor, page, line), and finds the origin by
/// the text's address, so two says of one `var` share it: a say in a box
/// of 4 rows takes the lines a box of 2 rows already numbered at the same
/// (page, line), and its second page shows the 2-row box's third line.
/// Both says must show every line of the text, in order.
#[test]
fn rv173_two_says_of_one_text_in_boxes_of_two_heights_keep_their_own_pages() {
    let p = lower_text("two_boxes", TWO_BOXES).expect("lowers");
    let says = stored_pages(&p);
    assert_eq!(says.len(), 2, "two stored says");
    let flat = |s: &Vec<Vec<Vec<u8>>>| s.iter().flatten().cloned().collect::<Vec<_>>();
    assert_eq!(
        flat(&says[0]),
        flat(&says[1]),
        "both boxes show the same lines in the same order"
    );
}

const RING_IN_LOCAL_RECORD: &str = r#"game RingRec { target: dmg, edition: 1 }
record Pair { a: u16, b: u16 }
record Holder { q: ring<Pair, 4> }
var small: ring<u8, 4>
var got: u16 = 0
proc f(x: Holder) {
  var l: Holder = x
  l.q.push(Pair(a: 300, b: 400))
  let v = l.q.pop() else { return }
  got = v.b
}
scene S {
  h: Holder
  loop {
    small.push(1)
    f(h)
    yield
  }
}
start S
"#;

/// rings.rs ▸ place sizes wRingBuf from scene ring fields and `var`s
/// only, while held_ring takes any ring at fixed addresses, a record
/// local's in a proc's static frame included: an item of 4 bytes moves
/// through a buffer of 1 (sized by `small`), writing 3 bytes past it.
#[test]
fn rv173_a_ring_in_a_procs_local_record_fits_the_ring_buffer() {
    let p = match lower_text("ring_rec", RING_IN_LOCAL_RECORD) {
        Ok(p) => p,
        // A refusal by name is no overrun.
        Err(ldh_lower::LowerError::Unsupported { .. }) => return,
        Err(e) => panic!("{e}"),
    };
    let buf = p.memory.symbol("wRingBuf").expect("a ring buffer");
    assert!(buf.bytes >= 4, "wRingBuf holds {} bytes", buf.bytes);
}

const RING_ONLY_IN_LOCAL_RECORD: &str = r#"game RingRec2 { target: dmg, edition: 1 }
record Holder { q: ring<u8, 4> }
proc f(x: Holder) {
  var l: Holder = x
  l.q.push(1)
}
scene S {
  h: Holder
  loop {
    f(h)
    yield
  }
}
start S
"#;

/// The same, with no other ring: no wRingBuf is placed, and the build
/// fails as an internal error rather than building or refusing by name.
#[test]
fn rv173_a_ring_only_in_a_procs_local_record_is_not_an_internal_error() {
    match lower_text("ring_rec2", RING_ONLY_IN_LOCAL_RECORD) {
        Ok(_) | Err(ldh_lower::LowerError::Unsupported { .. }) => {}
        Err(e) => panic!("{e}"),
    }
}

const WIDE: &str = r#"game Wide { target: dmg, edition: 1 }
var msg: text
proc note(a: u16, b: u16, c: u16, d: u16) {
  msg = "{a}{b}{c}{d}"
}
scene S {
  note(1, 2, 3, 4)
  text msg at (0, 0)
  loop { yield }
}
start S
"#;

const NARROW: &str = r#"game Narrow { target: dmg, edition: 1 }
var msg: text = "HI"
var n: u8 = 1
scene S {
  text msg at (0, 0)
  loop { yield }
}
start S
"#;

/// text_store.rs's thread-local layout: a program lowered after a wider
/// one on the same thread lowers exactly as on a fresh thread
/// (program.rs ▸ lower resets it at each entry). Green: kept as the
/// guard on that reset.
#[test]
fn rv173_a_lowering_reads_no_layout_from_the_last_one_on_its_thread() {
    let wide = lower_text("wide", WIDE).expect("lowers");
    assert!(
        wide.memory.symbols.iter().any(|s| s.name == "wTextStage"),
        "the wide program stages its copies"
    );
    let after = format!("{:?}", lower_text("narrow", NARROW).expect("lowers"));
    let fresh = std::thread::spawn(|| format!("{:?}", lower_text("narrow", NARROW).unwrap()))
        .join()
        .unwrap();
    assert_eq!(after, fresh);
}
