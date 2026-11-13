//! Review rv55's probes of d2fc58c (Program::parens and the wordings that
//! read it), 724e58e (n-ary min/max), 89d35c9 (the signed shift count's
//! remedy) and c84ccd4 (question 401 (a) in the elaborator). Each probe
//! asserts today's checker's diagnostic, which the elaborator must give in
//! shadow mode (cargo feature `core-typing`) unless a ruling says otherwise;
//! where today's checker is itself wrong, the probe says so. Each red probe
//! is ignored with its finding's number; run them with
//! `cargo test -p ldh-check --features ldh-check/core-typing --test it
//! rv55_probes -- --ignored`.
// file-length: exempt (one review's probes, each red one a finding's reproduction)

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE @start..end message | remedy | fixes`.
fn dump(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            let fixes: Vec<String> = d
                .fixes
                .iter()
                .map(|f| format!("{}..{}=>{:?}", f.span.start, f.span.end, f.replacement))
                .collect();
            format!(
                "{} @{}..{} {} | {} | {}",
                d.code.name(),
                d.primary.start,
                d.primary.end,
                d.message,
                d.remedy.clone().unwrap_or_default(),
                fixes.join(", ")
            )
        })
        .collect()
}

/// `src` with every fix applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<(usize, usize, String)> = checked(src)
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

const NMW: &str = "var n: u8 = 0\nvar m: u8 = 0\nvar w: u16 = 0\n";

fn in_go(body: &str) -> String {
    format!("{NMW}proc go() {{\n{body}}}\n")
}

/// The one diagnostic's remedy, after "write ".
fn written_remedy(src: &str) -> String {
    let got = checked(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    let r = got[0].remedy.clone().unwrap_or_default();
    r.strip_prefix("write ").unwrap_or(&r).to_owned()
}

// ---- F1: a cast literal leaf is written bare in a lossless remedy ----------

/// `1 as u8` is a typed leaf, not a literal that adapts: the remedy must
/// cast it (today's `((1 as u8) as u16)`), or the written fix still mixes
/// `u16` with `u8`. operands_report.rs ▸ leaves writes a `Const` with a
/// CST key as it stands.
#[test]
fn f1_a_cast_literal_leaf_is_cast_in_the_remedy() {
    let src = in_go("  let a = w + (n + 1 as u8)\n");
    let r = written_remedy(&src);
    assert_eq!(r, "w + ((n as u16) + ((1 as u8) as u16))");
    let applied = in_go(&format!("  let a = {r}\n"));
    assert_eq!(checked(&applied), Vec::<Diagnostic>::new(), "{applied}");
}

#[test]
fn f1_a_cast_literal_leaf_without_parentheses_checks_once_written() {
    let src = in_go("  let a = w + n * 2 as u8\n");
    let r = written_remedy(&src);
    let applied = in_go(&format!("  let a = {r}\n"));
    assert_eq!(checked(&applied), Vec::<Diagnostic>::new(), "{r}");
}

/// A cast literal under a minus, in parentheses or beside another
/// operator: each is cast as today's checker casts it (mixed_types.rs ▸
/// leaves recurses through the minus and the parentheses), and each
/// remedy checks once written.
#[test]
fn f1_a_cast_literal_inside_a_leaf_is_cast_as_today() {
    let src = "var w: u16 = 0\nvar n: u8 = 0\nvar s: i8 = 0\nvar t: i16 = 0\nproc go() {\n";
    let cases = [
        (
            "t + (s + -(1 as i8))",
            "t + ((s as i16) + -((1 as i8) as i16))",
        ),
        ("t + -(1 as i8)", "t + -((1 as i8) as i16)"),
        ("w + ((1 as u8))", "w + (((1 as u8) as u16))"),
        ("w + (1 as u8) * 2", "w + ((1 as u8) as u16) * 2"),
        (
            "w + (n + (2 as u8 + 1))",
            "w + ((n as u16) + (((2 as u8) as u16) + 1))",
        ),
        (
            "t + (s + -(-(1 as i8)))",
            "t + ((s as i16) + -((-(1 as i8)) as i16))",
        ),
    ];
    for (written, want) in cases {
        let got = written_remedy(&format!("{src}  let a = {written}\n}}\n"));
        assert_eq!(got, want, "{written}");
        let applied = format!("{src}  let a = {got}\n}}\n");
        assert_eq!(checked(&applied), Vec::<Diagnostic>::new(), "{applied}");
    }
}

// ---- F2: min/max of three or more with a bool argument ---------------------

/// Two arguments: D-TYPE-MISMATCH at the bool (operands.rs ▸ no_row).
/// Three: the same refusal is expected, not a D-MIXED-TYPES whose remedy is
/// the call unchanged (`write min(a, b, true)`) or drops an argument
/// (`write max(a, b)` for `max(a, b, a)`). Today's checker accepts all of
/// these (its own defect), so this asserts the two-argument code.
#[test]
#[ignore = "rv55 F2"]
fn f2_a_bool_among_three_arguments_is_no_number() {
    let three = dump("fn f(a: u8, b: u8) -> u8 {\n  return min(a, b, true)\n}\n");
    assert_eq!(three.len(), 1, "{three:#?}");
    assert!(three[0].starts_with("D-TYPE-MISMATCH"), "{three:#?}");
    let bools = dump("fn f(a: bool, b: bool) -> bool {\n  return max(a, b, a)\n}\n");
    assert_eq!(bools.len(), 1, "{bools:#?}");
    assert!(bools[0].starts_with("D-TYPE-MISMATCH"), "{bools:#?}");
}

// ---- F3: min/max of three or more with a text argument ---------------------

/// `max(a, "s")` is D-TYPE-MISMATCH in shadow mode; `max(a, b, "s")` is a
/// checker defect only ("not yet elaborated: max of a text",
/// min_max_n.rs ▸ one_scalar), so `ldh_check::check` gives no error.
/// Today's checker accepts it too.
#[test]
#[ignore = "rv55 F3"]
fn f3_a_text_among_three_arguments_is_refused() {
    let got = dump("fn f(a: u8, b: u8) -> u8 {\n  return max(a, b, \"s\")\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-TYPE-MISMATCH"), "{got:#?}");
}

// ---- F4: a comment between operands is copied into a remedy ----------------

/// operands.rs ▸ op_text takes the source between two operands, comments
/// and all: the remedy `((n as u16) + // é (m as u16)) + w`, written on
/// one line, comments out its own end.
#[test]
fn f4_a_comment_between_operands_stays_out_of_the_remedy() {
    let src = in_go("  let a = (n + // é (\n m) + w\n");
    assert_eq!(written_remedy(&src), "((n as u16) + (m as u16)) + w");
    let call = "fn f(a: u8, b: u8, w: u16) -> u16 {\n  return max(a + // c (\n b, w, a)\n}\n";
    assert_eq!(
        written_remedy(call),
        "max((a as u16) + (b as u16), w, (a as u16))"
    );
}

// ---- F5: written parentheses counted through a comment ---------------------

/// operands_report.rs ▸ paren_depth counts every `(` between the written
/// span's start and the operand's, so one in a comment adds a pair.
#[test]
fn f5_a_parenthesis_in_a_comment_is_not_a_pair() {
    let src = in_go("  let a = ( // (x\n n + m) + w\n");
    assert_eq!(written_remedy(&src), "((n as u16) + (m as u16)) + w");
}

#[test]
fn f5_a_doubly_parenthesized_name_is_cast_as_today() {
    let src = in_go("  let a = ((n)) + w\n");
    assert_eq!(written_remedy(&src), "(((n) as u16)) + w");
}

// ---- F6: a parenthesized signed shift count --------------------------------

/// Today's checker reports at the count as written, `(m)`, names it so,
/// and, since a parenthesized count is no name, says "use an unsigned
/// count". The elaborator reports at `m` (operands_shift.rs ▸
/// signed_count: `e.origin`, and `TKind::Name` for the tail).
#[test]
fn f6_a_parenthesized_signed_count_is_reported_as_written() {
    let got = dump("proc p(w: u8, m: i8) {\n  let a: u8 = w << (m)\n}\n");
    assert_eq!(
        got,
        [
            "D-TYPE-MISMATCH @42..45 expected an unsigned integer in count of <<, found i8 \
          ((m)) | w << ((m) as u8) (interpreter-checked), or use an unsigned count | "
        ]
    );
}

// ---- F7: an overflowing constant written in parentheses --------------------

/// Today's checker reports at the initializer as written, parentheses and
/// all (const_values.rs ▸ constant_overflow: `init.syntax()`); the
/// elaborator at the Core's origin, which drops them (program.rs ▸
/// constant_overflow is given `e.origin`).
#[test]
fn f7_a_parenthesized_overflowing_constant_is_reported_as_written() {
    let got = dump("let A: u8 = 200\nlet B: u8 = (A + A)\n");
    assert_eq!(
        got,
        [
            "D-LITERAL-RANGE @28..35 (A + A) does not fit u8 (max 255) in let B | use smaller \
          values, or cast the operands to a wider type than u8 first | "
        ]
    );
}

// ---- F8: min/max of three or more: the argument site -----------------------

/// Two arguments say "an argument of max" (operands.rs, `min(b, 300)`);
/// three say "argument x of max" (min_max_n.rs: `Site::argument("x", …)`
/// for every argument), and a fixed-point literal among integers is
/// D-TYPE-MISMATCH there, where today's checker, and the elaborator with
/// two arguments, say D-MIXED-TYPES.
#[test]
fn f8_three_arguments_word_a_literal_as_two_do() {
    let got = dump("fn f(a: u8, c: u8) -> u8 {\n  return max(a, 300, c)\n}\n");
    assert_eq!(
        got,
        [
            "D-LITERAL-RANGE @43..46 300 does not fit u8 (max 255) in an argument of max | use \
          u16, or a smaller value | "
        ]
    );
    let fixed = dump("fn f(a: u8, b: u8) -> u8 {\n  return max(a, b, 1.5)\n}\n");
    assert_eq!(fixed.len(), 1, "{fixed:#?}");
    assert!(fixed[0].starts_with("D-MIXED-TYPES"), "{fixed:#?}");
}

// ---- F9: min/max of three or more name an operand without its parentheses -

/// operands_report.rs ▸ mixed_args names `l` and `r` by `self.text(origin)`,
/// not through parenthesized_origin as mixed_types does.
#[test]
fn f9_three_arguments_name_an_operand_as_written() {
    let got = dump("fn f(a: u8, b: u8, w: u16) -> u16 {\n  return max((a + b), w, a)\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("mixes u8 (a + b) with u16 w"), "{got:#?}");
}

// ---- Today's checker misses; the elaborator is right (shadow differences) --

/// Today's checker leaves an n-ary `max` untyped, so its `u8` meets a
/// `u16` unjudged, and a literal `max` past `u8` returns clean. The
/// elaborator refuses each; red without the feature, green with it.
#[test]
#[ignore = "rv55 F10: today's checker misses these; the elaborator refuses them"]
fn f10_an_n_ary_max_is_typed() {
    let mixed = "fn f(a: u8, b: u8, w: u16) -> u16 {\n  return max(a, b, a) + w\n}\n";
    assert_eq!(checked(mixed).len(), 1);
    let local = "fn f(a: u8, b: u8, w: u16) -> u16 {\n  let x = max(a, b, a)\n  return x + w\n}\n";
    assert_eq!(checked(local).len(), 1);
    let past = "fn f(a: u8) -> u8 {\n  return max(1, 300)\n}\n";
    assert_eq!(checked(past).len(), 1);
}

// ---- Sound: kept green as coverage ----------------------------------------

#[test]
fn negating_a_commented_parenthesized_sum_is_fixed_and_checks() {
    let src = in_go("  let k: i16 = -( // c\n n + m)\n");
    let out = fixed(&src);
    assert!(out.contains("-(( // c\n n + m) as i16)"), "{out}");
    assert_eq!(checked(&out), Vec::<Diagnostic>::new(), "{out}");
}

#[test]
fn a_constant_overflowing_through_an_intermediate_value_is_reported() {
    // 200 + 100 overflows u8 before the - 100 brings it back.
    let got = dump("let A: u8 = 200\nlet B: u8 = A + 100 - 100\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-LITERAL-RANGE @28..41"), "{got:#?}");
    // A typed shift drops bits and does not overflow; its difference does.
    let shifted = dump("let A: i16 = 1\nlet B: i16 = (A << 15) - 1\n");
    assert_eq!(shifted.len(), 1, "{shifted:#?}");
    // i8's least value negated, and divided by -1.
    assert_eq!(dump("let A: i8 = -128\nlet B: i8 = 0 - A\n").len(), 1);
    assert_eq!(dump("let A: i8 = -128\nlet B: i8 = A / -1\n").len(), 1);
    // Through an untyped alias.
    assert_eq!(
        dump("let A: u8 = 200\nlet B = A\nlet C: u8 = B + B\n").len(),
        1
    );
    // Wrapping operators and a widening cast fold clean.
    assert!(dump("let A: u8 = 255\nlet B: u8 = A +% 1\n").is_empty());
    assert!(dump("let A: u8 = 200\nlet B: u16 = (A as u16) + 100\n").is_empty());
}

#[test]
fn an_overflowing_constant_read_later_draws_one_diagnostic() {
    let src =
        "let A: u8 = 200\nlet B: u8 = A + A\nlet C: u8 = B + 1\nproc p() {\n  let x: u8 = C\n}\n";
    assert_eq!(dump(src).len(), 1, "{:#?}", dump(src));
}

#[test]
fn a_signed_count_after_a_line_break_is_written_on_one_line() {
    let got = checked("proc p(w: u8, m: i8) {\n  let a: u8 = w <<\n    m\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    let r = got[0].remedy.clone().unwrap_or_default();
    assert!(r.starts_with("w << (m as u8)"), "{r}");
}

#[test]
fn three_arguments_cast_each_leaf_and_keep_literals() {
    let got = dump("fn f(a: i8, w: i16) -> i16 {\n  return max(a, w, -a)\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("write max((a as i16), w, -(a as i16))"),
        "{got:#?}"
    );
}
