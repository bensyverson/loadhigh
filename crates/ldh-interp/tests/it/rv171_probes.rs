//! Review rv171's probes: fixed-point and bool holes at their boundaries
//! (03 ▸ Templates ▸ Formats, Revision 780; question 789).

use crate::waits::passes;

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
fn fx_extremes() {
    shows(
        "var lo: fx = -128\nvar hi: fx = 127.996\nvar m: fx = -127.996",
        &[
            ("{lo} {hi}", "-128 127.996"),
            ("{m}", "-127.996"),
            ("{lo:.8}", "-128.00000000"),
            ("{hi:.8}", "127.99609375"),
            ("{hi:.2} {hi:.0}", "128.00 128"),
            ("{m:.1}", "-128.0"),
        ],
    );
}

#[test]
fn px_extremes() {
    shows(
        "var lo: px = -32768\nvar hi: px = 32767.996\nvar m: px = -32767.996",
        &[
            ("{lo} {hi}", "-32768 32767.996"),
            ("{m}", "-32767.996"),
            ("{hi:.0} {m:.0}", "32768 -32768"),
            ("{lo:+} {hi:+}", "-32768 +32767.996"),
        ],
    );
}

#[test]
fn signs_and_zeros() {
    shows(
        "var z: fx = 0\nvar n: fx = -0.004\nvar q: fx = -0.25\nvar t: fx = 0.0625\nvar u: fx = -0.0625",
        &[
            ("[{z}][{z:.2}][{z:03}]", "[0][0.00][000]"),
            ("[{n:+}][{n:.0}][{q:.0}]", "[-0.004][0][0]"),
            ("[{n:06}][{n:3}]", "[-0.004][-0.004]"),
            ("[{t}][{u}]", "[0.063][-0.063]"),
            ("[{u:.3}]", "[-0.063]"),
        ],
    );
}

/// A value computed at run time, not a literal: -1/256 by subtraction,
/// and a bool from a comparison.
#[test]
fn computed_values() {
    shows(
        "var a: fx = 0\nvar s: fx = 0.004\nvar k: u8 = 3",
        &[
            ("[{a - s}][{k > 2}]", "[-0.004][true]"),
            ("[{k == 2}]", "[false]"),
        ],
    );
}

/// Integers keep their old formatting through the rewritten path.
#[test]
fn integers_unchanged() {
    shows(
        "var i: i8 = -5\nvar j: i8 = -128\nvar w: u16 = 65535\nvar z: u8 = 0",
        &[
            ("[{i:03}][{j:03}][{j:5}]", "[-05][-128][ -128]"),
            ("[{w:+}][{z:+}][{z:02}]", "[+65535][+0][00]"),
        ],
    );
}
