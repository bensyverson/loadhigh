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
        // 08's "convert it (as)" was the remedy here until review rv63 F6:
        // no `as` turns none into a count either.
        (
            "n = n << none",
            "D-TYPE-MISMATCH expected an unsigned integer in count of <<, found none (none) \
             | write an unsigned integer here; none is no number"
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

/// Review rv63 F4 to F7: `none` beside a value with no none, a literal or
/// another `none`, on a shift's either side, among an `if`'s literal
/// values, and as a `??` default, worded alike in both checkers.
#[test]
fn none_where_no_optional_meets_it_has_one_set_of_words() {
    let head = "actor Rock 8x8 {\n  hp: u8 = 1\n}\nvar r: Rock? = none\n";
    let mismatch = |want: &str, place: &str, remedy: &str| {
        format!("D-TYPE-MISMATCH expected {want} in {place}, found none (none) | {remedy}")
    };
    let number =
        |place: &str| mismatch("a number", place, "write a number here; none is no number");
    let integer = |place: &str| {
        mismatch(
            "an integer",
            place,
            "write an integer here; none is no number",
        )
    };
    let count = |op: &str| {
        mismatch(
            "an unsigned integer",
            &format!("count of {op}"),
            "write an unsigned integer here; none is no number",
        )
    };
    let typed = |t: &str, place: &str| {
        mismatch(
            t,
            place,
            &format!("write a value of {t}, or change the declaration"),
        )
    };
    let logic = mismatch(
        "bool",
        "operand of &&",
        "write a bool here; none is no bool",
    );
    let nones = mismatch(
        "an optional",
        "a comparison with none",
        "compare an optional with none; two nones are always equal",
    );
    let stored = |name: &str| {
        format!(
            "D-OPTIONAL-RESULT r?.hp ?? none may be none, so it cannot be stored in {name} \
             | give a default: r?.hp ?? none ?? 0, or unwrap it: if let v = r?.hp ?? none {{ … }}"
        )
    };
    let cases: Vec<(&str, Vec<String>)> = vec![
        // Beside a literal, which has no type of its own (F6).
        ("n = 3 + none", vec![number("operand of +")]),
        ("b = 3 == none", vec![number("a comparison with 3")]),
        ("b = -1 == none", vec![number("a comparison with -1")]),
        ("n = 1.5 + none", vec![number("operand of +")]),
        ("n = 3 & none", vec![integer("operand of &")]),
        (
            "n = none + (if b { 1 } else { 2 })",
            vec![number("operand of +")],
        ),
        // Beside none (F5): once, the right side of a comparison.
        ("n = none + none", vec![number("operand of +")]),
        ("b = none == none", vec![nones.clone()]),
        ("b = none != none", vec![nones.clone()]),
        ("b = none && none", vec![logic.clone(), logic.clone()]),
        // A shift's value and count (F5, F6).
        ("n = none << n", vec![integer("operand of <<")]),
        ("n = none >> n", vec![integer("operand of >>")]),
        ("n = none << none", vec![integer("operand of <<")]),
        ("n = 2 << none", vec![count("<<")]),
        ("n <<= none", vec![count("<<=")]),
        // Beside a value with no none (F4): one error, the union's too.
        ("b = b == none", vec![typed("bool", "a comparison with b")]),
        ("b = none != b", vec![typed("bool", "a comparison with b")]),
        // Each none among an `if`'s literal values (F7), as each literal
        // out of range among them is.
        (
            "n = n + (if b { none } else { none })",
            vec![typed("u8", "operand of +"), typed("u8", "operand of +")],
        ),
        (
            "b = n == (if b { none } else { 1 })",
            vec![typed("u8", "a comparison with n")],
        ),
        (
            "n = 3 + (if b { none } else { none })",
            vec![number("operand of +"), number("operand of +")],
        ),
        // A `??` whose default is none is an optional value (F7).
        ("n = r?.hp ?? none", vec![stored("n")]),
        ("let x = r?.hp ?? none", vec![stored("x")]),
    ];
    let mut differ = Vec::new();
    for (stmt, want) in &cases {
        let src = format!("{head}{DECLS}proc q() {{\n  {stmt}\n}}\n");
        let (t, c) = (today(&src), core(&src));
        if t != *want || c != *want {
            differ.push(format!("{stmt}\n  today: {t:?}\n  core:  {c:?}"));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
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
