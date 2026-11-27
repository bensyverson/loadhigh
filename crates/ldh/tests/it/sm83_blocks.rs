//! Blocks and edges over typed items (ldh-gb sm83 blocks; leaf dMGUoZ):
//! what the register tracker's meet used to scan out of the text.

use std::collections::HashMap;

use ldh_gb::sm83::{Code, Edge, parse_text};

fn code(text: &str) -> Code {
    Code::build(parse_text(text).0, &HashMap::new())
}

/// The edges out of the block labeled `name`.
fn edges(c: &Code, name: &str) -> Vec<Edge> {
    c.blocks
        .iter()
        .find(|b| b.label.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no block {name}"))
        .edges
        .clone()
}

fn index(c: &Code, name: &str) -> usize {
    c.blocks
        .iter()
        .position(|b| b.label.as_deref() == Some(name))
        .unwrap()
}

#[test]
fn a_conditional_jump_has_both_edges_and_an_unconditional_one_only_its_target() {
    let c = code("A:\n\tcp 0\n\tjp z, C\nB:\n\tjp D\nC:\n\tnop\nD:\n\tret\n");
    assert_eq!(
        edges(&c, "A"),
        [Edge::Cond(index(&c, "C")), Edge::Fall(index(&c, "B"))]
    );
    assert_eq!(edges(&c, "B"), [Edge::Jump(index(&c, "D"))]);
    assert_eq!(edges(&c, "C"), [Edge::Fall(index(&c, "D"))]);
    assert_eq!(edges(&c, "D"), [Edge::Out]);
}

#[test]
fn a_call_falls_through_and_a_jump_elsewhere_leaves_the_section() {
    let c = code("A:\n\tjp Elsewhere\nB:\n\tret\n");
    assert_eq!(edges(&c, "A"), [Edge::Out]);
    let c = code("A:\n\tcall Foo\nB:\n\tret\n");
    assert_eq!(edges(&c, "A"), [Edge::Fall(index(&c, "B"))]);
}

/// `jr nc, @+3` skips the one-byte `inc h`: its edge goes to a block begun
/// where it lands, with no label there.
#[test]
fn a_relative_jump_has_an_edge_to_where_its_offset_lands() {
    let c = code("A:\n\tjr nc, @+3\n\tinc h\n\tld a, b\nB:\n\tret\n");
    let landing = c
        .blocks
        .iter()
        .position(|b| b.label.is_none() && b.start == 3)
        .expect("a block begun at the landing");
    let Edge::Cond(to) = edges(&c, "A")[0] else {
        panic!("{:?}", edges(&c, "A"))
    };
    assert_eq!(to, landing);
    // An offset on no instruction, or past the code, lands nowhere known.
    let c = code("A:\n\tjr @+9\n\tinc h\n");
    assert_eq!(edges(&c, "A"), [Edge::Out]);
    let c = code("A:\n\tjr @+3\n\tdb 1\n\tret\n");
    assert_eq!(edges(&c, "A"), [Edge::Out]);
}

#[test]
fn how_a_label_may_be_entered_is_read_off_the_jumps_and_the_other_text() {
    let text = "S0_B0:\n\tjp z, S0_B2\nS0_B1:\n\tnop\nS0_B2:\n\tjp nz, S0_B1\n\tjr nc, @+3\n\tinc h\n.local:\n\tret\nS0_B3::\n\tret\n";
    let c = code(text);
    let b2 = c.entry("S0_B2").unwrap();
    assert!(b2.visible && !b2.back && !b2.named && !b2.tainted && !b2.odd);
    // Named by a jump on a later line: a back edge.
    assert!(c.entry("S0_B1").unwrap().back);
    // Exported and local labels are not plain.
    assert!(c.entry("S0_B3").unwrap().odd);
    assert!(c.entry(".local").unwrap().odd);
    // Within reach of a relative jump.
    assert!(c.entry(".local").unwrap().tainted);
    // Named in other text too: a use beyond its line and its jumps.
    let others = ldh_gb::sm83::parse_text(text).0;
    let uses: HashMap<&str, usize> = [("S0_B2", 3)].into();
    let c = Code::build(others, &uses);
    assert!(c.entry("S0_B2").unwrap().named && !c.entry("S0_B2").unwrap().visible);
}

/// A local label is its global label's (RGBDS scopes `.next` under the
/// last plain label before it), so a jump to `.next` reaches its own
/// scope's, not the section's last `.next` (review rv-solver F3).
#[test]
fn a_jump_to_a_local_label_reaches_its_own_scopes() {
    let c = code(
        "Fa:\n\tjr nz, .next\n\tret\n.next:\n\tret\nFb:\n\tjr .next\n.next:\n\tret\nFc:\n\tjp Fa.next\n",
    );
    let locals: Vec<usize> = c
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.label.as_deref() == Some(".next"))
        .map(|(i, _)| i)
        .collect();
    let [fa_next, fb_next] = locals[..] else {
        panic!("{locals:?}")
    };
    assert_eq!(edges(&c, "Fa")[0], Edge::Cond(fa_next));
    assert_eq!(edges(&c, "Fb"), [Edge::Jump(fb_next)]);
    // Written out in full, the global label names the scope.
    assert_eq!(edges(&c, "Fc"), [Edge::Jump(fa_next)]);
    // `Fc`'s jump is a later line's: a back edge to `Fa.next` alone.
    assert!(c.blocks[fa_next].entry.back && !c.blocks[fb_next].entry.back);
    assert!(c.entry("Fa.next").unwrap().back && !c.entry("Fb.next").unwrap().back);
}
