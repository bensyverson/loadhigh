//! Arguments bind positional first, then labeled (rulings ▸ Thirty-fifth
//! round 4, open question 82): a positional argument after a labeled one is
//! D-ARG-ORDER, and binding one parameter twice D-ARG-TWICE, at a call, a
//! record construction, a spawn and a union variant's payload alike.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics.clone()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// Exactly one diagnostic, `code` at `line:col`, worded `message`.
#[track_caller]
fn exactly(src: &str, code: &str, line: u32, col: u32, message: &str) {
    let got = names(src);
    let want = format!("{code} :{line}:{col} {message}");
    assert!(
        got.len() == 1 && got[0] == want,
        "want exactly [{want}], got {got:#?}\n{src}"
    );
}

const P: &str = "var g: u8 = 0\nproc p(a: u8, b: u8 = 0) {\n  g = a + b\n}\n";

fn in_proc(call: &str) -> String {
    format!("{P}proc r() {{\n  {call}\n}}\n")
}

// ---- legal orders -------------------------------------------------------------

#[test]
fn positional_then_labeled_is_clean() {
    clean(&in_proc("p(1, b: 3)"));
}

#[test]
fn labels_in_any_order_are_clean() {
    clean(&in_proc("p(b: 3, a: 1)"));
}

#[test]
fn all_positional_is_clean() {
    clean(&in_proc("p(1, 3)"));
}

// ---- D-ARG-ORDER -------------------------------------------------------------

#[test]
fn a_positional_argument_after_a_labeled_one_is_refused_at_the_argument() {
    exactly(
        &in_proc("p(b: 3, 1)"),
        "D-ARG-ORDER",
        6,
        11,
        "p: the positional argument 1 follows the labeled argument b",
    );
}

/// The misplaced argument binds nothing, so `a` is not also reported
/// unbound (D-ARG-COUNT) and the value is not typed against `b`.
#[test]
fn a_misplaced_argument_reports_once_and_binds_nothing() {
    exactly(
        &in_proc("p(b: 3, true)"),
        "D-ARG-ORDER",
        6,
        11,
        "p: the positional argument true follows the labeled argument b",
    );
}

#[test]
fn two_misplaced_arguments_report_once_at_the_first() {
    let src = "var g: u8 = 0\nproc p(a: u8, b: u8, c: u8 = 0) {\n  g = a + b + c\n}\nproc r() {\n  p(c: 3, 1, 2)\n}\n";
    exactly(
        src,
        "D-ARG-ORDER",
        6,
        11,
        "p: the positional argument 1 follows the labeled argument c",
    );
}

#[test]
fn a_record_construction_follows_the_rule() {
    let src = "record Stats { hp: u8, atk: u8 = 0 }\nlet s: Stats = Stats(atk: 2, 1)\n";
    exactly(
        src,
        "D-ARG-ORDER",
        2,
        30,
        "Stats: the positional argument 1 follows the labeled argument atk",
    );
}

#[test]
fn a_variant_payload_follows_the_rule() {
    let src = "union Act { Heal(target: u8, amount: u8), Run }\nlet a: Act = .Heal(amount: 2, 1)\n";
    exactly(
        src,
        "D-ARG-ORDER",
        2,
        31,
        "Act.Heal: the positional argument 1 follows the labeled argument amount",
    );
}

// ---- D-ARG-TWICE ------------------------------------------------------------

#[test]
fn a_label_rebinding_a_positional_argument_is_refused_at_the_label() {
    exactly(
        &in_proc("p(1, a: 3)"),
        "D-ARG-TWICE",
        6,
        8,
        "p: a is passed twice",
    );
}

#[test]
fn one_label_written_twice_is_refused_at_the_second() {
    exactly(
        &in_proc("p(a: 1, a: 2)"),
        "D-ARG-TWICE",
        6,
        11,
        "p: a is passed twice",
    );
}

#[test]
fn a_record_field_passed_twice_is_refused() {
    let src = "record Stats { hp: u8, atk: u8 = 0 }\nlet s: Stats = Stats(hp: 1, hp: 2)\n";
    exactly(src, "D-ARG-TWICE", 2, 29, "Stats: hp is passed twice");
}

#[test]
fn a_variant_payload_field_passed_twice_is_refused() {
    // `amount` has a default, as `b` has in `P`: a payload is counted as a
    // call is, so an unbound field without one would add D-ARG-COUNT.
    let src =
        "union Act { Heal(target: u8, amount: u8 = 0), Run }\nlet a: Act = .Heal(1, target: 2)\n";
    exactly(
        src,
        "D-ARG-TWICE",
        2,
        23,
        "Act.Heal: target is passed twice",
    );
}

#[test]
fn a_spawn_field_passed_twice_is_refused() {
    let src = "actor Foe 8x8 {\n  hp: u8 = 1\n}\nscene Main {\n  spawn Foe(hp: 1, hp: 2)\n}\n";
    exactly(src, "D-ARG-TWICE", 5, 20, "Foe: hp is passed twice");
}

// ---- the catalog's remedies ---------------------------------------------------

#[test]
fn the_remedies_are_the_catalogs() {
    let order = diags(&in_proc("p(b: 3, 1)"));
    assert_eq!(
        order[0].remedy.as_deref(),
        Some("write positional arguments first, then labeled ones, or label this one too")
    );
    let twice = diags(&in_proc("p(1, a: 3)"));
    assert_eq!(
        twice[0].remedy.as_deref(),
        Some("pass each parameter once; a positional argument binds the parameter in its position")
    );
}
