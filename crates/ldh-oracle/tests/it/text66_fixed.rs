//! Leaf yQCnCW (2): fixed-point text holes on the ROM (03 ▸ Templates ▸
//! Formats; rulings ▸ Hundred-ninth round 2, question 789; patterns.md
//! Errata 241): bare, the shortest decimal that reads back; `.N` rounded
//! half away from zero; a width, a zero-padded width and `+` on the bare
//! decimal. The interpreter's source is ldh-tables decimal.rs; the ROM's
//! glyphs are compared cell by cell with the interpreter's screen. Names
//! carry the `fx66-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// The edge cases: ties at three places (16/256 shows 0.063), the widest
/// values of each type, a negative value that rounds to zero at `.2`, a
/// carry into the whole part, and every format.
const EDGES: &str = r#"game Fx66Edges { target: dmg, edition: 1 }
var a: fx = 0.0625
var b: fx = -128.0
var c: fx = 127.99609375
var d: fx = -0.00390625
var e: fx = 1.99609375
var f: px = -32768.0
var g: px = 32767.99609375
var h: fx = -0.5
var z: fx = 0.0
scene S {
  text "{a} {b} {c}" at (0, 0)
  text "{d} {d:.2} {d:.3}" at (0, 1)
  text "{e:.2} {e:.0} {h:.0}" at (0, 2)
  text "{f}" at (0, 3)
  text "{g}" at (0, 4)
  text "{h:06}|{h:+}|{z:+}" at (0, 5)
  text "{a:8}|{c:.8}" at (0, 6)
  text "{f:.1}|{g:+}" at (0, 7)
  text "{z} {z:.2} {e} {d:5}" at (0, 8)
  loop { yield }
}
start S
"#;

#[test]
fn fixed_point_holes_at_their_edges_agree() {
    must_agree("fx66-edges", EDGES, &ticks(4));
    if let Some(d) = cell_differences("fx66-edgecells", EDGES, 4) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A spread of values: each page shows 16 `fx` values and 16 `px`
/// values, stepping by raw strides coprime to 256 so the pages meet many
/// fraction bytes, under negative and positive whole parts.
fn spread() -> String {
    let mut s = String::from(
        "game Fx66Spread { target: dmg, edition: 1 }\nvar x: fx = -3.0\nvar p: px = -2.5\nscene S {\n  loop {\n",
    );
    for r in 0..16 {
        s.push_str(&format!(
            "    text \"{{x}}  \" at (0, {r})\n    text \"{{p:.2}}  \" at (9, {r})\n    \
             x += 0.14453125\n    p += 0.37109375\n    yield\n"
        ));
    }
    s.push_str("    wait 4\n  }\n}\nstart S\n");
    s
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spread_of_fixed_point_values_shows_as_on_the_interpreter() {
    let src = spread();
    must_agree("fx66-spread", &src, &ticks(80));
    for n in [18, 38, 58, 78] {
        if let Some(d) = cell_differences("fx66-spreadcells", &src, n) {
            assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
        }
    }
}

/// Stored texts holding fixed-point holes: a `var`'s read when shown and
/// a parameter's copied when stored, `fx` and `px`, with formats.
const STORED: &str = r#"game Fx66Stored { target: dmg, edition: 1 }
var speed: fx = 1.5
var at: px = -12.25
var msg: text = "S{speed} A{at:.1}"
var kept: text
proc note(v: fx, w: px) {
  kept = "V{v:.2} W{w} {v:+}"
}
scene S {
  text msg at (0, 1)
  note(-0.75, 300.125)
  text kept at (0, 3)
  wait 2
  speed = -0.1
  at = 99.95
  note(2.0, -0.00390625)
  text msg at (0, 5)
  text kept at (0, 7)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_stored_texts_with_fixed_point_holes_agree() {
    must_agree("fx66-stored", STORED, &ticks(6));
    for n in [1, 5] {
        if let Some(d) = cell_differences("fx66-storedcells", STORED, n) {
            assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
        }
    }
}
