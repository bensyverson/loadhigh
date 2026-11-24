//! Leaf CF81Kl: an expression (or the `let`s live beside it) needing more
//! than the eight bytes of HRAM temporaries (patterns.md §1's `hT0`…`hT7`):
//! the bytes past them live in a static spill area of the script or
//! routine (06 ▸ Frames: a static frame per routine; a script's code runs
//! to its wait unentered, D-EVENT-CYCLE keeping an `emit` from entering
//! it again). Built through gbcli and compared with the interpreter tick
//! by tick.

use crate::rv114_probes::{must_agree, ticks};

/// The scroller's Walker shape: `px` locals held across a `fn` call whose
/// arguments need more temporaries of their own, in a pooled actor (two
/// slots run the one script, its spill area shared between their turns),
/// a sum of many `px` terms, an `emit` with `let`s past eight bytes live
/// across it, and a `fn` whose own body needs a spill.
const WALKER: &str = r#"game Spills { target: dmg, edition: 1 }
var seen: u16 = 0
var heard: u8 = 0
var sum: px = 0
fn probe(m: u8, x: px, y: px) -> bool {
  return (x as i16) + (y as i16) + (m as i16) > 100
}
fn wide(a: px, b: px) -> px {
  let p = a + 1
  let q = b + 2
  let r = a - b
  return p + q + r + (a - 3)
}
actor Walker 16x16 {
  dir: i8 = 1
  hits: u8 = 0
  every frame {
    let ax = if dir > 0 { pos.x + 16 } else { pos.x - 1 }
    let wall = probe(2, ax, pos.y + 8)
    let ground = probe(3, ax, pos.y + 16)
    if wall || !ground { dir = -dir }
    if dir > 0 { pos.x += 0.5 } else { pos.x -= 0.5 }
    if wall { hits +%= 1 }
    let a = pos.x + 1
    let b = pos.y + 2
    let c = a + b
    emit ping
    sum = a + b + c + (pos.x - 3) + wide(a, b)
  }
}
pool walkers: Walker[2]
scene S {
  on ping { heard +%= 1 }
  spawn Walker(pos: (40, 50)) in walkers
  spawn Walker(pos: (60, 30), dir: -1) in walkers
  loop {
    seen +%= 1
    yield
  }
}
start S
"#;

#[test]
fn an_expression_past_eight_bytes_of_temporaries_agrees_with_the_interpreter() {
    must_agree("spill-walker", WALKER, &ticks(40));
}

/// A temporary past `hT7` that reached ldh-gb unspilled (review rv148: the
/// effect player's code is taken out before spills are placed) is refused
/// at emit, never addressed past the eight HRAM bytes, wherever it is: a
/// script's op, a routine's, a text hole, a two-byte one ending past them.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_ldh_gb_refuses_a_temporary_past_the_eight_bytes() {
    use ldh_ir::lir::{Op, Operand, TEMP_BYTES, TextPiece};
    use ldh_tables::Scalar;

    const SRC: &str = r#"game Unspilled { target: dmg, edition: 1 }
var n: u8 = 0
fn twice(x: u8) -> u8 {
  return x +% x
}
scene S {
  every frame {
    n +%= 1
    text "N{twice(n)}" at (1, 1)
  }
}
start S
"#;
    let parses = vec![ldh_syntax::check("unspilled.ldh", SRC)];
    let checked = ldh_check::check(&parses);
    // The lowering's own LIR: the passes inline `twice`, leaving no routine.
    let lir = ldh_lower::lower(&checked).expect("lowers");
    ldh_gb::emit(&lir).expect("the program as lowered emits");
    let past = |index: u8, ty: Scalar| Operand::Tmp { index, ty };
    let store = |o: Operand| Op::Copy {
        dst: o,
        src: Operand::Imm {
            value: 1,
            ty: Scalar::U8,
        },
    };
    let mut cases = Vec::new();
    let mut script = lir.clone();
    script.scripts[0].blocks[0]
        .ops
        .push(store(past(TEMP_BYTES, Scalar::U8)));
    cases.push(("a script's op", script));
    let mut routine = lir.clone();
    routine.routines[0].blocks[0]
        .ops
        .insert(0, store(past(TEMP_BYTES + 3, Scalar::U8)));
    cases.push(("a routine's op", routine));
    let mut wide = lir.clone();
    wide.scripts[0].blocks[0]
        .ops
        .push(store(past(TEMP_BYTES - 1, Scalar::U16)));
    cases.push(("a two-byte one from hT7", wide));
    let mut hole = lir.clone();
    let mut found = false;
    for s in &mut hole.scripts {
        for b in &mut s.blocks {
            for op in &mut b.ops {
                if let Op::Text { pieces, .. } = op {
                    for p in pieces {
                        if let TextPiece::U8(o) = p {
                            *o = past(TEMP_BYTES, Scalar::U8);
                            found = true;
                        }
                    }
                }
            }
        }
    }
    assert!(found, "a u8 hole");
    cases.push(("a text hole", hole));
    for (what, p) in cases {
        match ldh_gb::emit(&p) {
            Err(ldh_gb::EmitError::Lir(why)) => {
                assert!(why.contains("past hT7"), "{what}: {why}")
            }
            other => panic!("{what}: {:?}", other.map(|_| "emitted")),
        }
    }
}
