//! Leaf rFk4FV: the forms Pong brings beyond the order programs, where
//! they lower and where they are refused by name.

use ldh_ir::lir::{self, Cond, Op, Operand, Term};
use ldh_lower::LowerError;

use crate::support::lower_text;

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// Every operand of every op and branch in the program.
fn operands(p: &lir::Program) -> Vec<Operand> {
    let mut out = Vec::new();
    for s in &p.scripts {
        for b in &s.blocks {
            for op in &b.ops {
                match op {
                    Op::Copy { dst, src } | Op::Cast { dst, src } => {
                        out.extend([dst.clone(), src.clone()]);
                    }
                    Op::Bin { dst, a, b, .. } => out.extend([dst.clone(), a.clone(), b.clone()]),
                    _ => {}
                }
            }
            if let Term::If {
                cond: Cond::Compare { a, b, .. },
                ..
            } = &b.term
            {
                out.extend([a.clone(), b.clone()]);
            }
        }
    }
    out
}

const HEAD: &str = "game P { target: dmg, edition: 1 }
sprite dot 8x8 (d)
";

/// Refused until leaf WDy6qg lowered computed bounds (rand_spans.rs).
#[test]
fn rand_with_computed_bounds_lowers() {
    let text = format!(
        "{HEAD}var n: u8 = 3\nvar r: u8 = 0\nscene S {{\n  every frame {{ r = rand(0, n) }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    lower_text("p", &text).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_guard_let_reference_a_kill_can_end_is_refused() {
    refused(
        &format!(
            "{HEAD}actor B 8x8 sprite dot {{\n  every frame {{ kill }}\n}}\nscene S {{\n  guard let b = spawn B(pos: (1, 2)) else {{ goto S }}\n  b.pos = (3, 4)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a reference to an actor a `kill` can end",
    );
}

/// Leaf nKrsTG: a `kill` in a kind's main script ends an actor too; the
/// search for one looked at handlers and scenes only.
#[test]
fn a_guard_let_reference_a_main_scripts_kill_can_end_is_refused() {
    refused(
        &format!(
            "{HEAD}actor B 8x8 sprite dot {{\n  wait 5\n  kill\n}}\nscene S {{\n  guard let b = spawn B(pos: (1, 2)) else {{ goto S }}\n  b.pos = (3, 4)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a reference to an actor a `kill` can end",
    );
}

#[test]
fn a_single_kinds_field_is_its_slots_address_once_placed() {
    let text = format!(
        "{HEAD}var w: u8 = 0
actor B 8x8 sprite dot {{
  n: u8 = 0
  every frame {{ n += 1 }}
}}
actor C 8x8 sprite dot {{
  every frame {{
    if B.alive {{
      if B.n > 3 {{ w = 1 }}
    }}
  }}
}}
scene S {{
  spawn B(pos: (1, 2))
  spawn C(pos: (1, 2))
  loop {{ yield }}
}}
start S
"
    );
    let p = lower_text("p", &text).unwrap_or_else(|e| panic!("{e}"));
    let ops = operands(&p);
    assert!(
        !ops.iter().any(|o| matches!(o, Operand::Single { .. })),
        "{ops:?}"
    );
    let b = p
        .groups
        .iter()
        .find(|g| p.kinds[g.kind].name == "B")
        .unwrap();
    let n = p.kinds[b.kind]
        .fields
        .iter()
        .find(|f| f.name == "n")
        .unwrap();
    let at = b.slots[0] + n.offset;
    assert!(
        ops.iter()
            .any(|o| matches!(o, Operand::Abs { address, .. } if *address == at)),
        "{at:#06x} in {ops:?}"
    );
    // K6: the slot test reads the slot's first byte.
    assert!(
        ops.iter()
            .any(|o| matches!(o, Operand::Abs { address, .. } if *address == b.slots[0])),
        "{ops:?}"
    );
}

#[test]
fn an_on_hit_binders_field_is_read_through_the_other_slot() {
    let text = format!(
        "{HEAD}var w: u8 = 0
actor B 8x8 sprite dot {{
  on hit C as c {{
    if c.pos.x < pos.x {{ w = 1 }}
  }}
}}
actor C 8x8 sprite dot {{ }}
scene S {{
  spawn B(pos: (1, 2))
  spawn C(pos: (1, 2))
  loop {{ yield }}
}}
start S
"
    );
    let p = lower_text("p", &text).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        operands(&p)
            .iter()
            .any(|o| matches!(o, Operand::Other { .. })),
        "no read through the other slot"
    );
}
