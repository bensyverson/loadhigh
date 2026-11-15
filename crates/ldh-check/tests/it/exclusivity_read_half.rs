//! D-EXCLUSIVITY's read half (its third wording) only when the callee, or a
//! callee of its, writes through the `inout` parameter (rulings ▸
//! Eighty-eighth round 9, question 524 (b); 03 ▸ Callables ▸ Parameters ▸
//! Exclusivity): only then can the callee's read see a value the call
//! changed. An `inout` the callee never writes overlaps its reads freely.
//! A write to the place by name stays the second wording, whatever the
//! callee does with its parameter.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn summary(ds: &[ldh_diag::Diagnostic]) -> Vec<(String, u32, u32, String)> {
    ds.iter()
        .map(|d| {
            let (l, c) = (d.primary.line, d.primary.col);
            (d.code.name().to_owned(), l, c, d.message.clone())
        })
        .collect()
}

#[track_caller]
fn refused(src: &str, line: u32, col: u32, message: &str) {
    let got = summary(&diags(src));
    assert!(
        got.iter()
            .any(|(c, l, k, m)| c == "D-EXCLUSIVITY" && *l == line && *k == col && m == message),
        "want D-EXCLUSIVITY at {line}:{col}: {message}\ngot {got:#?}\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = summary(&diags(src));
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// No D-EXCLUSIVITY, whatever else the program gets (D-RECURSION).
#[track_caller]
fn no_exclusivity(src: &str) {
    let got = summary(&diags(src));
    assert!(
        got.iter().all(|(c, ..)| c != "D-EXCLUSIVITY"),
        "want no D-EXCLUSIVITY, got {got:#?}\n{src}"
    );
}

const STATS: &str =
    "record Stats { hp: u8, mp: u8 }\nvar stats: Stats = Stats(hp: 3, mp: 1)\nvar g: u8 = 0\n";

const READ_THIRD: &str = "p(&stats): stats is written through p's parameter, and p reads stats";

#[test]
fn an_inout_the_callee_reads_beside_the_global_and_never_writes_is_accepted() {
    // Question 524's own example.
    clean(&format!(
        "{STATS}proc p(inout r: Stats) {{\n  g = stats.mp + r.hp\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    ));
}

#[test]
fn a_write_to_a_member_of_the_parameter_is_a_write_through_it() {
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  g = stats.mp\n  r.hp = 1\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(&src, 9, 3, READ_THIRD);
}

#[test]
fn a_write_to_an_element_of_the_parameter_is_a_write_through_it() {
    let src = "var arr: u8[3] = [1, 2, 3]\nvar g: u8 = 0\nproc p(inout a: u8[3]) {\n  g = arr[1]\n  a[0] = 5\n}\nproc q() {\n  p(&arr)\n}\n";
    refused(
        src,
        8,
        3,
        "p(&arr): arr is written through p's parameter, and p reads arr",
    );
}

#[test]
fn reading_an_element_of_the_parameter_alone_is_accepted() {
    clean(
        "var arr: u8[3] = [1, 2, 3]\nvar g: u8 = 0\nproc p(inout a: u8[3]) {\n  g = arr[1] + a[0]\n}\nproc q() {\n  p(&arr)\n}\n",
    );
}

#[test]
fn a_nested_callee_writing_through_the_forwarded_parameter_counts() {
    let src = format!(
        "{STATS}proc w(inout x: Stats) {{\n  x.hp = 1\n}}\nproc p(inout r: Stats) {{\n  g = stats.mp\n  w(&r)\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(&src, 12, 3, READ_THIRD);
}

#[test]
fn a_write_three_callees_down_through_the_forwarded_parameter_counts() {
    let src = format!(
        "{STATS}proc v(inout y: u8) {{\n  y = 2\n}}\nproc w(inout x: Stats) {{\n  v(&x.mp)\n}}\nproc p(inout r: Stats) {{\n  g = stats.mp\n  w(&r)\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(&src, 15, 3, READ_THIRD);
}

#[test]
fn a_nested_callee_that_only_reads_the_forwarded_parameter_writes_nothing() {
    clean(&format!(
        "{STATS}proc w(inout x: Stats) {{\n  g = x.hp\n}}\nproc p(inout r: Stats) {{\n  g = stats.mp\n  w(&r)\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    ));
}

#[test]
fn a_forwarded_field_of_the_parameter_counts_by_the_parameter_it_binds() {
    // `w` writes its first parameter only: `&r` bound to the second is not
    // written through.
    let only_second = format!(
        "{STATS}var other: Stats = Stats(hp: 1, mp: 1)\nproc w(inout x: Stats, inout y: Stats) {{\n  x.hp = y.mp\n}}\nproc p(inout r: Stats) {{\n  g = stats.mp\n  w(&other, &r)\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    clean(&only_second);
    let by_label = format!(
        "{STATS}var other: Stats = Stats(hp: 1, mp: 1)\nproc w(inout x: Stats, inout y: Stats) {{\n  x.hp = y.mp\n}}\nproc p(inout r: Stats) {{\n  g = stats.mp\n  w(y: &other, x: &r)\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(&by_label, 13, 3, READ_THIRD);
}

#[test]
fn a_callee_writing_the_global_by_name_keeps_the_second_wording() {
    // Not a write through the parameter: the second wording's own rule.
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  stats.hp = r.mp\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(
        &src,
        8,
        3,
        "p(&stats): stats is written by p, and stats is passed beside it",
    );
}

#[test]
fn a_ring_method_that_changes_the_parameter_is_a_write_through_it() {
    let writes = "var log: ring<u8, 4> = []\nvar g: u8 = 0\nproc p(inout r: ring<u8, 4>) {\n  g = log.size()\n  r.push(1)\n}\nproc q() {\n  p(&log)\n}\n";
    refused(
        writes,
        8,
        3,
        "p(&log): log is written through p's parameter, and p reads log",
    );
    let reads = "var log: ring<u8, 4> = []\nvar g: u8 = 0\nproc p(inout r: ring<u8, 4>) {\n  g = log.size() + r.size()\n}\nproc q() {\n  p(&log)\n}\n";
    clean(reads);
}

#[test]
fn a_std_callee_writing_through_the_forwarded_parameter_counts() {
    let src = "use std.shmup\nvar rank: shmup.Rank = shmup.Rank()\nvar g: u8 = 0\nproc p(inout r: shmup.Rank) {\n  g = rank.level\n  let up = shmup.gain(&r, 1, 10)\n}\nproc q() {\n  p(&rank)\n}\n";
    refused(
        src,
        9,
        3,
        "p(&rank): rank is written through p's parameter, and p reads rank",
    );
}

#[test]
fn mutual_recursion_writing_through_the_parameter_counts() {
    let src = format!(
        "{STATS}proc a(inout r: Stats) {{\n  g = stats.mp\n  b(&r)\n}}\nproc b(inout s: Stats) {{\n  s.hp = 1\n  a(&s)\n}}\nproc q() {{\n  a(&stats)\n}}\n"
    );
    refused(
        &src,
        13,
        3,
        "a(&stats): stats is written through a's parameter, and a reads stats",
    );
}

#[test]
fn recursion_that_never_writes_through_the_parameter_is_not_exclusivity() {
    no_exclusivity(&format!(
        "{STATS}proc a(inout r: Stats) {{\n  g = stats.mp\n  b(&r)\n}}\nproc b(inout s: Stats) {{\n  g = s.hp\n  a(&s)\n}}\nproc q() {{\n  a(&stats)\n}}\n"
    ));
    no_exclusivity(&format!(
        "{STATS}proc a(inout r: Stats) {{\n  g = stats.mp + r.hp\n  a(&r)\n}}\nproc q() {{\n  a(&stats)\n}}\n"
    ));
}

#[test]
fn an_unmarked_inout_the_callee_never_writes_gets_its_fix_and_the_fix_is_clean() {
    // Both halves agree: the elaborator offers `&` where the marked call
    // checks clean.
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  g = stats.mp + r.hp\n}}\nproc q() {{\n  p(stats)\n}}\n"
    );
    let ds = diags(&src);
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-INOUT-UNMARKED")
        .unwrap_or_else(|| panic!("{ds:#?}"));
    assert_eq!(d.fixes.len(), 1, "{d:#?}");
    assert_eq!(d.remedy.as_deref(), Some("write &stats"), "{d:#?}");
    clean(&src.replace("p(stats)", "p(&stats)"));
}

#[test]
fn an_unmarked_inout_a_nested_callee_writes_through_gets_no_fix() {
    let src = format!(
        "{STATS}proc w(inout x: Stats) {{\n  x.hp = 1\n}}\nproc p(inout r: Stats) {{\n  g = stats.mp\n  w(&r)\n}}\nproc q() {{\n  p(stats)\n}}\n"
    );
    let ds = diags(&src);
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-INOUT-UNMARKED")
        .unwrap_or_else(|| panic!("{ds:#?}"));
    assert!(d.fixes.is_empty(), "{d:#?}");
    assert_eq!(
        d.remedy.as_deref(),
        Some("pass a place p does not read: p reads stats, and inout may not overlap it")
    );
}

#[test]
fn a_forward_to_a_callee_whose_parameters_are_unknown_counts_as_a_write() {
    // `std.topdown` is not embedded: its members are untyped and their
    // facts unknown, so nothing shows `nudge` leaves its parameter alone.
    let src = format!(
        "use std.topdown\n{STATS}proc p(inout r: Stats) {{\n  g = stats.mp\n  topdown.nudge(&r)\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(&src, 10, 3, READ_THIRD);
}
