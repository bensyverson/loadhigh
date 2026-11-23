//! Which canvas is one scene's own (04 §7 ▸ Canvases, Revision 1660;
//! review rv264 F1): only one every mention of which, anywhere in the
//! program, is a direct argument of a canvas built-in or `blit` in that
//! one scene's reach. A canvas whose handle is stored, passed, returned,
//! bound or compared is program state, as a `var` is, and keeps its
//! pixels across a start of the one scene that names it.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

/// What `ink_at(pad, 0, 0)` reads at scene S's second start, after the
/// first drew ink 3 there: 0 when `pad` is S's own (reset at each start),
/// 3 when it is program state. `decls` go before the scene and `uses`
/// at the top of its script.
fn seen_at_restart(decls: &str, uses: &str) -> i64 {
    let src = format!(
        "canvas pad 16x16\ncanvas other 8x8\nvar starts: u8 = 0\nvar seen: u8 = 9\n{decls}\nscene S {{\n{uses}\n  seen = ink_at(pad, 0, 0)\n  plot(pad, 0, 0, 3)\n  starts += 1\n  wait 1\n  if starts < 2 {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 4);
    let last = r.last().expect("records");
    assert_eq!(last.vars["starts"], 2, "{src}");
    last.vars["seen"]
}

#[test]
fn a_canvas_named_only_as_built_ins_and_blits_direct_argument_is_its_scenes_own() {
    let uses = "  blit(pad, 0, 0)\n  fill(pad, 0)\n  plot(pad, 1, 1, ink_at(pad, 1, 1))\n  if pad.pending { blit(pad, 2, 0) }";
    assert_eq!(seen_at_restart("", uses), 0);
}

#[test]
fn a_canvas_assigned_to_a_var_is_program_state() {
    assert_eq!(seen_at_restart("var h: canvas = other", "  h = pad"), 3);
}

#[test]
fn a_canvas_in_a_vars_initial_value_is_program_state() {
    assert_eq!(
        seen_at_restart("var h: canvas = pad", "  plot(h, 5, 5, 1)"),
        3
    );
}

#[test]
fn a_canvas_in_an_array_is_program_state() {
    assert_eq!(seen_at_restart("var pens: canvas[2] = [other, pad]", ""), 3);
}

#[test]
fn a_canvas_in_a_records_field_is_program_state() {
    assert_eq!(
        seen_at_restart(
            "record Pen { c: canvas, ink: u8 }\nvar pen: Pen = Pen(c: other, ink: 1)",
            "  pen = Pen(c: pad, ink: 2)"
        ),
        3
    );
}

#[test]
fn a_canvas_passed_to_a_proc_is_program_state() {
    assert_eq!(
        seen_at_restart("proc dot(c: canvas) {\n  plot(c, 7, 7, 1)\n}", "  dot(pad)"),
        3
    );
}

#[test]
fn a_canvas_passed_to_a_fn_is_program_state() {
    assert_eq!(
        seen_at_restart(
            "var w: u8 = 0\nfn side(c: canvas) -> u8 { return c.width }",
            "  w = side(pad)"
        ),
        3
    );
}

#[test]
fn a_canvas_returned_is_program_state() {
    assert_eq!(
        seen_at_restart(
            "fn pick() -> canvas { return pad }",
            "  plot(pick(), 7, 7, 1)"
        ),
        3
    );
}

#[test]
fn a_canvas_bound_by_a_let_is_program_state() {
    assert_eq!(seen_at_restart("", "  let c = pad\n  plot(c, 7, 7, 1)"), 3);
}

#[test]
fn a_canvas_compared_is_program_state() {
    assert_eq!(
        seen_at_restart(
            "var h: canvas = other\nvar same: bool = false",
            "  same = h == pad"
        ),
        3
    );
}

#[test]
fn a_mention_in_code_no_scene_reaches_still_makes_it_program_state() {
    assert_eq!(
        seen_at_restart("var h: canvas = other\nproc never() {\n  h = pad\n}", ""),
        3
    );
}

#[test]
fn a_canvas_set_by_a_test_is_program_state() {
    let src = "canvas pad 16x16\ncanvas other 8x8\nvar starts: u8 = 0\nvar seen: u8 = 9\nvar h: canvas = other\nscene S {\n  seen = ink_at(pad, 0, 0)\n  plot(pad, 0, 0, 3)\n  starts += 1\n  wait 1\n  if starts < 2 { goto S }\n  loop { yield }\n}\nstart S\ntest t \"set\" in S {\n  set h = pad\n  tick 1\n}\n";
    let r = records(src, 4);
    assert_eq!(r.last().expect("records").vars["seen"], 3);
}

#[test]
fn a_canvas_in_a_scene_fields_default_is_program_state() {
    assert_eq!(seen_at_restart("", "  pen: canvas = pad"), 3);
}

#[test]
fn a_canvas_as_a_parameters_default_is_program_state() {
    assert_eq!(
        seen_at_restart(
            "proc dot(x: u8, c: canvas = pad) {\n  plot(c, x, 7, 1)\n}",
            "  dot(7)"
        ),
        3
    );
}

#[test]
fn a_canvas_as_a_record_fields_default_is_program_state() {
    assert_eq!(
        seen_at_restart(
            "record Pen { ink: u8, c: canvas = pad }\nvar pen: Pen = Pen(ink: 1)",
            ""
        ),
        3
    );
}
