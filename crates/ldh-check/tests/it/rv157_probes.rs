//! Review rv157's probes of commit 090f75a8: D-TYPE-TOO-BIG's sizes and
//! once-per-cause reporting, W-TASK-COPIES-ARG's verdicts on the shared
//! sizer, and the std modules' file order.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

const HEAD: &str = "game G { target: dmg, edition: 1 }\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{HEAD}{decls}"))])
}

fn show(d: &[Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| {
            format!(
                "{}:{}:{} {}: {}",
                d.primary.file,
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn codes(decls: &str) -> Vec<&'static str> {
    diags(decls).iter().map(|d| d.code.name()).collect()
}

fn too_big(decls: &str) -> Vec<String> {
    show(&diags(decls))
        .into_iter()
        .filter(|s| s.contains("D-TYPE-TOO-BIG"))
        .collect()
}

// ---- sizes at the boundary, kind by kind -----------------------------------

#[test]
fn arrays_of_arrays_at_the_boundary() {
    assert_eq!(codes("record R { c: u8[64][128] }\n"), Vec::<&str>::new());
    assert_eq!(
        codes("record R { c: u8[64][128], n: u8 }\n"),
        ["D-TYPE-TOO-BIG"]
    );
    assert_eq!(codes("record R { c: u16[32][128] }\n"), Vec::<&str>::new());
    assert_eq!(codes("record R { c: u16[32][129] }\n"), ["D-TYPE-TOO-BIG"]);
}

#[test]
fn fx_and_enums_at_the_boundary() {
    assert_eq!(codes("record R { f: fx[4096] }\n"), Vec::<&str>::new());
    assert_eq!(codes("record R { f: fx[4097] }\n"), ["D-TYPE-TOO-BIG"]);
    assert_eq!(
        codes("enum E { a, b, c }\nrecord R { e: E[8192] }\n"),
        Vec::<&str>::new()
    );
    assert_eq!(
        codes("enum E { a, b, c }\nrecord R { e: E[8193] }\n"),
        ["D-TYPE-TOO-BIG"]
    );
}

/// A union's tag plus its largest payload, the payload a record.
#[test]
fn a_union_of_records_at_the_boundary() {
    let rec = "record Big { a: u8[8191] }\n";
    assert_eq!(
        codes(&format!("{rec}union U {{ A(b: Big), B(c: Big), C }}\n")),
        Vec::<&str>::new()
    );
    let rec = "record Big { a: u8[8192] }\n";
    // Big fits; U is one more byte, U's own cause.
    assert_eq!(
        too_big(&format!("{rec}union U {{ A(b: Big), B(c: Big), C }}\n")).len(),
        1
    );
}

// ---- once per cause, at the right declaration ------------------------------

/// The too-big type in a second file, held from the first: one
/// diagnostic, at the second file's declaration.
#[test]
fn a_too_big_type_in_another_file_is_reported_there_once() {
    let a = format!("{HEAD}record Holder {{ h: Huge, n: u8 }}\n");
    let b = "record Huge { x: u8[9000] }\n";
    let d = show(&diags_files(&[("a.ldh", &a), ("b.ldh", b)]));
    let tb: Vec<_> = d.iter().filter(|s| s.contains("D-TYPE-TOO-BIG")).collect();
    assert_eq!(tb.len(), 1, "{d:#?}");
    assert!(tb[0].starts_with("b.ldh:1:8"), "{d:#?}");
}

/// A cycle with a too-big branch off it: the cycle is
/// D-TYPE-HOLDS-ITSELF's, the branch D-TYPE-TOO-BIG's, once each.
#[test]
fn a_cycle_with_a_too_big_branch() {
    let src = "record A { b: B[1] }\nrecord B { a: A[1], h: Huge }\nrecord Huge { x: u8[9000] }\n";
    let d = show(&diags(src));
    let tb: Vec<_> = d.iter().filter(|s| s.contains("D-TYPE-TOO-BIG")).collect();
    assert_eq!(tb.len(), 1, "{d:#?}");
    assert!(tb[0].contains("record Huge"), "{d:#?}");
    assert!(
        d.iter().any(|s| s.contains("D-TYPE-HOLDS-ITSELF")),
        "{d:#?}"
    );
}

/// A record holding a cycle and too big by its own field: the cycle's
/// undercount does not hide its own cause.
#[test]
fn a_record_holding_a_cycle_and_too_big_itself() {
    let src = "record A { b: B[1] }\nrecord B { a: A[1] }\nrecord T { a: A, x: u8[9000] }\n";
    let d = show(&diags(src));
    let tb: Vec<_> = d.iter().filter(|s| s.contains("D-TYPE-TOO-BIG")).collect();
    assert_eq!(tb.len(), 1, "{d:#?}");
    assert!(tb[0].contains("record T"), "{d:#?}");
}

/// A union whose variants all hold one too-big record: the record's.
#[test]
fn a_union_whose_variants_all_hold_one_big_record() {
    let mut src = String::from("record Huge { x: u8[9000] }\nunion U {");
    for i in 0..200 {
        src.push_str(&format!(" V{i}(h: Huge),"));
    }
    src.push_str(" }\n");
    let d = too_big(&src);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(d[0].contains("record Huge"), "{d:#?}");
}

/// A diamond: many records holding one heavy record, each fitting alone
/// but too big when a root holds them all, reported at the root alone.
#[test]
fn a_diamond_reports_the_root_alone() {
    let mut src = String::from("record Heavy { x: u8[100] }\nrecord Root {");
    for i in 0..100 {
        src.push_str(&format!(" m{i}: M{i},"));
    }
    src.push_str(" }\n");
    for i in 0..100 {
        src.push_str(&format!("record M{i} {{ h: Heavy }}\n"));
    }
    let d = too_big(&src);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(
        d[0].contains("record Root takes at least 10000 bytes"),
        "{d:#?}"
    );
}

/// A record refused for its type is not judged again by anything that
/// uses it: a `var` of it, a field default building it, a proc taking it.
#[test]
fn a_too_big_type_does_not_cascade() {
    let src = "record Huge { x: u8[9000] }\nvar h: Huge\nproc p(v: Huge) {\n  return\n}\nscene Room {\n  loop { yield }\n}\nstart Room\n";
    let d = show(&diags(src));
    assert_eq!(d.len(), 1, "{d:#?}");
}

/// A program type of the same bare name as a std type is its own.
#[test]
fn a_program_type_named_like_a_std_type() {
    let src = "use std.sequencer\nrecord Part { x: u8 }\nrecord Bank { parts: Part[300] }\n";
    assert_eq!(codes(src), Vec::<&str>::new(), "{:?}", show(&diags(src)));
}

/// A std record named through an import list, or qualified, counts its
/// size: grid.Cell is two `i8`s, so 4,097 of them pass work RAM.
#[test]
fn an_imported_std_record_counts_its_size() {
    for src in [
        "use std.grid { Cell }\nrecord B { c: Cell[4097] }\n",
        "use std.grid\nrecord B { c: grid.Cell[4097] }\n",
    ] {
        assert_eq!(codes(src), ["D-TYPE-TOO-BIG"], "{:?}", show(&diags(src)));
    }
    let src = "use std.grid { Cell }\nrecord B { c: Cell[4096] }\n";
    assert_eq!(codes(src), Vec::<&str>::new(), "{:?}", show(&diags(src)));
}

// ---- W-TASK-COPIES-ARG's verdicts on the shared sizer ----------------------

fn task_warns(fields: &str, pre: &str) -> bool {
    let src = format!(
        "{pre}record R {{ {fields} }}\ntask t(r: R) {{\n  yield\n}}\nscene Room {{\n  loop {{ yield }}\n}}\nstart Room\n"
    );
    let d = diags(&src);
    assert!(
        d.iter().all(|x| x.code.name() == "W-TASK-COPIES-ARG"),
        "{:#?}",
        show(&d)
    );
    d.iter().any(|x| x.code.name() == "W-TASK-COPIES-ARG")
}

/// Exact sizes warn past 16 bytes; a type holding a size the design does
/// not fix (a reference, a text, a ring, an optional, a typed index) never
/// warns, as the sizer before the commit held (None for each).
#[test]
fn task_copy_verdicts_by_kind() {
    let actor = "actor Hero 8x8 {\n  loop { yield }\n}\n";
    assert!(task_warns("a: u8[17]", ""));
    assert!(!task_warns("a: u8[16]", ""));
    assert!(task_warns("a: px[6]", ""));
    assert!(task_warns("a: v2[3]", ""));
    assert!(task_warns("a: vel2[5]", ""));
    assert!(!task_warns("a: vel2[4]", ""));
    assert!(task_warns("a: bool[17]", ""));
    assert!(task_warns("a: Dir[17]", ""));
    assert!(!task_warns("a: u8[20], t: text", ""));
    assert!(!task_warns("a: u8[20], h: Hero", actor));
    assert!(!task_warns("a: u8[20], h: Hero?", actor));
    assert!(!task_warns("a: ring<u8, 20>", ""));
}

// ---- time ------------------------------------------------------------------

fn best_of_three(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

fn wide_union(n: usize) -> String {
    let mut src = format!("{HEAD}record E {{ v: u8 }}\nunion U {{");
    for i in 0..n {
        src.push_str(&format!(" V{i}(e: E),"));
    }
    src.push_str(" }\n");
    src
}

/// A union of many variants, each holding a record: four times as many
/// variants check in at most eight times as long. Red before the commit
/// too (about 11x for 4,000 to 16,000 variants with D-TYPE-TOO-BIG's pass
/// commented out, 13x for that pass's own share, which builds
/// holds_itself.rs's graph a second time: its `find` per variant and per
/// field). Not named `prerelease_` while red, so scripts/pre-release.sh
/// skips it.
#[test]
#[ignore = "pre-release: a time bound (rv157 F1, a wide union in linear time)"]
fn prerelease_timing_a_wide_union_of_records_checks_in_linear_time() {
    let a = best_of_three(&wide_union(4000)).max(std::time::Duration::from_millis(2));
    let b = best_of_three(&wide_union(16000));
    eprintln!("small {a:?} large {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
