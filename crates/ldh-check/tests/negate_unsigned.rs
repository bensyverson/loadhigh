//! D-NEGATE-UNSIGNED (04 §6; 08; rulings ▸ Twenty-sixth round 4): unary
//! `-` on an unsigned operand is an error, fixed by writing the widening
//! out where a wider signed type exists.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

#[track_caller]
fn negate(src: &str) -> ldh_diag::Diagnostic {
    let all = full(src);
    assert_eq!(all.len(), 1, "{:?}", codes(src));
    let d = all.into_iter().next().expect("one diagnostic");
    assert_eq!(d.code.name(), "D-NEGATE-UNSIGNED");
    d
}

/// The source with every fix of every diagnostic applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = full(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

fn with(ty: &str, body: &str) -> String {
    format!("var a: {ty} = 3\nproc f() {{\n  {body}\n}}\n")
}

#[test]
fn negating_a_u8_is_reported_and_widened_to_i16() {
    let src = with("u8", "let n = -a");
    let d = negate(&src);
    assert_eq!(
        d.message,
        "-a negates an unsigned u8; write the widening out"
    );
    assert_eq!((d.primary.line, d.primary.col), (3, 11));
    let out = fixed(&src);
    assert!(out.contains("let n = -(a as i16)"), "{out}");
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

#[test]
fn negating_a_u16_is_widened_to_i32() {
    let src = with("u16", "let n = -a");
    let d = negate(&src);
    assert_eq!(d.remedy.as_deref(), Some("write -(a as i32)"));
    let out = fixed(&src);
    assert!(out.contains("let n = -(a as i32)"), "{out}");
    assert!(codes(&out).is_empty(), "{out}\n{:?}", codes(&out));
}

#[test]
fn negating_a_u32_has_no_fix() {
    let d = negate(&with("u32", "let n = -a"));
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
    let remedy = d.remedy.unwrap_or_default();
    assert!(remedy.contains("no wider signed type"), "{remedy}");
}

#[test]
fn a_field_operand_is_wrapped_whole() {
    let src = "record P { x: u8 }\nvar p: P = P(x: 1)\nproc f() {\n  let n = -p.x\n}\n";
    let d = negate(src);
    assert!(d.message.starts_with("-p.x negates"), "{}", d.message);
    let out = fixed(src);
    assert!(out.contains("let n = -(p.x as i16)"), "{out}");
}

#[test]
fn negating_a_signed_value_or_a_literal_is_fine() {
    for src in [
        with("i8", "let n = -a"),
        with("i16", "let n = -a"),
        with("u8", "let n: i8 = -1"),
    ] {
        assert!(codes(&src).is_empty(), "{src}\n{:?}", codes(&src));
    }
}

#[test]
fn the_negation_stays_unknown_so_nothing_cascades() {
    negate(&with("u8", "let n: i16 = -a + 1"));
}
