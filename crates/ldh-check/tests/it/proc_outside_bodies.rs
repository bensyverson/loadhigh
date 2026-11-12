//! A proc call, or a ring's pop, in an expression no body holds: an actor's
//! or scene's field default, a parameter's default, a top-level `var`'s
//! initializer, or a raster band's value (leaf `FmVzKb`). Inside a larger
//! expression none is a statement or the whole right-hand side of a `let`
//! or an assignment (03 ▸ Where a proc may be called); a default is an
//! argument of every call that omits it, and a band is `fn`-pure (04 §7),
//! so a call in either is refused even whole. Each is D-PROC-IN-EXPRESSION,
//! never fixable: there is no line before to hoist to. Question 413 asks
//! about the call as the whole of a field default (built as standing) or a
//! top-level `var`'s initializer (built as refused). A top-level `let` is
//! D-LET-NOT-CONSTANT's (it is evaluated at compile time), and a hole of a
//! top-level `var`'s template is const_let.rs's, so neither is reported
//! twice.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src)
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
    let got = codes(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// The one diagnostic of `src`: D-PROC-IN-EXPRESSION at line `line`,
/// column `col`, with no fix.
#[track_caller]
fn refused(src: &str, line: u32, col: u32) -> ldh_diag::Diagnostic {
    let ds = full(src);
    assert!(
        ds.len() == 1 && ds[0].code.name() == "D-PROC-IN-EXPRESSION",
        "want one D-PROC-IN-EXPRESSION, got {:#?}\n{src}",
        codes(src)
    );
    let d = ds.into_iter().next().unwrap();
    assert_eq!((d.primary.line, d.primary.col), (line, col), "{d:?}");
    assert!(
        d.fixes.is_empty(),
        "no line before to hoist to: {:?}",
        d.fixes
    );
    d
}

/// Lines 1 to 5: a var and a proc with a result that writes it.
const TWICE: &str = "var n: u8 = 0\nproc twice(x: u8) -> u8 {\n  n = x\n  return x\n}\n";

#[test]
fn a_proc_inside_an_actors_field_default_is_refused() {
    let src = format!("{TWICE}actor Foe 8x8 {{\n  hp: u8 = twice(3) + 1\n}}\n");
    let d = refused(&src, 7, 12);
    assert_eq!(
        d.message,
        "twice(3) is a proc call inside the expression hp: u8 = twice(3) + 1"
    );
    assert_eq!(d.item.as_deref(), Some("actor Foe"));
    assert_eq!(
        d.remedy.as_deref(),
        Some("drop the default and set the field in a script: hp = twice(3) + 1")
    );
}

/// Provisional: question 413 asks whether a field default that is the call
/// whole is a whole right-hand side; built as yes, since the spawn sets the
/// defaults at its statement in declaration order (04 ▸ 3).
#[test]
fn a_proc_as_a_whole_field_default_stands() {
    clean("actor Foe 8x8 {\n  hp: u8 = rand(1, 4)\n}\n");
    clean(&format!(
        "{TWICE}scene Play {{\n  lives: u8 = twice(4)\n  yield\n}}\nstart Play\n"
    ));
}

#[test]
fn a_proc_in_a_scenes_field_default_is_refused() {
    let src =
        format!("{TWICE}scene Play {{\n  lives: u8 = 1 + twice(4)\n  yield\n}}\nstart Play\n");
    let d = refused(&src, 7, 19);
    assert_eq!(d.item.as_deref(), Some("scene Play"));
}

#[test]
fn a_proc_in_a_parameters_default_is_refused() {
    let src = format!("{TWICE}proc f(k: u8 = twice(2) + 1) {{\n  n = k\n}}\n");
    let d = refused(&src, 6, 16);
    assert_eq!(
        d.message,
        "twice(2) is a proc call inside the expression k: u8 = twice(2) + 1"
    );
    assert_eq!(d.item.as_deref(), Some("proc f"));
    assert_eq!(
        d.remedy.as_deref(),
        Some("drop the default and pass the value at each call, computed on the line before it")
    );
}

#[test]
fn a_proc_inside_a_top_level_vars_initializer_is_refused() {
    let src = format!("{TWICE}var h: u8 = twice(1) + 1\n");
    let d = refused(&src, 6, 13);
    assert_eq!(
        d.message,
        "twice(1) is a proc call inside the expression var h: u8 = twice(1) + 1"
    );
    assert_eq!(d.item.as_deref(), Some("var h"));
    assert_eq!(
        d.remedy.as_deref(),
        Some("start h at a constant and set it in a script: h = twice(1) + 1")
    );
}

/// Provisional: question 413 asks whether a top-level `var`'s whole
/// initializer is a whole right-hand side.
#[test]
fn a_proc_as_a_top_level_vars_whole_initializer_is_refused() {
    refused(&format!("{TWICE}var g: u8 = twice(1)\n"), 6, 13);
}

#[test]
fn a_proc_in_a_raster_bands_value_is_refused() {
    let src = format!("{TWICE}raster road scroll.x {{\n  lines 0..16: twice(5) + 1\n}}\n");
    let d = refused(&src, 7, 16);
    assert_eq!(d.item.as_deref(), Some("raster road"));
    assert_eq!(
        d.message,
        "twice(5) is a proc call inside the expression lines 0..16: twice(5) + 1"
    );
}

#[test]
fn a_proc_in_a_hole_of_a_field_defaults_template_is_refused_once() {
    let d = refused(
        "actor Foe 8x8 {\n  msg: text = \"hp {rand(0, 3)}\"\n}\n",
        2,
        20,
    );
    assert_eq!(
        d.message,
        "rand(0, 3) is a proc call inside the expression {rand(0, 3)}"
    );
    // Set in a script, the same template would hold the call again.
    assert_eq!(
        d.remedy.as_deref(),
        Some("call it in a proc, keep its result in a var, and name the var in the hole")
    );
}

#[test]
fn a_pop_in_a_top_level_vars_initializer_is_refused() {
    let src = "var hist: ring<u8, 4>\nvar first: u8 = hist.pop() ?? 0\n";
    let d = refused(src, 2, 17);
    assert!(
        d.message
            .starts_with("hist.pop() is a proc call inside the expression var first"),
        "got {:?}",
        d.message
    );
}

#[test]
fn a_top_level_let_is_let_not_constant_alone() {
    let got = codes(&format!("{TWICE}let L: u8 = twice(1) + 1\n"));
    assert!(
        got.len() == 1 && got[0].starts_with("D-LET-NOT-CONSTANT"),
        "got {got:#?}"
    );
}

#[test]
fn a_hole_of_a_top_level_vars_template_is_reported_once() {
    let got = codes("var T: text = \"{rand(0, 3)}\"\n");
    assert!(
        got.len() == 1 && got[0].starts_with("D-PROC-IN-EXPRESSION :1:17"),
        "got {got:#?}"
    );
}

#[test]
fn a_fn_or_a_constant_in_a_default_stands() {
    clean(
        "let BASE: u8 = 3\nfn dbl(x: u8) -> u8 {\n  return x * 2\n}\nvar g: u8 = dbl(BASE)\nactor Foe 8x8 {\n  hp: u8 = dbl(2) + BASE\n}\nproc f(k: u8 = dbl(1)) {\n  g = k\n}\nraster road scroll.x {\n  lines 0..16: dbl(g)\n}\n",
    );
}
