//! The generic dataflow solver over a section's blocks (ldh-gb sm83
//! dataflow.rs; leaf g1BPEM), and liveness of `A` and the flags as its
//! backward instance (sm83 live.rs).

use std::collections::HashMap;

use ldh_gb::sm83::{Analysis, Code, Direction, Liveness, R8, order, parse_text, solve};

/// A counter's value: known, or different on different ways in.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Count {
    Is(u32),
    Varies,
}

/// Forward: node 0 starts the count at 0, `bump` nodes add one.
struct Counter {
    bump: Vec<usize>,
    succs: Vec<Vec<usize>>,
}

impl Analysis for Counter {
    type Fact = Count;
    fn join(&self, node: usize, from: &[Count]) -> Option<Count> {
        if node == 0 {
            return Some(Count::Is(0));
        }
        let first = *from.first()?;
        Some(if from.iter().all(|f| *f == first) {
            first
        } else {
            Count::Varies
        })
    }
    fn transfer(&self, node: usize, input: &Count, send: &mut dyn FnMut(usize, Count)) {
        let out = match input {
            Count::Is(k) if self.bump.contains(&node) => Count::Is(k + 1),
            other => *other,
        };
        for &s in &self.succs[node] {
            send(s, out);
        }
    }
}

#[test]
fn a_loop_head_meets_its_way_in_and_its_way_round() {
    // 0 -> 1 -> 2 -> 1 (back), 2 -> 3; node 2 bumps.
    let succs = vec![vec![1], vec![2], vec![1, 3], vec![]];
    let a = Counter {
        bump: vec![2],
        succs: succs.clone(),
    };
    let sol = solve(&a, &order(&succs, &[0], Direction::Forward)).expect("a fixpoint");
    assert_eq!(sol.input[1], Some(Count::Varies));
    assert_eq!(sol.input[3], Some(Count::Varies));
    // Without the bump, the way round agrees with the way in.
    let a = Counter {
        bump: vec![],
        succs: succs.clone(),
    };
    let sol = solve(&a, &order(&succs, &[0], Direction::Forward)).expect("a fixpoint");
    assert_eq!(sol.input[1], Some(Count::Is(0)));
    assert_eq!(sol.input[3], Some(Count::Is(0)));
}

#[test]
fn a_join_placed_before_its_predecessors_is_reached_in_one_pass_order() {
    // 0 -> 2 -> 1: node 1 comes first in index order but last in flow.
    let succs = vec![vec![2], vec![], vec![1]];
    assert_eq!(order(&succs, &[0], Direction::Forward), [0, 2, 1]);
    assert_eq!(order(&succs, &[0], Direction::Backward), [1, 2, 0]);
    let a = Counter {
        bump: vec![2],
        succs: succs.clone(),
    };
    let sol = solve(&a, &order(&succs, &[0], Direction::Forward)).expect("a fixpoint");
    assert_eq!(sol.input[1], Some(Count::Is(1)));
    assert_eq!(sol.from[1], [Count::Is(1)]);
}

#[test]
fn a_node_nothing_reaches_has_no_input() {
    let succs = vec![vec![], vec![0]];
    let a = Counter {
        bump: vec![],
        succs: succs.clone(),
    };
    let sol = solve(&a, &order(&succs, &[0], Direction::Forward)).expect("a fixpoint");
    assert_eq!(sol.input[1], None);
    // Every node is in the order, the unreached ones after the rest.
    assert_eq!(order(&succs, &[0], Direction::Forward), [0, 1]);
}

fn code(text: &str) -> Code {
    Code::build(parse_text(text).0, &HashMap::new())
}

/// The item index of the first line equal to `line`.
fn at(c: &Code, line: &str) -> usize {
    c.items
        .iter()
        .position(|i| i.to_string() == line)
        .unwrap_or_else(|| panic!("no {line}"))
}

#[test]
fn liveness_follows_a_jump_to_a_label_of_the_section() {
    let c = code("S0_B0:\n\tld a, 1\n\tjr Tail\nS0_B1:\n\tret\nTail:\n\txor a\n\tret\n");
    let l = Liveness::of(&c);
    let i = at(&c, "\tjr Tail");
    assert!(!l.live(i, true), "xor a kills A");
    assert!(!l.live(i, false), "xor a kills the flags");
    let c = code("S0_B0:\n\tld a, 1\n\tjr Tail\nS0_B1:\n\tret\nTail:\n\tadd 1\n\tret\n");
    let l = Liveness::of(&c);
    assert!(l.live(at(&c, "\tjr Tail"), true), "add reads A");
}

#[test]
fn liveness_reads_the_table_s_exact_uses() {
    for (op, a) in [
        ("cp a", false),
        ("sbc a", false),
        ("xor a", false),
        ("cp b", true),
    ] {
        let c = code(&format!("S0_B0:\n\tnop\n\t{op}\n\tld a, 3\n\tret\n"));
        let l = Liveness::of(&c);
        assert_eq!(l.live(at(&c, "\tnop"), true), a, "{op}");
    }
    // `sbc a` reads the carry.
    let c = code("S0_B0:\n\tnop\n\tsbc a\n\tor a\n\tret\n");
    assert!(Liveness::of(&c).live(at(&c, "\tnop"), false));
}

#[test]
fn liveness_round_a_loop_reaches_a_fixpoint() {
    // The flags at the `ld` are read at the head, a way round.
    let c = code(
        "S0_B0:\n\tld a, 1\nTop:\n\tjr c, Out\n\tld [hl], a\n\tjr Top\nOut:\n\txor a\n\tret\n",
    );
    let l = Liveness::of(&c);
    assert!(l.live(at(&c, "\tld [hl], a"), false));
    assert!(l.live(at(&c, "\tld [hl], a"), true), "the ld reads A");
    // An LIR block's label: neither is live where it begins.
    let c = code("S0_B0:\n\tld a, 1\n\tjr S0_B2\nS0_B1:\n\tret\nS0_B2:\n\tadd 1\n\tret\n");
    let l = Liveness::of(&c);
    assert!(!l.live(at(&c, "\tjr S0_B2"), true));
    // Out of the section, a call or a return: both may be read.
    for end in [
        "\tret\n",
        "\tcall X\n\tret\n",
        "\tjp Elsewhere\n",
        "\tjp hl\n",
    ] {
        let c = code(&format!("S0_B0:\n\tnop\n{end}"));
        let l = Liveness::of(&c);
        assert!(l.live(at(&c, "\tnop"), true), "{end}");
        assert!(l.live(at(&c, "\tnop"), false), "{end}");
    }
}

/// Whether `r` is live before the first line equal to `line`.
fn live_at(text: &str, line: &str, r: R8) -> bool {
    let c = code(text);
    Liveness::of(&c).live_reg(at(&c, line), r)
}

#[test]
fn b_and_c_are_dead_at_an_lir_block_s_label_and_d_and_e_pass_it() {
    // Step 4.6b (leaf xtKc8F): patterns.md §1's contract, BC dies at every
    // op boundary, so what a call, a return or a jump out reads of B and C
    // past an LIR label is nothing the label's ways in left there.
    let lir = "S0_B0:\n\tnop\n\tjr S0_B2\nS0_B1:\n\tret\nS0_B2:\n\tcall X\n\tret\n";
    assert!(!live_at(lir, "\tnop", R8::B));
    assert!(!live_at(lir, "\tnop", R8::C));
    assert!(live_at(lir, "\tnop", R8::D), "D passes the label");
    assert!(live_at(lir, "\tnop", R8::E), "E passes the label");
    // A line after the label that reads B before writing it still does:
    // the tracker may serve a load from B across a join.
    let read = "S0_B0:\n\tnop\n\tjr S0_B2\nS0_B1:\n\tret\nS0_B2:\n\tld a, b\n\tld c, 1\n\tret\n";
    assert!(live_at(read, "\tnop", R8::B));
    assert!(!live_at(read, "\tnop", R8::C), "C is written first");
    // So does one past a second LIR label.
    let two = "S0_B0:\n\tnop\n\tjr S0_B2\nS0_B1:\n\tret\nS0_B2:\n\tnop\nS0_B3:\n\tld a, c\n\tret\n";
    assert!(live_at(two, "\tnop", R8::C));
    // A and the flags are dead there whatever follows, as before.
    let c = code(read);
    let l = Liveness::of(&c);
    assert!(!l.live(at(&c, "\tnop"), true));
    assert!(!l.live(at(&c, "\tnop"), false));
}

#[test]
fn b_and_c_pass_a_fresh_label() {
    let fresh = "S0_B0:\n\tnop\n\tjr L_318\nS0_B1:\n\tret\nL_318:\n\tcall X\n\tret\n";
    for r in [R8::B, R8::C, R8::D, R8::E] {
        assert!(live_at(fresh, "\tnop", r), "{r:?}");
    }
    let written = "S0_B0:\n\tnop\n\tjr L_318\nS0_B1:\n\tret\nL_318:\n\tld bc, 3\n\tcall X\n\tret\n";
    assert!(!live_at(written, "\tnop", R8::B));
    assert!(!live_at(written, "\tnop", R8::C));
}

#[test]
fn a_call_reads_b_to_e_and_ends_what_a_label_passes_on() {
    let call = "S0_B0:\n\tnop\n\tcall X\n\tld bc, 0\n\tld de, 0\n\tret\n";
    for r in [R8::B, R8::C, R8::D, R8::E] {
        assert!(live_at(call, "\tnop", r), "{r:?}");
    }
    // A read after a call reads what the call left, not what the label's
    // ways in did.
    let after = "S0_B0:\n\tnop\n\tjr S0_B2\nS0_B1:\n\tret\nS0_B2:\n\tcall X\n\tld a, b\n\tret\n";
    assert!(!live_at(after, "\tnop", R8::B));
    assert!(live_at(after, "\tld a, b", R8::B));
}

#[test]
fn a_return_and_a_jump_out_read_b_to_e() {
    for end in ["\tret\n", "\tjp Elsewhere\n", "\tjp hl\n", "\trst $08\n"] {
        let text = format!("S0_B0:\n\tnop\n{end}");
        for r in [R8::B, R8::C, R8::D, R8::E] {
            assert!(live_at(&text, "\tnop", r), "{end} {r:?}");
        }
    }
    // Written before the return: dead.
    let text = "S0_B0:\n\tnop\n\tld b, 1\n\tld e, a\n\tret\n";
    assert!(!live_at(text, "\tnop", R8::B));
    assert!(!live_at(text, "\tnop", R8::E));
    assert!(live_at(text, "\tnop", R8::C));
}

#[test]
fn the_lir_labels_whose_code_reads_b_or_c_first_are_listed() {
    let c =
        code("S0_B0:\n\tld bc, 1\nS0_B1:\n\tld a, c\n\tret\nS0_B2:\n\tld c, 2\n\tld a, c\n\tret\n");
    let l = Liveness::of(&c);
    assert_eq!(l.label_reads(), [("S0_B1".to_owned(), R8::C)]);
}
