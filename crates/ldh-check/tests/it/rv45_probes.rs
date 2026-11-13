//! Review rv45's probes of the elaborator's `operands` judge (commit
//! 20244d3). Each `rv45_red_…` probe asserts what the design or today's
//! checker says and fails on the code as reviewed; `rv45_ok_…` probes
//! record what was checked and found sound. The comparisons with today's
//! checker run without the `core-typing` feature only (see `today`).

use ldh_check::core_lang::debug::{Probe, ProbeWant};

use super::core_elab::{DECLS, run};
use super::shadow::CORE_TYPING;

const MORE: &str = "var d: Dir = .up\nvar t: u32 = 0\nlet SH: u8 = 8\n";

fn new(line: &str, want: ProbeWant) -> Probe {
    run(&format!("{MORE}{line}"), want)
}

fn into(ty: &str, value: &str) -> Probe {
    new(&format!("var probe: {ty} = {value}"), ProbeWant::Declared)
}

fn nothing(value: &str) -> Probe {
    new(&format!("let probe = {value}"), ProbeWant::Nothing)
}

fn settled(value: &str) -> Probe {
    new(&format!("let probe = {value}"), ProbeWant::Settled)
}

/// Today's checker on the same program: each diagnostic as
/// `CODE [text] message`. None in shadow mode (tests/it/shadow.rs): there
/// `ldh_check::check` takes every judge-owned diagnostic from the
/// elaborator, so it is no oracle for the elaborator's probe, and today's
/// checker cannot run alone in that build (its judge sites are dropped at
/// compile time, src/shadow.rs). Each comparison holds without the feature.
fn today(line: &str) -> Option<Vec<String>> {
    if CORE_TYPING {
        return None;
    }
    let src = format!("{DECLS}{MORE}{line}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let at = |d: &ldh_diag::Diagnostic| src[d.primary.start..d.primary.end].trim().to_owned();
    let all = ldh_check::check(&[p]).diagnostics;
    let shown = all
        .iter()
        .filter(|d| d.code.name() != "L-UNUSED" && !d.code.name().starts_with("L-"));
    Some(
        shown
            .map(|d| format!("{} [{}] {}", d.code.name(), at(d), d.message))
            .collect(),
    )
}

/// As [`today`], with each remedy and fix, as the probe prints them.
fn today_full(line: &str) -> Option<Vec<String>> {
    if CORE_TYPING {
        return None;
    }
    let src = format!("{DECLS}{MORE}{line}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    let at = |d: &ldh_diag::Diagnostic| src[d.primary.start..d.primary.end].trim().to_owned();
    let all = ldh_check::check(&[p]).diagnostics;
    let shown = all.iter().filter(|d| !d.code.name().starts_with("L-"));
    Some(
        shown
            .map(|d| {
                let mut s = format!(
                    "{} [{}] {} | {}",
                    d.code.name(),
                    at(d),
                    d.message,
                    d.remedy.as_deref().unwrap_or("")
                );
                for f in &d.fixes {
                    s.push_str(&format!(" fix: {}", f.replacement));
                }
                s
            })
            .collect(),
    )
}

/// Asserts `new` is today's diagnostics, where today's checker runs
/// alone (see [`today`]).
fn as_today(new: &[String], old: Option<Vec<String>>) {
    if let Some(old) = old {
        assert_eq!(new, old);
    }
}

fn codes(p: &Probe) -> Vec<String> {
    p.diags
        .iter()
        .map(|d| d.split(' ').next().unwrap_or("").to_owned())
        .collect()
}

// ---- an `if` of literals beside a literal (rulings ▸ Fifty-ninth round 4)

#[test]
fn rv45_red_literal_beside_a_literal_if_in_a_u16_place() {
    let line = "var probe: u16 = 1 + (if ok { 1 } else { 300 })";
    eprintln!("today: {:?}", today(line));
    let p = into("u16", "1 + (if ok { 1 } else { 300 })");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
}

#[test]
fn rv45_red_two_literal_ifs_in_a_u16_place() {
    let p = into(
        "u16",
        "(if ok { 1 } else { 2 }) + (if ok { 3 } else { 300 })",
    );
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

#[test]
fn rv45_red_negated_literal_if_in_an_i8_place() {
    let line = "var probe: i8 = -(if ok { 1 } else { 2 })";
    eprintln!("today: {:?}", today(line));
    let p = into("i8", "-(if ok { 1 } else { 2 })");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

#[test]
fn rv45_ok_literal_if_beside_typed_partner() {
    let p = nothing("w + (if ok { 1 } else { 300 })");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.expr.ends_with(": u16"), "{}", p.expr);
    let p = settled("if ok { -1 } else { 200 }");
    assert!(p.expr.ends_with(": i16"), "{}", p.expr);
}

// ---- shift counts that are constants (04 §6 ▸ Shifts, Revision 77)

#[test]
fn rv45_red_typed_constant_count_past_width() {
    let line = "var probe: u8 = b << SH";
    let old = today(line);
    eprintln!("today: {old:?}");
    let p = into("u8", "b << SH");
    eprintln!("new: {:?} {}", p.diags, p.expr);
    assert_eq!(codes(&p), ["D-LITERAL-RANGE"], "today {old:?}");
}

#[test]
fn rv45_red_saturating_fold_count_past_width() {
    let line = "var probe: u8 = b << (0 +| 8)";
    let old = today(line);
    eprintln!("today: {old:?}");
    let p = into("u8", "b << (0 +| 8)");
    eprintln!("new: {:?} {}", p.diags, p.expr);
    assert_eq!(codes(&p), ["D-LITERAL-RANGE"], "today {old:?}");
}

#[test]
fn rv45_red_literal_shifted_by_typed_constant() {
    let line = "var probe: u16 = 1 << SH";
    let old = today(line);
    eprintln!("today: {old:?}");
    let p = into("u16", "1 << SH");
    eprintln!("new: {:?} {}", p.diags, p.expr);
    if let Some(old) = old {
        assert_eq!(p.diags.len(), old.len(), "today {old:?} new {:?}", p.diags);
    }
}

#[test]
fn rv45_red_literal_shifted_by_saturating_fold_is_exact() {
    // 04: "saturating literals fold, so 1 << (0 +| 3) has a constant count",
    // and a constant count keeps an integer literal's shift exact.
    let line = "var probe: u16 = 1 << (0 +| 9)";
    let old = today(line);
    eprintln!("today: {old:?}");
    let p = into("u16", "1 << (0 +| 9)");
    eprintln!("new: {:?} {}", p.diags, p.expr);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert_eq!(p.expr, "512u16: u16");
}

// ---- W-INEXACT-LITERAL in a fold

#[test]
fn rv45_ok_inexact_literal_in_a_fold_warns_as_today() {
    let line = "var probe: fx = 0.1 + 0.1";
    let p = into("fx", "0.1 + 0.1");
    let new_codes = codes(&p);
    if let Some(old) = today(line) {
        let old_codes: Vec<String> = old
            .iter()
            .map(|d| d.split(' ').next().unwrap_or("").to_owned())
            .collect();
        assert_eq!(new_codes, old_codes, "today {old:?} new {:?}", p.diags);
    }
}

// ---- exact fixed-point rounding (04 Revision 94)

#[test]
fn rv45_ok_fixed_fold_rounds_ties_away_from_zero() {
    let p = into("fx", "1.0 / 512.0");
    assert_eq!(p.expr, "0.00390625fx: fx", "{:?}", p.diags);
    let p = into("fx", "-1.0 / 512.0");
    assert_eq!(p.expr, "-0.00390625fx: fx", "{:?}", p.diags);
    let p = into("fx", "1.0 / 3.0");
    assert_eq!(p.expr, "0.33203125fx: fx", "{:?}", p.diags);
}

// ---- defaults (rulings ▸ Fifty-ninth round 3)

#[test]
fn rv45_ok_context_free_literal_defaults() {
    assert!(settled("-5").expr.ends_with(": i8"));
    assert!(settled("300").expr.ends_with(": u16"));
    assert!(settled("-129").expr.ends_with(": i16"));
    assert!(settled("70000").expr.ends_with(": u32"));
    assert_eq!(settled("0 -| 5").expr, "0u8: u8");
    assert_eq!(settled("-100 -| 100").expr, "-128i8: i8");
}

// ---- fit (rulings ▸ Fifty-ninth round 1 and 2)

#[test]
fn rv45_ok_fit_widening_rules() {
    let p = into("i16", "b");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    let p = into("i16", "w");
    assert_eq!(codes(&p), ["D-NARROWING"]);
    let p = into("u16", "s");
    assert_eq!(codes(&p), ["D-NARROWING"]);
    let p = into("fx", "s");
    assert_eq!(codes(&p), ["D-TYPE-MISMATCH"]);
    let p = into("px", "f");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

// ---- wording and spans against today's checker

#[test]
fn rv45_red_px_partner_literal_range_remedy_says_use_px() {
    // Beside a `px` the remedy "use px, or a smaller value" names the type
    // the partner already is; today says "use a value px holds".
    let line = "var probe: px = p + 40000";
    let old = today_full(line);
    let p = into("px", "p + 40000");
    as_today(&p.diags, old);
}

#[test]
fn rv45_red_none_beside_none_reports_once() {
    let p = into("bool", "none == none");
    assert!(p.diags.len() <= 1, "{:?}", p.diags);
}

#[test]
fn rv45_red_negative_shift_count_span_is_the_count() {
    let line = "var probe: u8 = 1 << -1";
    let old = today_full(line);
    let p = into("u8", "1 << -1");
    as_today(&p.diags, old);
}

#[test]
fn rv45_red_dir_plus_scalar_at_the_dir_as_04_88_and_today() {
    // 04 §6 ▸ "A pair with no row": `d + 1` ... on a `Dir` is D-TYPE-MISMATCH
    // at the first operand that is no number; today says so too.
    let line = "var probe: v2 = d + 1";
    let old = today_full(line);
    let p = into("v2", "d + 1");
    as_today(&p.diags, old);
}

#[test]
fn rv45_red_row_beside_literal_keeps_todays_remedy() {
    let line = "var probe: bool = row == 1";
    let old = today_full(line);
    let p = into("bool", "row == 1");
    as_today(&p.diags, old);
}

#[test]
fn rv45_red_parenthesized_operand_span_as_today() {
    let line = "var probe: u8 = b + (255 + 1)";
    let old = today_full(line);
    let p = into("u8", "b + (255 + 1)");
    as_today(&p.diags, old);
}

// ---- an `if`'s values meet "the way an operator's operands do" (part 12)

#[test]
fn rv45_red_if_of_fx_and_px_meets_in_px() {
    let line = "var probe: bool = (if ok { f } else { p }) < p";
    let old = today_full(line);
    eprintln!("today: {old:?}");
    let p = into("bool", "(if ok { f } else { p }) < p");
    assert!(p.diags.is_empty(), "today {old:?} new {:?}", p.diags);
    let p = nothing("if ok { f } else { p }");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.expr.ends_with(": px"), "{}", p.expr);
}

#[test]
fn rv45_red_if_of_v2_and_vel2_meets_in_v2() {
    let line = "var probe: v2 = (if ok { v } else { vel }) + v";
    let old = today_full(line);
    eprintln!("today: {old:?}");
    let p = into("v2", "(if ok { v } else { vel }) + v");
    assert!(p.diags.is_empty(), "today {old:?} new {:?}", p.diags);
}

// Left for a ruling (leaf 7i6aAO's brief): today's checker accepts it too,
// and 04 §6 neither gives arrays an equality row nor names them.
#[test]
#[ignore = "red probe: arr == arr has no 04 row and is accepted, as today; awaits a ruling"]
fn rv45_red_equality_of_two_arrays_has_no_row() {
    // 04 §6 gives arrays no equality row; "== and != on two types the table
    // gives no equality row are refused too" (rulings ▸ Fifty-third round 3).
    let line = "var probe: bool = arr2 == arr2";
    let old = today_full(line);
    let p = into("bool", "arr2 == arr2");
    eprintln!("today {old:?} new {:?} {}", p.diags, p.expr);
    assert_eq!(codes(&p), ["D-TYPE-MISMATCH"], "today {old:?}");
}

// ---- quiet passes and side tables

#[test]
fn rv45_ok_quiet_then_loud_reports() {
    use ldh_check::core_lang::debug::probe_twice;
    for value in [
        "b + 256",
        "b + w",
        "b << SH",
        "-b",
        "1 / 0",
        "w + (if ok { 1 } else { 300 })",
    ] {
        let src = format!("{DECLS}{MORE}var probe: u16 = {value}\n");
        let parses = [ldh_syntax::check("t.ldh", &src)];
        let twice = probe_twice(&parses, ProbeWant::Declared);
        let once = into("u16", value);
        assert_eq!(twice.diags, once.diags, "{value}");
        assert_eq!(twice.tables, once.tables, "{value}");
    }
}

#[test]
fn rv45_ok_chain_levels_and_pending_recorded() {
    let p = nothing("b + b + b + 1");
    for want in ["[b + b] u8", "[b + b + b] u8", "[b + b + b + 1] u8"] {
        assert!(
            p.tables.contains(&want.to_owned()),
            "{want}: {:?}",
            p.tables
        );
    }
    let p = nothing("w + (if ok { 1 } else { 300 })");
    assert!(
        p.tables
            .contains(&"[if ok { 1 } else { 300 }] u16".to_owned()),
        "{:?}",
        p.tables
    );
}

// ---- depth

#[test]
fn rv45_ok_deep_literal_forms_within_the_stack() {
    let n = 120;
    let value = format!("{}1{}", "if ok { 1 } else { ".repeat(n), " }".repeat(n));
    for p in [
        into("u16", &value),
        settled(&value),
        nothing(&format!("w + ({value})")),
    ] {
        assert!(p.defects.is_empty(), "{:?}", p.defects);
        assert!(
            p.diags.iter().all(|d| d.starts_with("D-NESTING-TOO-DEEP")),
            "{:?}",
            p.diags
        );
    }
    let value = format!("{}1{}", "1 + (".repeat(n), ")".repeat(n));
    let p = into("u8", &value);
    assert!(p.defects.is_empty() && p.diags.is_empty(), "{:?}", p.diags);
    let value = format!("{}0", "~".repeat(250));
    let p = into("u8", &value);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    let value = format!("{}1.5", "- ".repeat(250));
    let p = into("fx", &value);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
}

#[test]
fn rv45_ok_long_left_chains_of_other_shapes() {
    let mut lits = "1".to_owned();
    let mut mixed = "b".to_owned();
    // Every level refuses its `b`: one report a level, no defect.
    let mut cmp = "ok".to_owned();
    for i in 0..1000 {
        lits.push_str(" + 1");
        mixed.push_str(if i % 2 == 0 { " *% 1" } else { " & b" });
        cmp.push_str(" || b");
    }
    let p = into("u16", &lits);
    assert!(p.diags.is_empty() && p.defects.is_empty(), "{:?}", p.diags);
    let p = into("u8", &mixed);
    assert!(p.diags.is_empty() && p.defects.is_empty(), "{:?}", p.diags);
    let p = nothing(&cmp);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.len() == 1000, "{}", p.diags.len());
}

// ---- a differential survey against today's checker

/// (place type, value): each is checked by today's checker as
/// `var probe: T = value` and by the elaborator under that annotation.
const SURVEY: &[(&str, &str)] = &[
    ("u8", "b + 1"),
    ("u8", "b + 256"),
    ("u16", "b + w"),
    ("u8", "b - s"),
    ("bool", "s < b"),
    ("bool", "b < 256"),
    ("bool", "b == -1"),
    ("fx", "f + 200"),
    ("fx", "f + 200.0"),
    ("px", "p + -32768.0"),
    ("px", "f + p"),
    ("fx", "f + p"),
    ("fx", "s * 0.5"),
    ("fx", "f * 0.5"),
    ("px", "p * f"),
    ("fx", "f / 0"),
    ("fx", "f / 0.0"),
    ("u8", "b / 0"),
    ("u8", "b % 0"),
    ("u8", "b / (1 - 1)"),
    ("fx", "f % 2"),
    ("fx", "f & 1"),
    ("u8", "b & 0x0F"),
    ("u8", "b | s"),
    ("u8", "b ^ 300"),
    ("u8", "b & ~1"),
    ("u8", "~0 & b"),
    ("u16", "w & ~1"),
    ("bool", "b == ~0"),
    ("u8", "~0"),
    ("u16", "~0"),
    ("i8", "~0"),
    ("u8", "~300"),
    ("u8", "~(-4)"),
    ("u8", "~0 & 0xFF"),
    ("i8", "-s"),
    ("i8", "-b"),
    ("fx", "-f"),
    ("i8", "-128"),
    ("i8", "-(128)"),
    ("u8", "-1"),
    ("bool", "!ok"),
    ("bool", "!b"),
    ("u8", "-ok"),
    ("bool", "ok && b"),
    ("bool", "ok || ok"),
    ("u8", "b << 1"),
    ("u8", "b << 8"),
    ("u8", "b << -1"),
    ("i8", "s >> 9"),
    ("u8", "b << s"),
    ("u8", "b << f"),
    ("u8", "b << ok"),
    ("bool", "ok << 1"),
    ("fx", "f << 1"),
    ("fx", "f << 16"),
    ("px", "p >> 24"),
    ("u8", "255 << b"),
    ("fx", "1.5 << 2"),
    ("u16", "1 << 9"),
    ("u8", "1 << 64"),
    ("u8", "1 << -1"),
    ("u8", "~0 >> b"),
    ("u8", "(if ok { 1 } else { 2 }) << b"),
    ("u8", "(300 - 100) << b"),
    ("u8", "200 + 100"),
    ("u16", "200 + 100"),
    ("i8", "200 +| 1"),
    ("u8", "250 +| 10"),
    ("i8", "-100 -| 100"),
    ("u8", "5000000000 +| 1"),
    ("u8", "250 +| b"),
    ("u16", "250 +| w"),
    ("u8", "9223372036854775807 + 1"),
    ("u8", "99999999999999999999"),
    ("u8", "b + 99999999999999999999"),
    ("fx", "1.0 / 3.0 * 3.0"),
    ("px", "-100.0 - 100.0"),
    ("fx", "0.1 + 0.1"),
    ("fx", "f + 0.1"),
    ("fx", "f + (100.0 + 100.0)"),
    ("fx", "128.0 - 1.0"),
    ("bool", "-100.0 - 100.0 < 0.0"),
    ("u8", "1.5 + 1"),
    ("fx", "1.5 + 1"),
    ("u8", "7 / 2"),
    ("i8", "-7 / 2"),
    ("i8", "-7 % 2"),
    ("u8", "1 / 0"),
    ("fx", "1.0 / 0.0"),
    ("u8", "1 % 0"),
    ("bool", "1 < 2"),
    ("bool", "ok == 1"),
    ("bool", "ok == ok"),
    ("bool", "mood == mood"),
    ("bool", "mood < mood"),
    ("u8", "mood + 1"),
    ("u8", "ok * 2"),
    ("v2", "v + v"),
    ("v2", "v + vel"),
    ("vel2", "v + vel"),
    ("vel2", "vel + vel"),
    ("v2", "v - d"),
    ("v2", "d + d"),
    ("v2", "v +| d"),
    ("v2", "v +% v"),
    ("vel2", "vel *% 2"),
    ("v2", "v * 2"),
    ("v2", "2 * v"),
    ("v2", "v / 2"),
    ("v2", "64 / v"),
    ("v2", "1 - v"),
    ("v2", "v + b"),
    ("v2", "v * v"),
    ("v2", "v % 2"),
    ("v2", "v % v"),
    ("bool", "v == v"),
    ("bool", "v == vel"),
    ("bool", "v < v"),
    ("v2", "d * 16"),
    ("v2", "16 * d"),
    ("v2", "d / 2"),
    ("v2", "2 / d"),
    ("v2", "d * b"),
    ("v2", "d * f"),
    ("v2", "d + 1"),
    ("v2", "d * d"),
    ("bool", "d == d"),
    ("bool", "d < d"),
    ("v2", "d - 1"),
    ("v2", "v +% 1"),
    ("v2", "v * 0.5"),
    ("vel2", "vel * b"),
    ("vel2", "vel * p"),
    ("v2", "vel * p"),
    ("v2", "v * f"),
    ("v2", "v / 0"),
    ("vel2", "vel * 200"),
    ("v2", "v * 40000"),
    ("bool", "d == v"),
    ("u8", "ix + 1"),
    ("bool", "ix == 3"),
    ("bool", "row == 1"),
    ("u8", "row + 1"),
    ("bool", "row < row"),
    ("bool", "wk == one"),
    ("bool", "wk == none"),
    ("u8", "wk + 1"),
    ("bool", "one == one"),
    ("u16", "w + (if ok { 1 } else { 300 })"),
    ("u8", "b + (if ok { 1 } else { 300 })"),
    ("u8", "b + (if ok { b } else { w })"),
    ("u16", "if ok { 1 } else { 300 }"),
    ("i8", "if ok { -1 } else { 200 }"),
    ("u8", "b + K"),
    ("u16", "w + K"),
    ("i8", "s + NEG"),
    ("u8", "b + NEG"),
    ("u8", "b *% 2"),
    ("u8", "b +% 300"),
    ("u8", "250 +% 10"),
    ("fx", "f +| f"),
    ("px", "p -| f"),
    ("fx", "f +% 1.0"),
    ("fx", "f *% 2"),
    ("fx", "1.5 +| 1.0"),
    ("u8", "b - -1"),
    ("u8", "b + -1"),
    ("i8", "s + -128"),
    ("i8", "s - 128"),
    ("u32", "t - s16"),
    ("u32", "t + 4294967295"),
    ("u32", "t + 4294967296"),
    ("u8", "b * 2 + w"),
    ("u16", "w - b * 2"),
    ("bool", "b < 1.5"),
    ("bool", "f < 1"),
    ("bool", "f == 0.5"),
    ("bool", "p > f"),
    ("bool", "s == b"),
    ("bool", "t == s"),
    ("i16", "s16 / -1"),
    ("u8", "(b)"),
    ("u8", "b + (1 + 2)"),
    ("u8", "b + (255 + 1)"),
    ("u8", "b & (~1 | 0)"),
    ("fx", "f + ~0"),
    ("u8", "b + 0.0"),
    ("u8", "b * 1.0"),
    ("bool", "b == none"),
    ("u8", "b + none"),
    ("bool", "none == none"),
    ("i16", "-(-32768)"),
    ("i8", "~127"),
    ("u8", "~~0"),
    ("i8", "-~0"),
];

/// The differences from today's checker that stand, each by design (leaf
/// 7i6aAO's report triages them): a refusal part 12 rules where today is
/// silent (`!b`, `-ok`, `ok && b`, `wk + 1`, `none` beside a number, the
/// inexact literal beside `fx`, a fold of fixed-point literals, 04
/// Revision 104), and an `if` of two types refused at the `if` itself.
const STANDING: &[&str] = &[
    "bool = !b",
    "u8 = -ok",
    "bool = ok && b",
    "fx = f + 0.1",
    "fx = f + (100.0 + 100.0)",
    "u8 = wk + 1",
    "u8 = b + (if ok { b } else { w })",
    "bool = b == none",
    "u8 = b + none",
    "bool = none == none",
];

/// Every difference from today's checker over SURVEY is one of STANDING.
/// As reviewed it listed 21 into a scratch file and asserted none; the
/// scratch path was one session's, and the ten above stand by design.
#[test]
fn rv45_survey_against_today() {
    let mut out = Vec::new();
    for (ty, value) in SURVEY {
        let line = format!("var probe: {ty} = {value}");
        let old = today_full(&line);
        let p = into(ty, value);
        let new = p.diags.clone();
        let key = format!("{ty} = {value}");
        // In shadow mode only the defects are judged (see `today`).
        let differs = old.as_ref().is_some_and(|old| new != *old);
        if (differs && !STANDING.contains(&key.as_str())) || !p.defects.is_empty() {
            out.push(format!(
                "{key}\n   today: {old:?}\n   new:   {new:?} {:?} => {}",
                p.defects, p.expr
            ));
        }
    }
    assert!(out.is_empty(), "{} differ:\n{}", out.len(), out.join("\n"));
}
