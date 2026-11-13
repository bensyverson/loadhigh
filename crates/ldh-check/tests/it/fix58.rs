//! Fixes of review rv58 beyond its probes (rv58_probes.rs): the elaborator's
//! side of findings the probes check in today's checker, and leaf vRdveu,
//! clamp's argument that is no number worded as the `clamp` written.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parses(src: &str) -> Vec<ldh_syntax::Parse> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    vec![p]
}

/// Today's checker's errors, as `CODE message | remedy`.
fn today(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            let remedy = d.remedy.as_deref().unwrap_or("");
            format!("{} {} | {remedy}", d.code.name(), d.message)
        })
        .collect()
}

fn elab(src: &str) -> ProgramProbe {
    elaborated(&parses(src))
}

/// The elaborator's errors, `CODE [text] message | remedy`, then the
/// desugarer's and resolver's; it must leave no defect.
#[track_caller]
fn core(src: &str) -> Vec<String> {
    let p = elab(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    p.diags.into_iter().chain(p.earlier).collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(today(src), Vec::<String>::new(), "{src}");
    assert_eq!(core(src), Vec::<String>::new(), "{src}");
}

/// Leaf vRdveu: `clamp(a, true, b)` desugars to `min(max(a, true), b)`;
/// the elaborator named the `max`, today's checker the `clamp`.
#[test]
fn fix58_clamp_argument_no_number_names_clamp() {
    for (call, want) in [
        (
            "clamp(a, true, b)",
            "expected a number in operand of clamp, found bool (true) | clamp takes no u8 with bool: write a number on both sides",
        ),
        (
            "clamp(a, b, true)",
            "expected a number in operand of clamp, found bool (true) | clamp takes no u8 with bool: write a number on both sides",
        ),
    ] {
        let src = format!("fn f(a: u8, b: u8) -> u8 {{\n  return {call}\n}}\n");
        assert_eq!(
            today(&src),
            vec![format!("D-TYPE-MISMATCH {want}")],
            "{call}"
        );
        assert_eq!(
            core(&src),
            vec![format!("D-TYPE-MISMATCH [true] {want}")],
            "{call}"
        );
    }
}

/// F5: `T.Map?` and `T.Tile?` are a value's optional, D-OPTIONAL-VALUE,
/// as `u8?` is; the elaborator, which reads a global's written type
/// through the same resolve_type, leaves no defect. (A parameter of a
/// value's optional, `u8?` included, is still the elaborator's defect.)
#[test]
fn fix58_optional_map_handle_is_an_optional_value() {
    let two = "tiles forest (grass, tree)\ntiles cave (rock, mud)\nmap level2 cell 8 ram tiles cave legend { '.': rock } \"\"\"\n.\n\"\"\"\n";
    for (ty, v) in [("cave.Map", "level2"), ("cave.Tile", "cave.rock")] {
        let src = format!("{two}var o: {ty}? = {v}\n");
        let want = format!(
            "D-OPTIONAL-VALUE {ty}? is not a type; only actor references and Dir are optional | use a union or a sentinel"
        );
        assert_eq!(today(&src), vec![want], "{ty}");
        core(&src);
    }
}

/// F7: a `Dir` negated is its unit `v2`, which a `v2` place takes.
#[test]
fn fix58_minus_dir_is_a_v2() {
    clean("var d: Dir = .up\nvar pos: v2 = (0, 0)\nproc go() {\n  pos = -d\n}\n");
}

/// F9: `none` into any place that is not optional, in both checkers.
#[test]
fn fix58_none_into_a_plain_value_is_refused() {
    let src = "var x: u8 = 0\nproc p() {\n  x = none\n}\n";
    let want =
        "expected u8 in var x, found none (none) | write a value of u8, or change the declaration";
    assert_eq!(today(src), vec![format!("D-TYPE-MISMATCH {want}")]);
    assert_eq!(core(src), vec![format!("D-TYPE-MISMATCH [none] {want}")]);
}

/// F2: settile through an `if` of two tilesets' maps, a bare `map`, is
/// D-TILE-AT-TILESETS in today's checker, and the elaborator agrees
/// (no defect).
#[test]
fn fix58_settile_through_if_of_two_tilesets() {
    let src = "tiles forest (grass, tree)\ntiles cave (rock, mud)\nmap level1 cell 8 ram tiles forest legend { '.': grass } \"\"\"\n.\n\"\"\"\nmap level2 cell 8 ram tiles cave legend { '.': rock } \"\"\"\n.\n\"\"\"\nproc p(c: bool) {\n  let m = if c { level1 } else { level2 }\n  settile(m, 0, 0, forest.grass)\n}\n";
    let d = today(src);
    assert!(
        d.len() == 1 && d[0].starts_with("D-TILE-AT-TILESETS"),
        "{d:?}"
    );
    let p = elab(src);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
}
