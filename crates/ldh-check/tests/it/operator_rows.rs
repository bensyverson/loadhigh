//! An operator applied to two known types that 04 §6's tables give no row is
//! D-TYPE-MISMATCH naming both types and the operator (rulings ▸ Fifty-first
//! round 6, question 368 (a)). The survey this rests on found two pairs
//! programs use that the tables forgot, a `v2` with a `Dir` under `+` or `-`
//! and a frame compared with a frame, which are put to Ben, not refused.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "enum Mood { calm, angry }
var n: u8 = 0
var b: bool = false
var c: bool = true
var m: Mood = .calm
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = .up
var t: text = \"hi\"
";

fn all(body: &str) -> Vec<String> {
    let src = format!("{DECLS}proc go() {{\n{body}}}\n");
    checked(&src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.clone().unwrap_or_default()
            )
        })
        .collect()
}

fn one(body: &str, want: &str) {
    assert_eq!(all(body), [want], "{body}");
}

fn clean(body: &str) {
    assert_eq!(all(body), Vec::<String>::new(), "{body}");
}

// ---- refused: arithmetic --------------------------------------------------

#[test]
fn a_bool_times_a_number() {
    one(
        "  n = b * 2\n",
        "D-TYPE-MISMATCH: expected a number in operand of *, found bool (b) \
         | * takes no bool with u8: write a number on both sides",
    );
}

#[test]
fn two_bools_added() {
    one(
        "  let x = b + c\n  b = x\n",
        "D-TYPE-MISMATCH: expected a number in operand of +, found bool (b) \
         | + takes no bool with bool: write a number on both sides",
    );
}

#[test]
fn an_enum_plus_a_number() {
    one(
        "  n = m + 1\n",
        "D-TYPE-MISMATCH: expected a number in operand of +, found Mood (m) \
         | + takes no Mood with u8: write a number on both sides",
    );
}

#[test]
fn a_number_minus_an_enum_names_the_enum() {
    one(
        "  n = n - m\n",
        "D-TYPE-MISMATCH: expected a number in operand of -, found Mood (m) \
         | - takes no u8 with Mood: write a number on both sides",
    );
}

#[test]
fn a_remainder_of_a_bool() {
    one(
        "  n = b % 2\n",
        "D-TYPE-MISMATCH: expected a number in operand of %, found bool (b) \
         | % takes no bool with u8: write a number on both sides",
    );
}

#[test]
fn a_saturating_add_of_texts() {
    one(
        "  let x = t +| t\n  t = x\n",
        "D-TYPE-MISMATCH: expected a number in operand of +|, found text (t) \
         | +| takes no text with text: write a number on both sides",
    );
}

#[test]
fn a_remainder_of_two_vectors() {
    one(
        "  pos = pos % pos\n",
        "D-TYPE-MISMATCH: expected a number in operand of %, found v2 (pos) \
         | % takes no v2 with v2: a vector takes + and - with a vector, * and / with a number",
    );
}

#[test]
fn a_compound_assignment_to_a_bool() {
    one(
        "  b += 1\n",
        "D-TYPE-MISMATCH: expected a number in operand of +=, found bool (b) \
         | += takes no bool with u8: write a number on both sides",
    );
}

#[test]
fn a_compound_remainder_on_an_enum() {
    one(
        "  m %= 2\n",
        "D-TYPE-MISMATCH: expected a number in operand of %=, found Mood (m) \
         | %= takes no Mood with u8: write a number on both sides",
    );
}

#[test]
fn a_dir_plus_a_number() {
    one(
        "  let x = d + 1\n  pos = x\n",
        "D-TYPE-MISMATCH: expected a number in operand of +, found Dir (d) \
         | + takes no Dir with u8: write a number on both sides",
    );
}

// ---- refused: ordering ----------------------------------------------------

#[test]
fn ordering_two_enums() {
    one(
        "  b = m < m\n",
        "D-TYPE-MISMATCH: expected a number in operand of <, found Mood (m) \
         | Mood takes == and != only",
    );
}

#[test]
fn ordering_two_bools() {
    one(
        "  b = b >= c\n",
        "D-TYPE-MISMATCH: expected a number in operand of >=, found bool (b) \
         | bool takes == and != only",
    );
}

#[test]
fn ordering_two_vectors() {
    one(
        "  b = pos < pos\n",
        "D-TYPE-MISMATCH: expected a number in operand of <, found v2 (pos) \
         | v2 takes == and != only",
    );
}

// ---- not refused ----------------------------------------------------------

#[test]
fn rows_the_tables_have_check_clean() {
    clean(
        "  b = b == c\n  b = m != m\n  b = t == t\n  pos = pos + pos\n  \
         pos = pos - pos\n  pos = pos + vel\n  pos = pos * 2\n  pos = pos + d * 16\n  \
         pos = 16 * d\n  b = pos == pos\n  b = d == .up\n  n = n * 2\n  \
         pos = pos +| pos\n  pos = pos -| pos\n  pos = pos +% pos\n  vel = vel *% 2\n  \
         vel = 2 *% vel\n",
    );
}

#[test]
fn a_v2_with_a_dir_is_a_v2_sum() {
    // spikes/s4/topdown.ldh: `h.pos + d`. Rulings ▸ Fifty-third round 1,
    // question 407 (a): a `Dir` under `+` and `-` is a unit `v2`.
    let src = format!(
        "{DECLS}proc go() {{\n  let q = pos + d\n  let r = pos - d\n  pos = q\n  pos = r\n}}\n"
    );
    assert!(
        !checked(&src)
            .iter()
            .any(|x| x.code == ldh_diag::Code::TypeMismatch),
        "{src}"
    );
}

#[test]
fn two_frames_of_one_sprite_compare() {
    // crates/ldh-help/text/topics/input.md: `frame == lit`. Rulings ▸
    // Fifty-third round 2, question 408 (a).
    let src = "sprite dot 8x8 (lit, dim)\n\
               actor Dot 8x8 sprite dot {\n  on press a { frame = if frame == lit { dim } else { lit } }\n}\n";
    assert_eq!(checked(src), Vec::new());
}

/// Question 408 (a) gives `==` and `!=` to two frames, or two animations,
/// of one sprite; those of two sprites are D-TYPE-MISMATCH, as tile kinds
/// of two tilesets are.
#[test]
fn frames_or_animations_of_two_sprites_do_not_compare() {
    let src = "sprite dot 8x8 (lit, dim)\n\
               sprite cat 8x8 (sit, run) {\n  walk: [sit, run] every 8\n}\n\
               actor Cat 8x8 sprite cat {\n  yield\n}\n\
               actor Dot 8x8 sprite dot {\n  on press a {\n    if Cat.alive {\n      \
               let x: bool = frame == Cat.frame\n      let y: bool = anim != Cat.anim\n    }\n  }\n}\n";
    let codes: Vec<_> = checked(src).iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["D-TYPE-MISMATCH", "D-TYPE-MISMATCH"], "{src}");
}
