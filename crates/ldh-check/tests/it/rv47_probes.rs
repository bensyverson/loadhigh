//! Review rv47's probes of the elaborator's statements, whole programs and
//! shadow mode (commit 465ea9d) and the rv46 fixes and built-in types
//! (13b5a45). Each `rv47_red_…` probe asserts what the design or today's
//! checker says and fails on the code as reviewed; `rv47_suspected_…`
//! rests on a reading no ruling settles; `rv47_ok_…` records what was
//! checked and found sound. `rv47_shadow_…` probes are red only under
//! `--features ldh-check/core-typing`.

use ldh_check::core_lang::debug::ProgramProbe;

use super::core_elab_stmts::probe;

/// Today's checker's diagnostics (whatever build), as `CODE [text] message`.
fn checked(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| !d.code.name().starts_with("L-") && !d.code.name().starts_with("W-"))
        .map(|d| {
            format!(
                "{} [{}] {}",
                d.code.name(),
                src[d.primary.start..d.primary.end].trim(),
                d.message
            )
        })
        .collect()
}

fn typed_ast(src: &str) -> Option<ldh_ir::ast::Program> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p]).runnable().cloned()
}

#[track_caller]
fn clean(p: &ProgramProbe) -> String {
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.diags.is_empty(), "diags: {:?}", p.diags);
    p.program.clone().expect("a typed AST")
}

// ---- shadow mode: judge sites the elaborator never visits -----------------

/// The inventory gives table.rs ▸ typed_cell to `fit`, and shadow mode drops
/// it there; but a table is ItemBody::Other in the Core, so no judge sees
/// the cell, and the error vanishes.
#[test]
fn rv47_shadow_a_table_cell_of_the_wrong_type_is_still_reported() {
    let d = checked("record R { a: u8 = 0 }\ntable rows: R (a) { ONE: 1.5 }\n");
    assert!(
        d.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
        "a table cell's mismatch went unreported: {d:?}"
    );
    let d = checked("record R { a: u8 = 0 }\ntable rows: R (a) { ONE: true }\n");
    assert!(
        d.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
        "a table cell's mismatch went unreported: {d:?}"
    );
}

/// raster.rs ▸ band_values reaches check_value, whose emissions shadow mode
/// drops; a raster is ItemBody::Other, so no judge sees the band.
#[test]
fn rv47_shadow_a_raster_band_value_out_of_range_is_still_reported() {
    let d = checked("raster wave scroll.x {\n  lines 0..8: 300\n}\n");
    assert!(
        d.iter().any(|d| d.starts_with("D-LITERAL-RANGE")),
        "a band value's range error went unreported: {d:?}"
    );
}

/// write.rs ▸ check_value's `range` closure (fx/px range in a place; the
/// inventory's write.rs:297, judge `fit`) pushes with `report_at`, not
/// `shadow::judge_site`, so under shadow mode today's emission stays beside
/// the elaborator's. Identical text is deduplicated in lib.rs ▸ finish, so
/// this probe shows it only where the two differ; the guard's absence is
/// the finding (write.rs:314-320).
#[test]
fn rv47_shadow_an_fx_range_error_comes_from_the_elaborator_alone() {
    let d = checked("var f: fx = 0.0\nproc go() {\n  f = 200.0\n}\n");
    let ranges = d
        .iter()
        .filter(|d| d.starts_with("D-LITERAL-RANGE"))
        .count();
    assert_eq!(ranges, 1, "{d:?}");
}

// ---- positions that skip their want ---------------------------------------

/// Part 12 ▸ Positions: "`await say e`, `dialog e choice c` … text for `e`,
/// `say`, `dialog` and menu items". forms.rs ▸ wait_form types dialog's
/// text with `synth` (Nothing), and today's checker does not judge it
/// either (wait_forms.rs ▸ wait_form descends), so a number is accepted.
#[test]
fn rv47_red_a_dialog_text_is_exactly_text() {
    let p = probe("scene S {\n  await dialog 3\n}");
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
        "dialog's text took no want: {:?} {:?}",
        p.diags,
        p.program
    );
}

// ---- the typed AST is complete -------------------------------------------

/// Part 12 ▸ The typed AST: the checker gives it for a program with no
/// error. A table's rows come with no cells (program_decls.rs ▸ table), so a
/// consumer reading `typed` reads an empty table.
#[test]
fn rv47_red_a_typed_tables_rows_carry_their_cells() {
    let t = typed_ast("record R { a: u8 = 0, b: u8 = 0 }\ntable rows: R (a, b) { ONE: 1 2 }\n")
        .expect("a typed AST");
    let table = &t.tables[0];
    assert_eq!(table.rows.len(), 1);
    assert_eq!(
        table.rows[0].cells.len(),
        2,
        "a typed table row with no cells: {table:?}"
    );
}

// ---- handlers ------------------------------------------------------------

#[test]
fn rv47_ok_an_event_handler_with_binders_and_a_when_guard_is_typed() {
    let t = clean(&probe(
        "actor A 8x8 {\n  on Scored(n) when ok { x = n }\n  loop { yield }\n}\nproc go() {\n  emit Scored(x)\n}\nevent Scored(n: u8)",
    ));
    assert!(t.contains("Scored"), "{t}");
}

// ---- narrowing scope -----------------------------------------------------

const B: &str = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nvar b: B? = none\n";

#[test]
fn rv47_ok_a_narrowed_name_after_its_if_reads_the_optional() {
    let t = clean(&probe(&format!(
        "{B}proc go(p: B?) {{\n  if let p {{ p.hp = 2 }}\n  let q = p\n  b = q\n}}"
    )));
    assert!(t.contains("let q: B? = p"), "{t}");
}

#[test]
fn rv47_ok_a_guard_narrowing_ends_with_its_block() {
    let t = clean(&probe(&format!(
        "{B}proc go(p: B?) {{\n  if ok {{\n    guard let p else {{ return }}\n    p.hp = 2\n  }}\n  let q = p\n  b = q\n}}"
    )));
    assert!(t.contains("let q: B? = p"), "{t}");
}

// ---- per-body slots ------------------------------------------------------

#[test]
fn rv47_ok_handler_and_script_locals_keep_their_own_types() {
    let t = clean(&probe(
        "actor A 8x8 {\n  on press a {\n    let k: u16 = 300\n    w = k\n  }\n  on press b {\n    let j: bool = true\n    ok = j\n  }\n  let s: fx = 1.5\n  f = s\n  loop { yield }\n}",
    ));
    assert!(t.contains("let k: u16"), "{t}");
    assert!(t.contains("let j: bool"), "{t}");
    assert!(t.contains("let s: fx"), "{t}");
}

// ---- recursion depth -----------------------------------------------------

fn nested(open: &str, close: &str, n: usize, inner: &str) -> String {
    format!("{}{inner}{}", open.repeat(n), close.repeat(n))
}

#[track_caller]
fn deep_clean(src: &str) {
    let d = checked(src);
    assert!(
        d.iter()
            .all(|d| !d.starts_with("D-") || d.starts_with("D-NESTING-TOO-DEEP")),
        "{d:?}"
    );
}

#[test]
fn rv47_ok_ifs_250_deep_in_a_handler_within_the_stack() {
    let body = nested("if ok {\n", "}\n", 250, "x = 1\n");
    deep_clean(&format!(
        "var x: u8 = 0\nvar ok: bool = false\nactor A 8x8 {{\n  on press a {{\n{body}  }}\n  loop {{ yield }}\n}}\n"
    ));
}

#[test]
fn rv47_ok_matches_250_deep_within_the_stack() {
    let body = nested("match x {\n_ => {\n", "}\n}\n", 125, "x = 1\n");
    deep_clean(&format!("var x: u8 = 0\nproc go() {{\n{body}}}\n"));
}

#[test]
fn rv47_ok_races_250_deep_within_the_stack() {
    let body = nested("race {\n", "} with {\nyield\n}\n", 250, "yield\n");
    deep_clean(&format!("task go() {{\n{body}}}\n"));
}
