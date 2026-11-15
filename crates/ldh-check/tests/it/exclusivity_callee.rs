//! An `inout` argument may not overlap a global or field its callee writes,
//! its callees' writes included (03 ▸ Callables ▸ Parameters ▸
//! Exclusivity; leaf `FsvTEA`): D-EXCLUSIVITY in its second wording, as for
//! a by-value argument (by_value_exclusivity.rs). A callee that reads
//! the place and writes through its parameter is the third wording
//! (question 272 (1); exclusivity_read_half.rs, question 524).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<(String, u32, u32, String)> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .into_iter()
        .map(|d| {
            let (l, c) = (d.primary.line, d.primary.col);
            (d.code.name().to_owned(), l, c, d.message)
        })
        .collect()
}

#[track_caller]
fn refused(src: &str, line: u32, col: u32, message: &str) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, k, m)| c == "D-EXCLUSIVITY" && *l == line && *k == col && m == message),
        "want D-EXCLUSIVITY at {line}:{col}: {message}\ngot {got:#?}\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

const STATS: &str =
    "record Stats { hp: u8, mp: u8 }\nvar stats: Stats = Stats(hp: 3, mp: 1)\nvar g: u8 = 0\n";

#[test]
fn an_inout_global_the_callee_writes_is_refused_at_the_call() {
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  stats.hp = 0\n  r.mp = 1\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(
        &src,
        9,
        3,
        "p(&stats): stats is written by p, and stats is passed beside it",
    );
}

#[test]
fn a_write_two_calls_down_counts() {
    let src = format!(
        "{STATS}proc w() {{\n  stats.hp = 0\n}}\nproc p(inout r: Stats) {{\n  w()\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(
        &src,
        11,
        3,
        "p(&stats): stats is written by p, and stats is passed beside it",
    );
}

#[test]
fn an_inout_field_of_a_global_overlaps_a_write_to_another_field() {
    // The facts name a global by its variable: conservative (03 ▸ Parameters).
    let src = format!(
        "{STATS}proc p(inout h: u8) {{\n  stats.mp = h\n}}\nproc q() {{\n  p(&stats.hp)\n}}\n"
    );
    refused(
        &src,
        8,
        3,
        "p(&stats.hp): stats is written by p, and stats.hp is passed beside it",
    );
}

#[test]
fn an_inout_actor_field_the_callee_writes_through_another_reference_is_refused() {
    let src = "proc bump(inout n: u8, o: K) {\n  o.hp = 0\n  n = 1\n}\nactor K 8x8 {\n  hp: u8 = 3\n  rival: K? = none\n  if let o = rival {\n    bump(&hp, o)\n  }\n  wait 1\n}\npool ks: K[2]\n";
    refused(
        src,
        9,
        5,
        "bump(&hp, o): K.hp is written by bump, and hp is passed beside it",
    );
}

#[test]
fn a_call_refused_for_two_overlapping_arguments_is_refused_once() {
    let src = format!(
        "{STATS}proc p(inout a: Stats, inout b: Stats) {{\n  stats.hp = 0\n}}\nproc q() {{\n  p(&stats, &stats)\n}}\n"
    );
    let got: Vec<_> = diags(&src)
        .into_iter()
        .filter(|(c, ..)| c == "D-EXCLUSIVITY")
        .collect();
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].3.ends_with("two inout arguments may alias"),
        "{got:#?}"
    );
}

#[test]
fn an_inout_global_the_callee_writes_only_through_its_parameter_is_accepted() {
    clean(&format!(
        "{STATS}proc p(inout r: Stats) {{\n  r.hp = 0\n}}\nproc w(inout r: Stats) {{\n  p(&r)\n}}\nproc q() {{\n  w(&stats)\n}}\n"
    ));
}

#[test]
fn another_global_or_a_local_passed_inout_is_accepted() {
    clean(&format!(
        "{STATS}var other: Stats = Stats(hp: 1, mp: 1)\nproc p(inout r: Stats) {{\n  stats.hp = r.hp\n}}\nproc q() {{\n  p(&other)\n  var s = stats\n  p(&s)\n}}\n"
    ));
}

// ---- question 272 (1): a place the callee only reads -------------------------

#[test]
fn an_inout_global_the_callee_reads_is_refused_in_the_third_wording() {
    // Rulings ▸ Forty-ninth round 5: `p` sees its own writes through the
    // global it reads.
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  r.hp = stats.mp\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(
        &src,
        8,
        3,
        "p(&stats): stats is written through p's parameter, and p reads stats",
    );
    assert_eq!(diags(&src).len(), 1, "{:#?}", diags(&src));
}

#[test]
fn a_read_two_calls_down_counts() {
    let src = format!(
        "{STATS}proc w() {{\n  g = stats.hp\n}}\nproc p(inout r: Stats) {{\n  w()\n  r.hp = 1\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(
        &src,
        12,
        3,
        "p(&stats): stats is written through p's parameter, and p reads stats",
    );
}

#[test]
fn an_inout_field_of_a_global_overlaps_a_read_of_another_field() {
    let src = format!(
        "{STATS}proc p(inout h: u8) {{\n  h = stats.mp\n}}\nproc q() {{\n  p(&stats.hp)\n}}\n"
    );
    refused(
        &src,
        8,
        3,
        "p(&stats.hp): stats.hp is written through p's parameter, and p reads stats",
    );
}

#[test]
fn a_callee_that_writes_and_reads_the_place_keeps_the_second_wording() {
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  g = stats.mp\n  stats.hp = 0\n  r.mp = 1\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    refused(
        &src,
        10,
        3,
        "p(&stats): stats is written by p, and stats is passed beside it",
    );
    assert_eq!(diags(&src).len(), 1, "{:#?}", diags(&src));
}

#[test]
fn a_by_value_argument_the_callee_reads_is_accepted() {
    clean(&format!(
        "{STATS}fn f(s: Stats) -> u8 {{\n  return s.hp + stats.mp\n}}\nproc q() {{\n  g = f(stats)\n}}\n"
    ));
}

#[test]
fn an_inout_argument_beside_a_read_of_another_global_is_accepted() {
    clean(&format!(
        "{STATS}var other: Stats = Stats(hp: 1, mp: 1)\nproc p(inout r: Stats) {{\n  r.hp = stats.hp\n}}\nproc q() {{\n  p(&other)\n}}\n"
    ));
}

#[test]
fn an_unmarked_inout_argument_the_callee_reads_gets_no_fix() {
    // `&` would make the call D-EXCLUSIVITY's third wording, so
    // D-INOUT-UNMARKED offers no fix and names the read.
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  r.hp = stats.mp\n}}\nproc q() {{\n  p(stats)\n}}\n"
    );
    let ds = ldh_check::check(&[parse_ok(&src)]).diagnostics;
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
