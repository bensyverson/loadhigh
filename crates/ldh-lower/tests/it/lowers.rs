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
                    !(matches!(b.term, Term::WaitTicks { .. }) && trail.shape != Shape::T),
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
                var a: u8 = 0\n\
                scene S {\n  par {\n    a += 1\n  } with {\n    a += 2\n  }\n  loop { yield }\n}\n\
                start S\n";
    let e = lower_text("par", text).expect_err("par is not lowered yet");
    assert!(e.to_string().contains("par"), "{e}");
}

/// A vector times or divided by a scalar other than a `Dir`'s unit is a
/// fixed-point `*` or `/` per component, which ldh-gb has no row for:
/// refused by name, compound or not (leaf iR9IiD).
#[test]
fn a_vector_scaled_by_a_number_is_refused_by_name() {
    for (line, what) in [
        ("vel *= 2", "a fixed-point `*`"),
        ("vel *%= 2", "a fixed-point `*`"),
        ("vel /= 2", "a fixed-point `/`"),
        ("vel = vel * 0.5", "a fixed-point `*`"),
    ] {
        let text = format!(
            "game G {{ target: dmg, edition: 1 }}\n\
             var vel: vel2 = (1.0, 2.0)\n\
             scene S {{\n  every frame {{ {line} }}\n}}\n\
             start S\n"
        );
        let e = lower_text("scaled", &text).expect_err(line);
        assert!(e.to_string().contains(what), "{line}: {e}");
    }
}

/// A scalar fixed-point `*` lowers only by a constant power of two at most
/// 1 (a right shift, which floors as the product's does; leaf s0NPO7,
/// the scroller's `(sign(dx) as fx) * 0.5`); any other is refused by name
/// rather than reaching ldh-gb, which has no row for it.
#[test]
fn a_fixed_point_product_lowers_only_by_a_power_of_two_at_most_one() {
    let program = |line: &str| {
        format!(
            "game G {{ target: dmg, edition: 1 }}\n\
             var f: fx = 1.5\n\
             var g: fx = 0.75\n\
             scene S {{\n  every frame {{ {line} }}\n}}\n\
             start S\n"
        )
    };
    for line in ["f = f * 0.5", "f = 0.25 * f", "f = f * 1.0"] {
        let text = program(line);
        if let Err(e) = lower_text("halved", &text) {
            panic!("{line}: {e}");
        }
    }
    for line in ["f = f * g", "f = f * 0.75", "f = f * 2.0"] {
        let text = program(line);
        let e = lower_text("product", &text).expect_err(line);
        assert!(e.to_string().contains("a fixed-point `*`"), "{line}: {e}");
    }
}
