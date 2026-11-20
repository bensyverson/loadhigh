//! Review rv185's probes (e390c47f, 12725c66, 10a818cf, 13cb7156). Names
//! carry the `rv185-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// A spawn whose argument is the very place its value is stored in:
/// `r = spawn K(link: r)` reads the old `r`.
const SPAWN_SELF: &str = r#"game Rv185SpawnSelf { target: dmg, edition: 1 }
actor K 8x8 {
  v: u8 = 0
  link: K? = none
  loop { yield }
}
pool ks: K[3]
var r: K? = none
var got: u8 = 0
var none_link: u8 = 0
scene S {
  r = spawn K(v: 5) in ks
  r = spawn K(v: 9, link: r) in ks
  wait 1
  if let x = r {
    if let y = x.link { got = y.v * 10 + x.v }
  }
  loop { yield }
}
start S
"#;

#[test]
fn rv185_a_spawn_whose_argument_is_its_own_target_reads_the_old_value() {
    must_agree("rv185-spawnself", SPAWN_SELF, &ticks(4));
}

/// The full pool twin of [`SPAWN_SELF`]: `r` becomes none, the argument
/// is not stored.
#[test]
fn rv185_a_spawn_whose_argument_is_its_own_target_in_a_full_pool() {
    let src = SPAWN_SELF.replace("K[3]", "K[1]");
    must_agree("rv185-spawnselffull", &src, &ticks(4));
}

/// `n` glyphs of upper-case letters, starting at letter `from`.
fn glyphs(n: usize, from: usize) -> String {
    (0..n)
        .map(|i| char::from(b'A' + ((from + i) % 26) as u8))
        .collect()
}

/// `text "{show}" at (0, 0)` with `vars` declared: both sides agree on
/// the trace and on every drawn cell.
fn text_agrees(name: &str, vars: &str, show: &str) {
    let src = format!(
        "game Rv185Text {{ target: dmg, edition: 1 }}\n\
         {vars}\n\
         scene S {{\n  wait 1\n  text \"{show}\" at (0, 0)\n  loop {{ yield }}\n}}\n\
         start S\n"
    );
    must_agree(name, &src, &ticks(5));
    if let Some(d) = crate::text_cells::cell_differences(&format!("{name}-cells"), &src, 5) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

/// Three stored texts, 128 glyphs exactly: the recursion parks twice.
#[test]
fn rv185_three_stored_texts_fill_128() {
    let vars = format!(
        "var a: text = \"{}\"\nvar b: text = \"{}\"\nvar c: text = \"{}\"",
        glyphs(40, 0),
        glyphs(40, 5),
        glyphs(48, 11)
    );
    text_agrees("rv185-three", &vars, "{a}{b}{c}");
}

/// Three stored texts with literals and a digit between, 127 glyphs.
#[test]
fn rv185_three_stored_texts_with_pieces_between() {
    let vars = format!(
        "var n: u8 = 7\nvar a: text = \"{}\"\nvar b: text = \"{}\"\nvar c: text = \"{}\"",
        glyphs(40, 0),
        glyphs(40, 5),
        glyphs(44, 11)
    );
    text_agrees("rv185-threep", &vars, "{a}X{b}Y{c}{n}");
}

/// An empty stored text first, between and last, 128 glyphs.
#[test]
fn rv185_empty_stored_texts_around_a_full_one() {
    let vars = format!(
        "var n: u8 = 10\nvar e: text = \"\"\nvar a: text = \"{}\"",
        glyphs(126, 0)
    );
    text_agrees("rv185-empty", &vars, "{e}{a}{e}{n}{e}");
}

/// A stored template whose `u8` hole shows `v` after `pad` glyphs.
fn u8_tail(name: &str, v: u32, pad: usize) {
    let vars = format!("var n: u8 = {v}\nvar s: text = \"{}{{n}}\"", glyphs(pad, 0));
    text_agrees(name, &vars, "{s}");
}

#[test]
fn rv185_u8_holes_at_each_digit_count_fill_128() {
    u8_tail("rv185-u8-0", 0, 127);
    u8_tail("rv185-u8-9", 9, 127);
    u8_tail("rv185-u8-10", 10, 126);
    u8_tail("rv185-u8-99", 99, 126);
    u8_tail("rv185-u8-100", 100, 125);
    u8_tail("rv185-u8-255", 255, 125);
}

/// A stored template whose `u16` hole `show` shows `v` after `pad`.
fn u16_tail(name: &str, v: u32, pad: usize, show: &str) {
    let vars = format!(
        "var w: u16 = {v}\nvar s: text = \"{}{show}\"",
        glyphs(pad, 0)
    );
    text_agrees(name, &vars, "{s}");
}

#[test]
fn rv185_u16_holes_at_each_digit_count_fill_128() {
    u16_tail("rv185-u16-9999", 9999, 124, "{w}");
    u16_tail("rv185-u16-10000", 10000, 123, "{w}");
    u16_tail("rv185-u16-65535", 65535, 123, "{w}");
    u16_tail("rv185-u16-999", 999, 125, "{w}");
    u16_tail("rv185-u16-1000", 1000, 124, "{w}");
}

#[test]
fn rv185_u16_holes_with_widths_fill_128() {
    u16_tail("rv185-u16w8", 65535, 120, "{w:8}");
    u16_tail("rv185-u16w3", 65535, 123, "{w:3}");
    u16_tail("rv185-u16w5", 7, 123, "{w:5}");
}

/// A stored template whose fixed hole `show` of `ty` shows `v` after
/// `pad` glyphs.
fn fx_tail(name: &str, ty: &str, v: &str, pad: usize, show: &str) {
    let vars = format!(
        "var f: {ty} = {v}\nvar s: text = \"{}{show}\"",
        glyphs(pad, 0)
    );
    text_agrees(name, &vars, "{s}");
}

/// A say whose text holds two stored texts and a digit, 127 glyphs, into
/// its trail's buffer (text_waits.rs ▸ format, `into: Some(buf)`).
#[test]
fn rv185_a_say_of_two_stored_texts_and_a_digit_within_128() {
    use crate::text_waits::{box_series, input};
    let a = "ABCDE ".repeat(10);
    let b = "FGHIJ ".repeat(10) + "KLMN";
    assert_eq!(a.len() + b.len() + 3, 127);
    let src = format!(
        r#"game Rv185Say {{ target: dmg, edition: 1 }}
var n: u8 = 5
var kept: text = "H{{n}}"
var a: text = "{a}"
var b: text = "{b}"
var step: u8 = 0
scene S {{
  messages rows 4 at row 14
  wait 1
  await say "{{a}}{{b}} {{n}}X" speed max
  step = 1
  loop {{ yield }}
}}
start S
"#
    );
    const GAP: u32 = 8;
    let presses: Vec<(u32, &[&str])> = (1..=3).map(|k| (k * GAP, &["a"][..])).collect();
    must_agree("rv185-say", &src, &input(5 * GAP, &presses));
    let at: Vec<u32> = [0, 1, 2].iter().map(|k| k * GAP + GAP - 3).collect();
    if let Some(d) = box_series("rv185-say-cells", &src, &presses, &at, 14) {
        assert!(d.is_empty(), "rv185-say:\n{}", d.join("\n"));
    }
}

#[test]
fn rv185_fixed_holes_in_each_format_fill_128() {
    fx_tail("rv185-fx-p2n", "fx", "-1.25", 123, "{f:.2}");
    fx_tail("rv185-fx-p2r", "fx", "0.99609375", 124, "{f:.2}");
    fx_tail("rv185-fx-p0", "fx", "-0.5", 126, "{f:.0}");
    fx_tail("rv185-fx-w6", "fx", "1.5", 122, "{f:6}");
    fx_tail("rv185-fx-z6", "fx", "-1.5", 122, "{f:06}");
    fx_tail("rv185-fx-plus", "fx", "1.5", 124, "{f:+}");
    fx_tail("rv185-fx-px", "px", "-300.5", 122, "{f}");
}

/// `depth` stored texts, each showing a letter and the one before it, the
/// innermost a fixed hole after `pad` glyphs; the outermost shown.
fn nested(name: &str, depth: usize, pad: usize) {
    let mut vars = format!(
        "var f: fx = 1.5\nvar t1: text = \"{}{{f}}\"\n",
        glyphs(pad, 0)
    );
    for k in 2..=depth {
        vars += &format!("var t{k}: text = \"{}{{t{}}}\"\n", glyphs(1, k), k - 1);
    }
    text_agrees(name, &vars, &format!("{{t{depth}}}"));
}

/// Eight deep (textstore.asm's TEXT_DEPTH), the fixed hole shown through
/// TsDry at the deepest level, 3 cells left: 7 + 118 + 3 = 128.
#[test]
fn rv185_eight_nested_texts_with_a_dry_fixed_hole_fill_128() {
    nested("rv185-nest8", 8, 118);
}

/// Nine deep: past TEXT_DEPTH the ROM shows nothing more, while the
/// interpreter has no depth bound but `text_shows_itself` (ldh-interp
/// text.rs ▸ render_hole). 51 glyphs in all.
#[test]
#[ignore = "red probe: review rv185 F1, nine nested stored texts pass TEXT_DEPTH"]
fn rv185_nine_nested_texts_are_drawn_whole() {
    nested("rv185-nest9", 9, 40);
}

/// Every hole kind in one stored template (TEXT_U8, TEXT_U16 and
/// TEXT_FIXED all assembled, so every short jump in the walk at its
/// longest), shown after a head and before a tail: 128 glyphs.
#[test]
fn rv185_every_hole_kind_in_one_stored_template_fills_128() {
    let vars = format!(
        "enum Big {{ b, {long} }}\nvar e: Big = .b\nvar n: u8 = 0\nvar w: u16 = 65535\n\
         var f: fx = -0.5\nvar s: text = \"{pad}{{n}}{{w}}{{f}}{{e}}{{w:7}}\"",
        long = glyphs(20, 1).to_lowercase(),
        pad = glyphs(96, 0),
    );
    // 2 + 96 + 1 + 5 + 4 + 1 + 7, then 1 + 11: 128
    text_agrees(
        "rv185-kinds",
        &vars,
        &format!("HI{{s}}{{n}}{}", glyphs(11, 2)),
    );
}
