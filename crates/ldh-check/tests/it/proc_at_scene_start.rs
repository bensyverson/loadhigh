//! D-PROC-IN-EXPRESSION at the expressions no body holds that run at a
//! scene's start or as the screen is drawn: a scene's `map LEVELS[i]`
//! index and a map legend spawn's argument (04 ▸ A scene declares its
//! map; a scene's legend spawns are made by its start, before its first
//! tick), and a raster band's value (04 §7, `fn`-pure). Each runs outside
//! every trail, as a top-level `var`'s start does, so a proc is refused
//! there even as the whole value, directly or through a record default
//! that a construction there leaves out, or a `fn` the expression calls
//! constructs (leaf `ouYbuq`). A proc that only writes was clean there; one
//! that reaches a `goto` is D-DEFAULT-NEEDS-TRAIL as well (effects/
//! off_trail.rs). A constant, a `var` and a pure `fn` still check clean.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// A proc with a result that only writes, a record whose default calls
/// it, and a pure `fn`.
const BASE: &str = "var n: u8 = 0\nproc bump() -> u8 {\n  n += 1\n  return 1\n}\nrecord Q { b: u8 = bump() }\nfn dbl(x: u8) -> u8 {\n  return x * 2\n}\n";

/// A `fn` that constructs `Q`, leaving `b` out: D-FN-IMPURE itself.
const MK: &str = "fn mk() -> u8 {\n  return Q().b\n}\n";

const MAPS: &str = "tiles ts (empty)\nmap l1 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nmap l2 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nlet LEVELS = [l1, l2]\n";

const LEGEND: &str = "tiles ts (empty)\nactor K 8x8 {\n  x: u8 = 0\n  loop { yield }\n}\nmap lvl cell 8 legend { '.': empty, 'k': empty spawn K(x: ARG) } \"\"\"\n.k\n\"\"\"\nscene P {\n  map lvl\n  loop { yield }\n}\n";

fn all(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{BASE}{src}"))])
}

/// Each diagnostic as `line:col CODE: message | remedy`.
fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The line and column, 1-based, of `needle`'s last occurrence in the
/// whole program.
fn at(src: &str, needle: &str) -> (u32, u32) {
    let whole = format!("{BASE}{src}");
    let off = whole.rfind(needle).expect("needle in the program");
    let before = &whole[..off];
    let line = before.matches('\n').count() + 1;
    let col = off - before.rfind('\n').map_or(0, |i| i + 1) + 1;
    (line as u32, col as u32)
}

#[track_caller]
fn clean(src: &str) {
    let got = show(&all(src));
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// The D-PROC-IN-EXPRESSION diagnostics of `src`, each checked to carry
/// no fix: there is no line before to hoist to.
fn proc_in_expr(src: &str) -> Vec<Diagnostic> {
    let ds: Vec<Diagnostic> = all(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .collect();
    for d in &ds {
        assert!(d.fixes.is_empty(), "no line before: {:?}", d.fixes);
    }
    ds
}

/// The one D-PROC-IN-EXPRESSION of `src`, at `needle`, `call` directly
/// in the expression.
#[track_caller]
fn direct(src: &str, needle: &str, call: &str) -> Diagnostic {
    let ds = proc_in_expr(src);
    assert_eq!(ds.len(), 1, "{:#?}", show(&all(src)));
    let d = ds.into_iter().next().unwrap();
    assert_eq!((d.primary.line, d.primary.col), at(src, needle), "{d:?}");
    assert!(
        d.message
            .starts_with(&format!("{call} is a proc call inside the expression ")),
        "{}",
        d.message
    );
    d
}

/// The one D-PROC-IN-EXPRESSION of `src` through `Q.b`'s default, at the
/// construction or call `needle` in `place`.
#[track_caller]
fn through_default(src: &str, needle: &str, place: &str) {
    let ds = proc_in_expr(src);
    assert_eq!(ds.len(), 1, "{:#?}", show(&all(src)));
    let d = &ds[0];
    assert_eq!((d.primary.line, d.primary.col), at(src, needle), "{d:?}");
    assert_eq!(
        d.message,
        format!("bump() in the default of Q.b would run in {place}, outside every trail")
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("set Q.b to a constant in the construction, and call bump() in a script")
    );
    assert!(
        d.secondary
            .iter()
            .any(|l| l.message == "the default of Q.b"),
        "{:?}",
        d.secondary
    );
}

// ---- A scene's map index --------------------------------------------------------

fn indexed(index: &str) -> String {
    format!("{MAPS}scene P {{\n  map LEVELS[{index}]\n  loop {{ yield }}\n}}\n")
}

#[test]
fn a_proc_as_a_whole_map_index_is_refused() {
    let src = indexed("bump()");
    let d = direct(&src, "bump()]", "bump()");
    assert_eq!(d.item.as_deref(), Some("scene P"));
}

#[test]
fn a_proc_inside_a_map_index_is_refused() {
    let src = indexed("bump() - 1");
    direct(&src, "bump() - 1", "bump()");
}

#[test]
fn a_record_default_left_out_in_a_map_index_is_refused() {
    let src = indexed("Q().b - 1");
    through_default(&src, "Q().b - 1", "scene P's map index");
}

/// The `fn` is D-FN-IMPURE for its construction; the index reaches the
/// default through it.
#[test]
fn a_fn_constructing_in_a_map_index_is_refused() {
    let src = format!("{MK}{}", indexed("mk() - 1"));
    through_default(&src, "mk() - 1", "scene P's map index");
}

#[test]
fn a_constant_var_or_pure_fn_map_index_is_clean() {
    clean(&indexed("1"));
    clean(&indexed("n"));
    clean(&indexed("dbl(n) - 1"));
    clean(&indexed("Q(b: 1).b"));
}

// ---- A legend spawn's argument --------------------------------------------------

#[test]
fn a_proc_as_a_whole_legend_argument_is_refused() {
    let src = LEGEND.replace("ARG", "bump()");
    let d = direct(&src, "bump()", "bump()");
    assert_eq!(d.item.as_deref(), Some("map lvl"));
}

#[test]
fn a_proc_inside_a_legend_argument_is_refused() {
    let src = LEGEND.replace("ARG", "bump() + 1");
    direct(&src, "bump() + 1", "bump()");
}

#[test]
fn a_record_default_left_out_in_a_legend_argument_is_refused() {
    let src = LEGEND.replace("ARG", "Q().b");
    through_default(&src, "Q().b", "a legend spawn's argument in map lvl");
}

#[test]
fn a_constant_or_pure_fn_legend_argument_is_clean() {
    clean(&LEGEND.replace("ARG", "3"));
    clean(&LEGEND.replace("ARG", "dbl(2)"));
    clean(&LEGEND.replace("ARG", "Q(b: 1).b"));
}

// ---- A raster band's value ------------------------------------------------------

fn band(value: &str) -> String {
    format!("raster road scroll.x {{\n  lines 0..16: {value}\n}}\n")
}

#[test]
fn a_record_default_left_out_in_a_band_is_refused() {
    let src = band("Q().b + 1");
    through_default(&src, "Q().b + 1", "a band of raster road");
}

#[test]
fn a_fn_constructing_in_a_band_is_refused() {
    let src = format!("{MK}{}", band("mk()"));
    through_default(&src, "mk()\n}\n", "a band of raster road");
}

#[test]
fn a_band_giving_every_field_is_clean() {
    clean(&band("Q(b: 1).b + dbl(n)"));
}
