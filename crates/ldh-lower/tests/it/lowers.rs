//! Criterion ZzE (library half): every order program lowers to LIR, the
//! LIR reads back from its JSON unchanged, and its code keeps the
//! invariants the backend relies on. A construct this slice does not lower
//! is refused by name, never lowered by improvisation.

use ldh_ir::lir::{self, Shape, Term};

use crate::support::{ORDER, lower, lower_text};

#[test]
fn every_order_program_lowers_and_its_json_reads_back() {
    for name in ORDER {
        let p = lower(name);
        let json = serde_json::to_string(&p).unwrap();
        let back: lir::Program = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p, "{name}");
    }
}

/// Every block a terminator names exists, and every wait sits in a trail
/// whose shape allows it: no wait in a D handler, no `wait N` in an R
/// trail (06 ▸ Trails: the lowering asserts the `waits` fact).
#[test]
fn every_terminator_names_a_block_and_every_wait_fits_its_trail() {
    for name in ORDER {
        let p = lower(name);
        for s in &p.scripts {
            let trail = match s.owner {
                lir::ScriptOwner::Kind(k) => &p.kinds[k].trails[s.trail],
                lir::ScriptOwner::Scene(sc) => &p.scenes[sc].trails[s.trail],
            };
            assert!(s.entry < s.blocks.len(), "{name} {}", s.name);
            for b in &s.blocks {
                let targets: Vec<usize> = match &b.term {
                    Term::Goto(t) => vec![*t],
                    Term::If {
                        then, otherwise, ..
                    } => vec![*then, *otherwise],
                    Term::WaitTicks { resume, .. }
                    | Term::WaitTicksOf { resume, .. }
                    | Term::Yield { resume }
                    | Term::WaitBetween { resume, .. }
                    | Term::Rejoin { join: resume, .. } => vec![*resume],
                    Term::WaitUntil { cond, resume } => vec![*cond, *resume],
                    Term::WaitEdge { edge, resume } => vec![*edge, *resume],
                    Term::ForPool { body, done, .. } | Term::ForNext { body, done, .. } => {
                        vec![*body, *done]
                    }
                    Term::Return | Term::End(_) | Term::GotoScene { .. } => vec![],
                };
                for t in targets {
                    assert!(t < s.blocks.len(), "{name} {}: block {t}", s.name);
                }
                let waits = matches!(
                    b.term,
                    Term::WaitTicks { .. }
                        | Term::WaitTicksOf { .. }
                        | Term::Yield { .. }
                        | Term::WaitUntil { .. }
                        | Term::WaitEdge { .. }
                );
                assert!(
                    !(waits && trail.shape == Shape::D),
                    "{name} {}: a wait in a D trail",
                    s.name
                );
                assert!(
                    !(matches!(b.term, Term::WaitTicks { .. } | Term::WaitTicksOf { .. })
                        && trail.shape != Shape::T),
                    "{name} {}: a timed wait off a T record",
                    s.name
                );
            }
        }
    }
}

#[test]
fn every_resumable_record_and_every_slot_lies_in_the_scene_union() {
    for name in ORDER {
        let p = lower(name);
        let m = &p.memory;
        let end = u32::from(m.union_start) + u32::from(m.union_len);
        for g in &p.groups {
            let size = p.kinds[g.kind].record_size;
            for &a in &g.slots {
                assert!(a >= m.union_start && u32::from(a) + u32::from(size) <= end);
                // No slot crosses a page (06 ▸ Memory layout).
                assert_eq!(a >> 8, (a + size - 1) >> 8, "{name}: slot at {a:#06x}");
            }
            // Each owner starts on a 16-byte boundary.
            assert_eq!(g.slots[0] % 16, 0, "{name}");
        }
        assert!(
            m.end <= 0xE000 - 256,
            "{name}: the stack's 256 bytes stay free"
        );
    }
}

#[test]
fn a_construct_this_slice_does_not_lower_is_refused_by_name() {
    let text = "game G { target: dmg, edition: 1 }\n\
                var n: u8 = 0\n\
                scene S {\n  race {\n    wait 1\n    cut { n += 1 }\n  } with { wait 9 }\n  loop { yield }\n}\n\
                start S\n";
    // A `par`, then a named `suspend`, until leaf V2ggwo lowered them;
    // then a race in a task, until leaf L8yS5B did; then a cut in a task,
    // until leaf jfh0SY did.
    let e = lower_text("branch-cut", text).expect_err("a cut in a branch is not lowered yet");
    assert!(e.to_string().contains("a `cut` in a `race` branch"), "{e}");
}

/// A vector times or divided by a scalar other than a `Dir`'s unit is a
/// fixed-point `*` or `/` per component (leaf iR9IiD refused them by name;
/// leaf qwbBR9 lowers them through math32.asm, patterns.md Errata 155, and
/// ldh-oracle's lang_arith.rs compares them with the interpreter): each
/// lowers, compound or not, a `Bin` a component.
#[test]
fn a_vector_scaled_by_a_number_lowers_a_bin_a_component() {
    for (line, op) in [
        ("vel *= 2", lir::Arith::Mul),
        ("vel *%= 2", lir::Arith::Mul),
        ("vel /= 2", lir::Arith::Div),
        ("vel = vel * 0.75", lir::Arith::Mul),
        ("vel = 0.75 * vel", lir::Arith::Mul),
    ] {
        let text = format!(
            "game G {{ target: dmg, edition: 1 }}\n\
             var vel: vel2 = (1.0, 2.0)\n\
             scene S {{\n  every frame {{ {line} }}\n}}\n\
             start S\n"
        );
        let p = lower_text("scaled", &text).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(bins(&p, op), 2, "{line}");
    }
}

/// The `Bin`s of `op` in a program's scripts and routines.
fn bins(p: &lir::Program, op: lir::Arith) -> usize {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .filter(|o| matches!(o, lir::Op::Bin { op: x, .. } if *x == op))
        .count()
}

/// A scalar fixed-point `*` by a constant power of two lowers as a shift
/// (leaf s0NPO7, the scroller's `(sign(dx) as fx) * 0.5`: right by a
/// fraction; leaf dxb8Ne: left by a whole one, `f * 2.0`), with no product;
/// any other is math32.asm's `Bin` `Mul` (leaf qwbBR9, which replaced this
/// test's refusal by name). `f * 2.0` was a product until dxb8Ne: the
/// shift is exact for a whole power of two.
#[test]
fn a_fixed_point_product_shifts_by_a_power_of_two() {
    let program = |line: &str| {
        format!(
            "game G {{ target: dmg, edition: 1 }}\n\
             var f: fx = 1.5\n\
             var g: fx = 0.75\n\
             scene S {{\n  every frame {{ {line} }}\n}}\n\
             start S\n"
        )
    };
    for line in [
        "f = f * 0.5",
        "f = 0.25 * f",
        "f = f * 1.0",
        "f = f * 2.0",
        "f = 4.0 * f",
    ] {
        let p = lower_text("halved", &program(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(bins(&p, lir::Arith::Mul), 0, "{line}");
    }
    for line in ["f = f * g", "f = f * 0.75", "f = f * 3.0", "f = f *% g"] {
        let p = lower_text("product", &program(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(bins(&p, lir::Arith::Mul), 1, "{line}");
    }
}

/// `wait n` of a computed one- or two-byte count lowers to
/// `Term::WaitTicksOf` (patterns.md Errata 156); a four-byte count, which
/// the T record's two-byte timer cannot hold, and a constant past 65,535
/// are refused by name.
#[test]
fn a_computed_wait_count_of_two_bytes_at_most_lowers() {
    let program = |line: &str| {
        format!(
            "game G {{ target: dmg, edition: 1 }}\n\
             var n: u8 = 3\n\
             var w: u16 = 300\n\
             var big: u32 = 5\n\
             scene S {{\n  loop {{ {line} }}\n}}\n\
             start S\n"
        )
    };
    for line in ["wait n", "wait w", "wait n * 2 + 1"] {
        let p = lower_text("wait", &program(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
        let of = p
            .scripts
            .iter()
            .flat_map(|s| &s.blocks)
            .filter(|b| matches!(b.term, Term::WaitTicksOf { .. }))
            .count();
        assert_eq!(of, 1, "{line}");
    }
    for (line, what) in [
        (
            "wait big",
            "a `wait` of a computed count wider than two bytes",
        ),
        ("wait 70000", "a `wait` past 65,535 ticks"),
    ] {
        let e = lower_text("wait", &program(line)).expect_err(line);
        assert!(e.to_string().contains(what), "{line}: {e}");
    }
}
