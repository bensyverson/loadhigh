//! Review rv81 of `90185873` (system event names reserved), `ef1a23d9`
//! (the literal-local fix withheld where widening changes a value) and
//! `beb339c0` (five walk checks moved into the elaborator). Each probe is
//! red when run with `--ignored`.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Every code `src` draws.
fn codes(src: &str) -> Vec<&'static str> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect()
}

/// F1: the walk's D-WAIT-ZERO folded any constant count
/// (`const_value(e) == Some(0)`), so `wait Z + 0` over a typed top-level
/// `let Z: u8 = 0` was refused; the elaborator's rule
/// (moved_forms.rs ▸ wait_zero_rule) sees only a bare const name or a
/// typed `Const` 0, and a typed const's arithmetic is neither.
#[test]
#[ignore = "rv81 F1: wait over typed-const arithmetic folding to 0 lost D-WAIT-ZERO"]
fn a_wait_over_typed_const_arithmetic_folding_to_zero_is_refused() {
    for count in [
        "Z + 0", "Z * 5", "Z + Z", "(Z + 0)", "W - 4", "W * 0", "W / 8",
    ] {
        let src =
            format!("let Z: u8 = 0\nlet W: u16 = 4\nscene Main {{\n  wait {count}\n  yield\n}}\n");
        assert_eq!(codes(&src), ["D-WAIT-ZERO"], "wait {count}");
    }
}

/// F2: a spawn statement into a local that hides a recycle pool's name
/// (a `let` or a loop variable) can fail, and the walk was silent; the
/// elaborator's recycling_else_rule (moved_forms.rs) checks only that no
/// pool parameter hides the name, so it warns that the else never runs,
/// beside the D-TYPE-MISMATCH that says the local hides the pool.
#[test]
#[ignore = "rv81 F2: W-UNREACHABLE on a spawn into a local hiding a recycle pool"]
fn an_else_on_a_spawn_into_a_local_named_like_a_recycle_pool_is_not_unreachable() {
    let head =
        "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool sparks: Shot[4] recycle\npool shots: Shot[4]\n";
    for body in [
        "  let sparks = 1\n  spawn Shot() in sparks else { return }\n",
        "  for sparks in shots {\n    spawn Shot() in sparks else { return }\n  }\n",
    ] {
        let src = format!("{head}proc p() {{\n{body}}}\n");
        assert_eq!(codes(&src), ["D-TYPE-MISMATCH"], "{body}");
    }
}

/// Every fix's replacement text, over all diagnostics.
fn fix_texts(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| e.replacement.clone())
        .collect()
}

/// F3 (pre-existing, before `ef1a23d9`): the literal-only local `k` is
/// inferred `u8` and stepped (`k = k * 2`, 200); a later `k = -1` offers
/// the fix `var k: i8 = 100`, which holds every literal but not the
/// stepped value, so the fixed program stops in tick 0 (`100 * 2 does not
/// fit i8`) where the u8 local held 200. u8 to i8 is no widening: the
/// width_free reasoning (infer_locals.rs) assumes the fix's type holds
/// the inferred type's range.
#[test]
#[ignore = "rv81 F3: the literal-local fix u8 -> i8 narrows a stepped local"]
fn a_stepped_unsigned_local_is_not_fixed_to_a_signed_type_of_its_width() {
    for step in ["k = k * 2", "k = k + 100", "k += 100"] {
        let src = format!("proc p() {{\n  var k = 100\n  {step}\n  k = -1\n}}\n");
        let fixes = fix_texts(&src);
        assert!(!fixes.contains(&": i8".to_owned()), "{step}: {fixes:?}");
    }
}

/// F4: the walk reported a parenthesized targets list as written, `menu
/// targets (bares)` at the `(`; the elaborator's targets_shape
/// (moved_forms.rs) reads the typed list, whose origin has lost the
/// parentheses, so the message and span both change.
#[test]
#[ignore = "rv81 F4: D-TARGETS-SHAPE on (list) changed wording and span"]
fn a_parenthesized_targets_list_keeps_the_walks_wording_and_span() {
    let src = "record Bare { name: text }\nvar bares: Bare[2]\ntask t() {\n  let c = await menu targets (bares)\n}\n";
    let d: Vec<(String, String)> = ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .filter(|d| d.code.name() == "D-TARGETS-SHAPE")
        .map(|d| {
            let span = src[d.primary.start..d.primary.end].to_owned();
            (span, d.message.clone())
        })
        .collect();
    assert_eq!(
        d,
        [(
            "(bares)".to_owned(),
            "menu targets (bares): record Bare has no hp: u8 field".to_owned()
        )]
    );
}
