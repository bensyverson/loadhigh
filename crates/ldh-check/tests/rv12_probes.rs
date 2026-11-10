//! Probes from review rv12 of 35bfe6d (the Twenty-sixth round's six names,
//! checker side). Each is ignored and fails when run with `-- --ignored`:
//! it asserts what the design or the rulings say, which the checker does
//! not yet do.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

/// `(code, line, message)` of every diagnostic.
fn diags(src: &str) -> Vec<(String, u32, String)> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect()
}

const PALS: &str = "palette plain (white, lightgray, darkgray, black)\npalette inverted (black, darkgray, lightgray, white)\n";

/// 04 §7 ▸ The background's palette: "a `fn` that writes it is
/// D-FN-IMPURE, as any write to the screen is". The checker does report
/// D-FN-IMPURE, but because the effect pass cannot place `bg.pal` at all
/// (effects/paths.rs ▸ a builtin base with steps is `unknown()`), and its
/// message tells the author so: "the checker cannot tell what bg.pal
/// refers to here". `clear(bg)` in a fn is reported as a write to the
/// background. The twenty_sixth_round and reva05 tests that pin this pass
/// for that reason.
#[test]
#[ignore = "rv12: bg.pal is an unknown place to the effect pass"]
fn a_fn_writing_bg_pal_is_impure_as_a_screen_write() {
    let got = diags(&format!(
        "{PALS}fn w() -> u8 {{\n  bg.pal = plain\n  return 1\n}}\n"
    ));
    let impure: Vec<_> = got.iter().filter(|(c, _, _)| c == "D-FN-IMPURE").collect();
    assert_eq!(impure.len(), 1, "{got:#?}");
    assert!(
        !impure[0].2.contains("cannot tell"),
        "bg.pal is a known place (04 §7), yet: {}",
        impure[0].2
    );
}

/// The same cause seen in the effect facts: a proc whose one statement is
/// `bg.pal = plain` has incomplete facts, as if it wrote through an
/// unknown reference, while a proc calling `clear(bg)` is complete.
#[test]
#[ignore = "rv12: bg.pal is an unknown place to the effect pass"]
fn a_proc_writing_bg_pal_has_complete_effects() {
    let src = format!("{PALS}proc w() {{\n  bg.pal = plain\n}}\nproc c() {{\n  clear(bg)\n}}\n");
    let parses = [parse_ok(&src)];
    let checked = ldh_check::check(&parses);
    let c = checked.program.effects.callable("c").unwrap();
    assert!(c.complete, "baseline: {c:?}");
    let w = checked.program.effects.callable("w").unwrap();
    assert!(w.complete, "{w:?}");
}

/// D-LET-NOT-CONSTANT (const_let.rs): a top-level `let` may not read
/// run-time state. `bg.pal` is "the palette last set" (04 §7 ▸ The
/// background's palette), which changes as the program runs, yet
/// `let START: palette = bg.pal` is clean: `bg` is not in
/// `RUN_TIME_BUILTINS`, and `bg.pal` is new in 35bfe6d. (`let X = ticks`
/// and `let X = camera.x` are refused.)
#[test]
#[ignore = "rv12: a top-level let may read bg.pal"]
fn a_top_level_let_reading_bg_pal_is_not_constant() {
    let got = diags(&format!(
        "{PALS}let START: palette = bg.pal\nscene S {{\n  wait 1\n}}\nstart S\n"
    ));
    assert!(
        got.iter().any(|(c, _, _)| c == "D-LET-NOT-CONSTANT"),
        "{got:#?}"
    );
}

/// 04 §7 ▸ A scene shows a band by naming it: two bands on one line are
/// D-RASTER-TARGET-TWICE, "and so is one band named twice"; 08's row says
/// the same. raster.rs finds a clash only through a shared line, so a band
/// with no `lines` items (which parses) named twice is clean.
#[test]
#[ignore = "rv12: a band with no lines named twice is clean"]
fn one_band_with_no_lines_named_twice_is_target_twice() {
    let got =
        diags("raster a scroll.x {\n}\nscene S {\n  raster a\n  raster a\n  wait 1\n}\nstart S\n");
    assert!(
        got.iter().any(|(c, _, _)| c == "D-RASTER-TARGET-TWICE"),
        "{got:#?}"
    );
}

/// Rulings ▸ Twenty-sixth round 2: `scroll_x_at(line)` / `scroll_y_at(line)`,
/// "legal only in `test` blocks". The checker accepts them in a scene's
/// body; question 121 files the placement as open, with "allow them
/// anywhere" among its options.
#[test]
#[ignore = "rv12: the ruled test-only rule is not built"]
fn scroll_x_at_outside_a_test_is_refused() {
    let got = diags("scene S {\n  let x: u8 = scroll_x_at(3)\n  wait 1\n}\nstart S\n");
    assert!(!got.is_empty(), "scroll_x_at in a scene body is clean");
}
