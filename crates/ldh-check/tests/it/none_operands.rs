//! `none` as a plain binary operand beside a value that is not optional
//! (`n + none`, `n == none`, `b && none`): D-TYPE-MISMATCH at the `none`,
//! in today's checker as in the elaborator (08 ▸ D-TYPE-MISMATCH, Revision
//! 116 refused the compound form `n += none`; leaf `U1MzwO` the plain one).

use ldh_check::core_lang::debug::elaborated;

const DECLS: &str = "actor Hero 8x8 { }\nvar n: u8 = 0\nvar b: bool = false\nvar p: v2 = (1, 2)\nvar v: vel2 = (1.0, 2.0)\nvar h: Hero? = none\n";

fn parses(src: &str) -> Vec<ldh_syntax::Parse> {
    let p = vec![ldh_syntax::check("t.ldh", src)];
    assert!(p[0].errors().is_empty(), "{:?}\n{src}", p[0].errors());
    p
}

fn program(stmt: &str) -> String {
    format!("{DECLS}proc q() {{\n  {stmt}\n}}\n")
}

/// Today's checker's errors, each `CODE message | remedy`.
fn today(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The elaborator's errors, each `CODE message | remedy`, and its defects.
fn core(src: &str) -> Vec<String> {
    let p = elaborated(&parses(src));
    p.diags
        .iter()
        .map(|d| match d.split_once(" [") {
            Some((code, rest)) => {
                let rest = rest.split_once("] ").map_or(rest, |(_, r)| r);
                format!("{code} {rest}")
            }
            None => d.clone(),
        })
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

#[test]
fn none_beside_a_value_is_refused_alike_in_both_checkers() {
    let u8_operand = |op: &str| {
        format!(
            "D-TYPE-MISMATCH expected u8 in operand of {op}, found none (none) \
             | write a value of u8, or change the declaration"
        )
    };
    let compared = "D-TYPE-MISMATCH expected u8 in a comparison with n, found none (none) \
                    | write a value of u8, or change the declaration";
    let cases: Vec<(&str, String)> = vec![
        ("n = n + none", u8_operand("+")),
        ("n = none + n", u8_operand("+")),
        ("n = n - none", u8_operand("-")),
        ("n = n * none", u8_operand("*")),
        ("n = n / none", u8_operand("/")),
        ("n = n % none", u8_operand("%")),
        ("n = n & none", u8_operand("&")),
        ("n = n | none", u8_operand("|")),
        ("n = n ^ none", u8_operand("^")),
        ("n = n +| none", u8_operand("+|")),
        ("n = n +% none", u8_operand("+%")),
        ("n = n + (none)", u8_operand("+")),
        ("n = (n + 1) + none", u8_operand("+")),
        ("let s = n + none", u8_operand("+")),
        ("b = n == none", compared.to_owned()),
        ("b = none == n", compared.to_owned()),
        ("b = n != none", compared.to_owned()),
        ("b = n < none", compared.to_owned()),
        ("b = none >= n", compared.to_owned()),
        // No `as` turns none into a bool, so 08's "convert it (as)" is not
        // the remedy here.
        (
            "b = b && none",
            "D-TYPE-MISMATCH expected bool in operand of &&, found none (none) \
             | write a bool here; none is no bool"
                .to_owned(),
        ),
        (
            "b = none || b",
            "D-TYPE-MISMATCH expected bool in operand of ||, found none (none) \
             | write a bool here; none is no bool"
                .to_owned(),
        ),
        (
            "b = (b && b) || (none)",
            "D-TYPE-MISMATCH expected bool in operand of ||, found none (none) \
             | write a bool here; none is no bool"
                .to_owned(),
        ),
        (
            "n = n << none",
            "D-TYPE-MISMATCH expected an unsigned integer in count of <<, found none (none) \
             | convert it (as), or change the declaration"
                .to_owned(),
        ),
        (
            "p = p * none",
            "D-TYPE-MISMATCH expected px in operand of *, found none (none) \
             | write a value of px, or change the declaration"
                .to_owned(),
        ),
        (
            "v = v / none",
            "D-TYPE-MISMATCH expected fx in operand of /, found none (none) \
             | write a value of fx, or change the declaration"
                .to_owned(),
        ),
        (
            "p = p + none",
            "D-TYPE-MISMATCH expected v2 in operand of +, found none (none) \
             | write a value of v2, or change the declaration"
                .to_owned(),
        ),
    ];
    let mut differ = Vec::new();
    for (stmt, want) in &cases {
        let src = program(stmt);
        let (t, c) = (today(&src), core(&src));
        if t != [want.clone()] || c != [want.clone()] {
            differ.push(format!("{stmt}\n  today: {t:?}\n  core:  {c:?}"));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

#[test]
fn none_beside_an_optional_still_compares() {
    for stmt in ["b = h == none", "b = none != h"] {
        let src = program(stmt);
        assert_eq!(today(&src), Vec::<String>::new(), "today: {stmt}");
        assert_eq!(core(&src), Vec::<String>::new(), "core: {stmt}");
    }
}

#[test]
fn none_in_a_compound_assignment_is_reported_once() {
    // 08 Revision 116's form, through its own rule: not twice.
    let src = program("n += none");
    assert_eq!(
        today(&src),
        [
            "D-TYPE-MISMATCH expected u8 in operand of +=, found none (none) \
          | write a value of u8, or change the declaration"
        ]
    );
}
