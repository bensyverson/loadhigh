//! Rulings ▸ Fifty-second round 1, checker side, under the hard line's
//! typing (rounds 1 to 4): each wrapping operator `+%`, `-%`, `*%` and
//! its compound form is checked as its plain operator is, in its type, its
//! refusals and their remedies, D-PROC-IN-EXPRESSION, D-OPTIONAL-RESULT and
//! the rest. Each case is written once with `OP` and checked with the plain
//! operator and with its wrap; the reports must agree but for the
//! operator's spelling.

/// Ball and a few globals; a case's own lines follow (from line 9).
const DECLS: &str = "actor Ball 8x8 {
  hp: u8 = 3
}
pool bs: Ball[4]
var g: u8 = 0
var w: u16 = 0
var s: i8 = 0
var f: fx = 0.0
";

/// Each diagnostic as `CODE :line message | remedy`.
fn report(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// `case` with `OP` spelled `plain` and with `wrap`: the reports agree, `wrap`
/// read as `plain`, and the plain one is `want` (codes, in order).
#[track_caller]
fn same_as_plain(case: &str, plain: &str, wrap: &str, want: &[&str]) {
    let with = |op: &str| format!("{DECLS}{}", case.replace("OP", op));
    let plain_report = report(&with(plain));
    let wrap_report: Vec<String> = report(&with(wrap))
        .into_iter()
        .map(|d| d.replace(wrap, plain))
        .collect();
    assert_eq!(wrap_report, plain_report, "{case} with {wrap}");
    let codes: Vec<&str> = plain_report
        .iter()
        .map(|d| d.split(' ').next().unwrap())
        .collect();
    assert_eq!(codes, want, "{case} with {plain}: {plain_report:#?}");
}

const OPS: [(&str, &str); 3] = [("+", "+%"), ("-", "-%"), ("*", "*%")];

/// The type the checker gives `e`, read from the D-TYPE-MISMATCH a `bool`
/// local of it draws.
#[track_caller]
fn type_of(e: &str) -> String {
    let got = report(&format!("{DECLS}proc p() {{\n  let b: bool = {e}\n}}\n"));
    assert_eq!(got.len(), 1, "{e}: {got:#?}");
    let found = got[0]
        .split("found ")
        .nth(1)
        .unwrap_or_else(|| panic!("{got:#?}"));
    found.split(" (").next().unwrap().to_owned()
}

#[test]
fn each_wrap_has_its_plain_operators_type() {
    assert_eq!(type_of("g +% g"), type_of("g + g"));
    assert_eq!(type_of("g -% g"), type_of("g - g"));
    assert_eq!(type_of("g *% g"), type_of("g * g"));
    // Two integer types meet only through a cast (the hard line, rulings ▸
    // Fifty-second round 2), and the wrap keeps the cast's type.
    assert_eq!(type_of("(g as u16) +% w"), type_of("(g as u16) + w"));
    assert_eq!(type_of("(g as u16) +% w"), "u16");
    assert_eq!(
        type_of("(s as i16) *% (g as i16)"),
        type_of("(s as i16) * (g as i16)")
    );
    assert_eq!(type_of("g *% g"), "u8");
    assert_eq!(type_of("f *% f"), type_of("f * f"));
    assert_eq!(type_of("g +% 1"), type_of("g + 1"));
    assert_eq!(type_of("g +% 1"), "u8");
}

#[test]
fn a_wrap_stored_is_judged_as_its_plain_operator() {
    for (plain, wrap) in OPS {
        same_as_plain("proc p() {\n  let x: i32 = g OP g\n}\n", plain, wrap, &[]);
        // The hard line (rulings ▸ Fifty-second round 2 and 3): a u8 with
        // a u16 or an fx is D-MIXED-TYPES; cast, the u16 result narrows.
        same_as_plain(
            "proc p() {\n  g = g OP w\n}\n",
            plain,
            wrap,
            &["D-MIXED-TYPES"],
        );
        same_as_plain(
            "proc p() {\n  g = (g as u16) OP w\n}\n",
            plain,
            wrap,
            &["D-NARROWING"],
        );
        same_as_plain(
            "proc p() {\n  f = f OP g\n}\n",
            plain,
            wrap,
            &["D-MIXED-TYPES"],
        );
    }
}

#[test]
fn each_compound_wrap_is_judged_as_its_plain_compound() {
    for (plain, wrap) in OPS {
        // `x op= e` is `x = x op e` (the hard line, rulings ▸ Fifty-second
        // round 2 and 3): another type than the place's is D-MIXED-TYPES.
        same_as_plain("proc p() {\n  g OP= 1\n  g OP= g\n}\n", plain, wrap, &[]);
        same_as_plain(
            "proc p() {\n  g OP= s\n}\n",
            plain,
            wrap,
            &["D-MIXED-TYPES"],
        );
        same_as_plain(
            "proc p() {\n  g OP= w\n}\n",
            plain,
            wrap,
            &["D-MIXED-TYPES"],
        );
        same_as_plain(
            "proc p() {\n  g OP= f\n}\n",
            plain,
            wrap,
            &["D-MIXED-TYPES"],
        );
        same_as_plain(
            "proc p(b: Ball?) {\n  g OP= b?.hp\n}\n",
            plain,
            wrap,
            &["D-OPTIONAL-RESULT"],
        );
    }
}

#[test]
fn a_proc_in_a_wrap_is_a_proc_in_an_expression() {
    for (plain, wrap) in OPS {
        same_as_plain(
            "proc p() {\n  g = rand(0, 3) OP 1\n}\n",
            plain,
            wrap,
            &["D-PROC-IN-EXPRESSION"],
        );
        same_as_plain(
            "proc p() {\n  g OP= rand(0, 3) OP 1\n}\n",
            plain,
            wrap,
            &["D-PROC-IN-EXPRESSION"],
        );
    }
}

#[test]
fn a_chained_value_in_a_wrap_is_refused_as_in_its_plain_operator() {
    for (plain, wrap) in OPS {
        same_as_plain(
            "proc p(b: Ball?) {\n  g = b?.hp OP 1\n}\n",
            plain,
            wrap,
            &["D-OPTIONAL-RESULT"],
        );
    }
}

#[test]
fn a_wrap_in_a_hole_is_judged_as_its_plain_operator() {
    for (plain, wrap) in OPS {
        same_as_plain(
            "scene S {\n  text \"{g OP 1}\" at (0, 0)\n  yield\n}\n",
            plain,
            wrap,
            &[],
        );
    }
}

/// The hard line (rulings ▸ Fifty-second round 1) retired the cap: a
/// literal-only local's product step, plain or wrapping, keeps its type.
#[test]
fn a_wrap_step_keeps_the_literals_type_as_its_plain_step() {
    for (plain, wrap) in OPS {
        same_as_plain(
            "proc p() {\n  var k = 1\n  k = k OP 2\n  let b: bool = k\n}\n",
            plain,
            wrap,
            &["D-TYPE-MISMATCH"],
        );
    }
    let src = format!("{DECLS}proc p() {{\n  var k = 1\n  k = k *% 2\n  let b: bool = k\n}}\n");
    let got = report(&src);
    assert!(got[0].contains("found u8 (k)"), "{got:#?}");
}
