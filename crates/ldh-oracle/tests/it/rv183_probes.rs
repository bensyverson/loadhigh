//! Review rv183 of commit 08342d92 (a say of a text known at the await,
//! wrapped on the ROM by textwait.asm ▸ TwNextLine). Names carry the
//! `rv183-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{agrees_or_is_refused, must_agree};
use crate::text_waits::{box_series, input};

const GAP: u32 = 8;

fn presses(n: u32) -> Vec<(u32, &'static [&'static str])> {
    (1..=n).map(|k| (k * GAP, &["a"][..])).collect()
}

fn agree(name: &str, src: &str, top: usize, pages: u32, sample: &[u32]) {
    let ticks = (pages + 2) * GAP;
    must_agree(name, src, &input(ticks, &presses(pages)));
    let at: Vec<u32> = sample.iter().map(|k| k * GAP + GAP - 3).collect();
    if let Some(d) = box_series(&format!("{name}-cells"), src, &presses(pages), &at, top) {
        assert!(d.is_empty(), "{name}:\n{}", d.join("\n"));
    }
}

/// F1: a stored-text hole followed by a `u8` hole. The buffer's room for
/// the stored text is 128 less the later hole's widest (3), so a stored
/// literal of 126 glyphs passes TsFits' room of 125 and is dropped whole
/// on the ROM, while the interpreter shows all 127 glyphs (within the
/// 128 the ruling says must match exactly).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f1_stored_text_then_a_hole_within_128_glyphs() {
    let q = "ABCDE ".repeat(21);
    assert_eq!(q.len(), 126);
    let src = format!(
        r#"game Rv183Cut {{ target: dmg, edition: 1 }}
var n: u8 = 5
var kept: text = "H{{n}}"
var q: text = "{q}"
var step: u8 = 0
scene S {{
  messages rows 4 at row 14
  wait 1
  await say "{{q}}{{n}}" speed max
  step = 1
  loop {{ yield }}
}}
start S
"#
    );
    agree("rv183-f1", &src, 14, 3, &[0, 1, 2]);
}

/// F1 at its smallest: a stored text of 10 glyphs before a `u16` hole of
/// one digit, 16 glyphs in all, fits (control: the room is 123).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f1_control_a_short_stored_text_then_a_hole_agrees() {
    let src = r#"game Rv183Short { target: dmg, edition: 1 }
var n: u16 = 7
var kept: text = "H{n}"
var q: text = "SHORT TEXT"
var step: u8 = 0
scene S {
  messages rows 2 at row 16
  wait 1
  await say "{q} {n}" speed max
  step = 1
  loop { yield }
}
start S
"#;
    agree("rv183-f1c", src, 16, 2, &[0, 1]);
}

/// F2: inside a stored template, a hole is checked at its widest too: a
/// stored text of 126 literal glyphs then a `u8` showing one digit is 127
/// glyphs, which the interpreter shows; the ROM's TsFits wants 3 cells
/// for the hole and drops it (or the lowering refuses the template).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f2_stored_template_whose_widest_passes_128() {
    let x = "ABCDE ".repeat(21);
    let src = format!(
        r#"game Rv183Inner {{ target: dmg, edition: 1 }}
var n: u8 = 5
var q: text = "{x}{{n}}"
var step: u8 = 0
scene S {{
  messages rows 4 at row 14
  wait 1
  await say q speed max
  step = 1
  loop {{ yield }}
}}
start S
"#
    );
    agree("rv183-f2", &src, 14, 3, &[0, 1, 2]);
}

/// F1's root on the older path: a `text … at` of the same template. If
/// this fails too, the cut is textstore.asm's widest-based room, which
/// the say inherited, not something 08342d92 wrote.
#[test]
fn rv183_f1_root_the_same_cut_on_a_text_statement() {
    let q = "ABCDE".repeat(5);
    let pad = "P".repeat(101);
    let src = format!(
        r#"game Rv183Text {{ target: dmg, edition: 1 }}
var n: u8 = 5
var kept: text = "H{{n}}"
var q: text = "{pad}{q}"
var step: u8 = 0
scene S {{
  wait 1
  text "{{q}}{{n}}" at (0, 0)
  step = 1
  loop {{ yield }}
}}
start S
"#
    );
    must_agree("rv183-f1t", &src, &crate::rv114_probes::ticks(6));
    if let Some(d) = crate::text_cells::cell_differences("rv183-f1t-cells", &src, 5) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Suspected leaf e1CfjV: two members of a pool in `await say` at once
/// would share one trail's block. Unreachable: a built-in `await` in a
/// pooled kind's code is refused by name (text_waits.rs ▸ await_builtin).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_e1cfjv_a_pooled_kinds_say_is_refused_by_name() {
    let src = r#"game Rv183Pool { target: dmg, edition: 1 }
var n: u8 = 5
pool talkers: Talker[2]
actor Talker 8x8 {
  id: u8 = 0
  await say "MEMBER {id} SAYS {n} THINGS IN A TEXT THAT PAGES ON" speed max
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  spawn Talker(pos: (0, 0), id: 1) in talkers
  spawn Talker(pos: (8, 0), id: 2) in talkers
  loop { yield }
}
start S
"#;
    agrees_or_is_refused("rv183-pool", src, &input(60, &presses(6)), "pooled kind");
}

/// say_wrap66's `two_says_at_once_keep_their_own_pages` compares the trace
/// alone; this compares the box's cells for the same program, where the
/// scene's and the actor's says type into one box at once.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_two_says_at_once_agree_cell_for_cell() {
    let src = r#"game Rv183Two { target: dmg, edition: 1 }
var n: u8 = 5
var a: u8 = 0
var b: u8 = 0
actor Talker 8x8 {
  await say "ACTOR SAYS {n} THINGS IN A TEXT THAT PAGES" speed max
  b = 1
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  spawn Talker(pos: (0, 0))
  await say "SCENE SAYS {n} OTHER THINGS IN A LONGER TEXT THAT PAGES TWICE OVER" speed max
  a = 1
  loop { yield }
}
start S
"#;
    agree("rv183-two", src, 16, 7, &[0, 1, 2, 3, 4, 5]);
}

/// `say q` of a stored template `tpl` (its holes read when shown from
/// `vars`): the interpreter shows every glyph; the ROM must too while
/// the whole is within 128.
fn say_stored(name: &str, vars: &str, tpl: &str) {
    let src = format!(
        r#"game Rv183Desc {{ target: dmg, edition: 1 }}
{vars}
var q: text = "{tpl}"
var step: u8 = 0
scene S {{
  messages rows 4 at row 14
  wait 1
  await say q speed max
  step = 1
  loop {{ yield }}
}}
start S
"#
    );
    agree(name, &src, 14, 3, &[0, 1, 2]);
}

/// A `u16` hole of one digit after 126 glyphs (its widest is five cells).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f2_a_u16_hole_in_a_stored_template_within_128() {
    let x = "ABCDE ".repeat(21);
    say_stored("rv183-f2u16", "var w: u16 = 7", &format!("{x}{{w}}"));
}

/// A `u16` hole padded to a width, 128 glyphs in all.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f2_a_u16_hole_with_a_width_fills_128_exactly() {
    let x = "ABCDE ".repeat(20);
    say_stored(
        "rv183-f2u16w",
        "var w: u16 = 4660",
        &format!("{x}ABC{{w:5}}"),
    );
}

/// A fixed-point hole (widest eight cells) showing three, after 124.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f2_a_fixed_hole_in_a_stored_template_within_128() {
    let x = "ABCDE ".repeat(20);
    say_stored("rv183-f2fx", "var f: fx = 1.5", &format!("{x}ABCD{{f}}"));
}

/// The same with a negative value, 128 glyphs exactly.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f2_a_negative_fixed_hole_fills_128_exactly() {
    let x = "ABCDE ".repeat(20);
    say_stored("rv183-f2fxn", "var f: fx = -0.5", &format!("{x}ABCD{{f}}"));
}

/// A stored text nested in a stored template, a `u8` hole after it: the
/// nested text shows 126 glyphs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv183_f2_a_nested_stored_text_then_a_hole_within_128() {
    let x = "ABCDE ".repeat(20);
    let vars = format!("var n: u8 = 5\nvar p: text = \"{x}ABCDE{{n}}\"");
    say_stored("rv183-f2nest", &vars, "{p}{n}");
}
