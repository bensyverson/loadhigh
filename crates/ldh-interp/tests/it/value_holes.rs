//! A `bool`'s hole and a fixed-point value's (rulings ▸ Hundred-ninth round
//! 2, question 789; 03 ▸ Templates ▸ Formats): a `bool` shows `true` or
//! `false`; a bare `fx` or `px` the shortest decimal that reads back to
//! it; `.N` N decimals rounded half away from zero; a width, a zero-padded
//! width and `+` pad and sign what the bare hole shows, the zeros after
//! the sign. Shown at once, stored, and copied from a local when stored.

use crate::waits::passes;

/// A scene that draws each row's template at (0, row) after `decls`, and
/// a test that expects each row's text shown. A row stays within the
/// screen's 20 columns.
fn shows(decls: &str, rows: &[(&str, &str)]) {
    let draws: String = rows
        .iter()
        .enumerate()
        .map(|(i, (t, _))| format!("  text \"{t}\" at (0, {i})\n"))
        .collect();
    let expects: String = rows
        .iter()
        .map(|(_, w)| format!("  expect shown(\"{w}\")\n"))
        .collect();
    passes(&format!(
        "{decls}
scene S {{
{draws}  wait 100
}}
start S
test T \"holes\" in S {{
  tick 2
{expects}}}
"
    ));
}

#[test]
fn a_bool_shows_true_or_false() {
    shows(
        "var b: bool = true\nvar c: bool = false",
        &[("{b} {c} {b && c}", "true false false")],
    );
}

/// 0.1 is 26/256, 1.996 is 511/256, -0.5 is -128/256 and 0.004 is 1/256.
#[test]
fn a_bare_fixed_point_hole_shows_its_shortest_decimal() {
    shows(
        "var a: fx = 0.1\nvar b: fx = 1.5\nvar c: fx = -0.5\nvar d: fx = 0.004\nvar e: fx = 1.996\nvar p: px = 3\nvar q: px = -300.25",
        &[
            ("{a} {b} {c}", "0.1 1.5 -0.5"),
            ("{d} {e}", "0.004 1.996"),
            ("{p} {q}", "3 -300.25"),
        ],
    );
}

#[test]
fn a_point_format_rounds_half_away_from_zero_with_a_carry() {
    shows(
        "var e: fx = 1.996\nvar h: fx = 0.5\nvar n: fx = -0.5\nvar t: fx = 0.0625\nvar p: px = 2",
        &[
            ("{e:.2} {e:.1}", "2.00 2.0"),
            ("{h:.0} {n:.0}", "1 -1"),
            ("{t:.3} {t:.2} {p:.1}", "0.063 0.06 2.0"),
        ],
    );
}

/// A value that rounds to zero shows no sign.
#[test]
fn a_negative_value_rounded_to_zero_shows_no_sign() {
    shows("var n: fx = -0.004", &[("{n:.2}|{n}", "0.00|-0.004")]);
}

#[test]
fn widths_and_signs_pad_the_shortest_decimal() {
    shows(
        "var b: fx = 1.5\nvar c: fx = -0.5\nvar z: fx = 0\nvar p: px = 3",
        &[
            ("[{b:6}][{c:06}]", "[   1.5][-000.5]"),
            ("[{b:+}][{c:+}][{z:+}]", "[+1.5][-0.5][+0]"),
            ("[{p:04}][{b:2}]", "[0003][1.5]"),
        ],
    );
}

/// A stored template keeps a top-level `var`'s hole as its place and
/// copies a parameter's value when stored (03 ▸ Templates).
#[test]
fn stored_and_copied_holes_show_alike() {
    passes(
        "var x: fx = 1.5
var lit: bool = true
var msg: text = \"\"
fn label(v: fx, b: bool) -> text {
  return \"{v:.2}/{b}/{v:+}\"
}
scene S {
  msg = \"{x} {lit}\"
  x = 2.25
  lit = false
  text msg at (0, 0)
  text label(0.75, true) at (0, 1)
  wait 100
}
start S
test T \"stored\" in S {
  tick 2
  expect shown(\"2.25 false\")
  expect shown(\"0.75/true/+0.75\")
}
",
    );
}
