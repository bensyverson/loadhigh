//! Review rv194's probes of commit feaf276e (leaf `ouYbuq`): a proc
//! reached at a scene's start from a map index or a legend argument, or
//! as a band is drawn, through a record's, a payload's or a parameter's
//! default, in both rules (D-PROC-IN-EXPRESSION, decl_calls.rs, and
//! D-DEFAULT-NEEDS-TRAIL, effects/off_trail.rs); and what must stay
//! clean beside them (question 413's field defaults).

use super::rv101_probes::diags_files;

/// A proc with a result that only writes, a proc that reaches a `goto`,
/// records whose defaults call each, and a union whose payload default
/// calls the writer.
const BASE: &str = "game T { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = false\nvar n: u8 = 0\nproc bump() -> u8 {\n  n += 1\n  return 1\n}\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\nrecord Q { b: u8 = bump() }\nrecord G { b: u8 = leave() }\nunion M { On(level: u8 = bump()), Off }\nfn lv(m: M) -> u8 {\n  return 1\n}\n";

const MAPS: &str = "tiles ts (empty)\nmap l1 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nmap l2 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nlet LEVELS = [l1, l2]\n";

fn codes(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{src}"))])
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn has(src: &str, code: &str) -> bool {
    codes(src).iter().any(|c| c.contains(code))
}

#[track_caller]
fn clean(src: &str) {
    let got = codes(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

fn indexed(index: &str, extra: &str) -> String {
    format!("{MAPS}{extra}scene P {{\n  map LEVELS[{index}]\n  loop {{ yield }}\n}}\n")
}

fn legend(arg: &str, extra: &str) -> String {
    format!(
        "tiles ts (empty)\n{extra}actor K 8x8 {{\n  x: u8 = 0\n  q: Q = Q(b: 0)\n  loop {{ yield }}\n}}\nmap lvl cell 8 legend {{ '.': empty, 'k': empty spawn K({arg}) }} \"\"\"\n.k\n\"\"\"\nscene P {{\n  map lvl\n  loop {{ yield }}\n}}\n"
    )
}

fn band(value: &str, extra: &str) -> String {
    format!("{extra}raster road scroll.x {{\n  lines 0..16: {value}\n}}\n")
}

/// `fn pick` leaves its parameter's default `Q()` out of every call that
/// omits it, and `Q()` leaves out `b`, whose default calls `bump`.
const PICK: &str = "fn pick(q: Q = Q()) -> u8 {\n  return q.b\n}\n";
const PICK_G: &str = "fn pickg(q: G = G()) -> u8 {\n  return q.b\n}\n";

// ---- Escape paths: a parameter's default, a bare payload variant ---------------

/// The default chain ends in a proc whatever the index's own syntax; some
/// refusal must name it (at the parameter or at the index).
#[test]
fn a_map_index_through_a_parameters_record_default_is_refused() {
    let src = indexed("pick() - 1", PICK);
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

#[test]
fn a_map_index_through_a_bare_payload_variant_is_refused() {
    let src = indexed("lv(.On)", "");
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

#[test]
fn a_legend_argument_of_a_whole_record_left_to_its_default_is_refused() {
    let src = legend("q: Q()", "");
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

#[test]
fn a_legend_argument_through_a_parameters_record_default_is_refused() {
    let src = legend("x: pick()", PICK);
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

#[test]
fn a_band_through_a_parameters_record_default_is_refused() {
    let src = band("pick()", PICK);
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

#[test]
fn a_band_through_a_bare_payload_variant_is_refused() {
    let src = band("lv(.On)", "");
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

/// The other rule: a `goto` reached through a parameter's record default
/// from a map index and a legend argument.
#[test]
fn a_goto_through_a_parameters_record_default_is_refused_in_both_places() {
    let src = indexed("pickg() - 1", PICK_G);
    assert!(has(&src, "D-DEFAULT-NEEDS-TRAIL"), "{:#?}", codes(&src));
    let src = legend("x: pickg()", PICK_G);
    assert!(has(&src, "D-DEFAULT-NEEDS-TRAIL"), "{:#?}", codes(&src));
}

#[test]
fn a_goto_through_a_record_default_is_refused_in_both_rules() {
    let src = indexed("G().b - 1", "");
    assert!(has(&src, "D-DEFAULT-NEEDS-TRAIL"), "{:#?}", codes(&src));
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
    let src = legend("x: G().b", "");
    assert!(has(&src, "D-DEFAULT-NEEDS-TRAIL"), "{:#?}", codes(&src));
    assert!(has(&src, "D-PROC-IN-EXPRESSION"), "{:#?}", codes(&src));
}

// ---- What stays clean -----------------------------------------------------------

/// Question 413: a field default's whole proc call stands, and a record
/// default left out in one is judged as a field's; the map index reading
/// the field the default set calls nothing.
#[test]
fn a_scene_field_default_calling_a_proc_and_an_index_reading_it_stay_clean() {
    clean(&format!(
        "{MAPS}scene P {{\n  lvl: u8 = bump()\n  q: u8 = Q().b\n  map LEVELS[lvl]\n  loop {{ yield }}\n}}\n"
    ));
}

/// An actor field default's whole proc call stands (question 413), and a
/// legend spawn that leaves the field out is not a legend argument.
#[test]
fn a_legend_spawn_leaving_out_a_proc_field_default_stays_clean() {
    clean(
        "tiles ts (empty)\nactor K 8x8 {\n  x: u8 = bump()\n  loop { yield }\n}\nmap lvl cell 8 legend { '.': empty, 'k': empty spawn K() } \"\"\"\n.k\n\"\"\"\nscene P {\n  map lvl\n  loop { yield }\n}\n",
    );
}

/// A parameter default and a record default that give every field, and a
/// payload variant written with its field, call nothing.
#[test]
fn defaults_given_in_full_stay_clean() {
    let pure = "fn pick2(q: Q = Q(b: 2)) -> u8 {\n  return q.b\n}\n";
    clean(&indexed("pick2() - 2", pure));
    clean(&indexed("lv(.On(level: 0))", ""));
    clean(&legend("x: pick2(), q: Q(b: 1)", pure));
    clean(&band("pick2() + lv(.Off)", pure));
}
