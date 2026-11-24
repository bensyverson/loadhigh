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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_a_spawn_whose_argument_is_its_own_target_reads_the_old_value() {
    must_agree("rv185-spawnself", SPAWN_SELF, &ticks(4));
}

/// The full pool twin of [`SPAWN_SELF`]: `r` becomes none, the argument
/// is not stored.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_a_spawn_whose_argument_is_its_own_target_in_a_full_pool() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_three_stored_texts_fill_128() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_three_stored_texts_with_pieces_between() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_empty_stored_texts_around_a_full_one() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_u8_holes_at_each_digit_count_fill_128() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_u16_holes_at_each_digit_count_fill_128() {
    u16_tail("rv185-u16-9999", 9999, 124, "{w}");
    u16_tail("rv185-u16-10000", 10000, 123, "{w}");
    u16_tail("rv185-u16-65535", 65535, 123, "{w}");
    u16_tail("rv185-u16-999", 999, 125, "{w}");
    u16_tail("rv185-u16-1000", 1000, 124, "{w}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_u16_holes_with_widths_fill_128() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_a_say_of_two_stored_texts_and_a_digit_within_128() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_fixed_holes_in_each_format_fill_128() {
    fx_tail("rv185-fx-p2n", "fx", "-1.25", 123, "{f:.2}");
    fx_tail("rv185-fx-p2r", "fx", "0.99609375", 124, "{f:.2}");
    fx_tail("rv185-fx-p0", "fx", "-0.5", 126, "{f:.0}");
    fx_tail("rv185-fx-w6", "fx", "1.5", 122, "{f:6}");
    fx_tail("rv185-fx-z6", "fx", "-1.5", 122, "{f:06}");
    fx_tail("rv185-fx-plus", "fx", "1.5", 124, "{f:+}");
    fx_tail("rv185-fx-px", "px", "-300.5", 122, "{f}");
}

/// `depth` stored texts, each showing a letter and the one before it, the
/// innermost a fixed hole after `pad` glyphs, declared as `var`s.
fn nested_vars(depth: usize, pad: usize) -> String {
    let mut vars = format!(
        "var f: fx = 1.5\nvar t1: text = \"{}{{f}}\"\n",
        glyphs(pad, 0)
    );
    for k in 2..=depth {
        vars += &format!("var t{k}: text = \"{}{{t{}}}\"\n", glyphs(1, k), k - 1);
    }
    vars
}

/// [`nested_vars`], the outermost shown: both sides agree.
fn nested(name: &str, depth: usize, pad: usize) {
    text_agrees(name, &nested_vars(depth, pad), &format!("{{t{depth}}}"));
}

/// Eight deep (textstore.asm's TEXT_DEPTH), the fixed hole shown through
/// TsDry at the deepest level, 3 cells left: 7 + 118 + 3 = 128.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_eight_nested_texts_with_a_dry_fixed_hole_fill_128() {
    nested("rv185-nest8", 8, 118);
}

/// The ROM's TEXT_DEPTH is the language's limit, which the interpreter
/// reads from ldh-tables.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_the_roms_text_depth_is_the_languages_limit() {
    let asm = include_str!("../../../ldh-gb/src/textstore.asm");
    let line = format!("DEF TEXT_DEPTH EQU {}", ldh_tables::MAX_TEXT_DEPTH);
    assert!(asm.lines().any(|l| l == line), "{line}");
}

/// Eight deep, 47 glyphs: the limit, shown whole on both sides.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_eight_nested_texts_are_drawn_whole() {
    nested("rv185-nest8w", 8, 40);
}

/// Nine deep, 48 glyphs: 8 levels is the language's limit (rulings ▸
/// Hundred-seventeenth round 3), so the interpreter stops with the debug
/// check `text_too_deep` (ldh-interp text.rs ▸ render_hole). The ROM, past
/// TEXT_DEPTH, shows nothing more and runs on; past a debug check its
/// behavior is a debug-check divergence, as a stored text cut past 128
/// glyphs is, so nothing is compared: the program builds unchanged. This
/// probe asserted that both drew the text whole until the ruling.
#[test]
fn rv185_nine_nested_texts_stop_the_interpreter() {
    let src = format!(
        "game Rv185Text {{ target: dmg, edition: 1 }}\n{}\n\
         scene S {{\n  wait 1\n  text \"{{t9}}\" at (0, 0)\n  loop {{ yield }}\n}}\n\
         start S\n",
        nested_vars(9, 40)
    );
    let parses = vec![ldh_syntax::check("rv185-nest9.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code)
        .collect();
    assert!(errors.is_empty(), "checker errors {errors:?}");
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    let stop = (0..5).find_map(|_| interp.tick(&[]).err());
    assert_eq!(
        stop.as_ref().and_then(ldh_interp::RunError::debug_check),
        Some(&ldh_interp::DebugCheck::TextTooDeep { limit: 8 }),
        "{stop:?}"
    );
    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped the build: no gbcli (set LDH_GBCLI)");
        return;
    };
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = crate::support::workdir("rv185", "rv185-nest9");
    crate::built_roms::build(&bin, &work, "rv185-nest9", &asm);
}

/// Every hole kind in one stored template (TEXT_U8, TEXT_U16 and
/// TEXT_FIXED all assembled, so every short jump in the walk at its
/// longest), shown after a head and before a tail: 128 glyphs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv185_every_hole_kind_in_one_stored_template_fills_128() {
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
