//! A by-value argument is not copied, so a call may not pass a place the
//! callee writes (rulings ▸ Twenty-eighth round 8, open question 38):
//! D-EXCLUSIVITY, in its second wording, extended to by-value arguments.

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
fn passing_a_global_the_callee_writes_is_refused_at_the_call() {
    let src = format!(
        "{STATS}proc p(r: Stats) -> u8 {{\n  stats.hp = 0\n  return r.hp\n}}\nproc q() {{\n  g = p(stats)\n}}\n"
    );
    refused(
        &src,
        9,
        7,
        "p(stats): stats is written by p, and stats is passed beside it",
    );
}

#[test]
fn passing_a_field_of_a_global_the_callee_writes_is_refused() {
    let src =
        format!("{STATS}proc p(h: u8) {{\n  stats.mp = h\n}}\nproc q() {{\n  p(stats.hp)\n}}\n");
    refused(
        &src,
        8,
        3,
        "p(stats.hp): stats is written by p, and stats.hp is passed beside it",
    );
}

#[test]
fn a_write_two_calls_down_counts() {
    let src = format!(
        "{STATS}proc w() {{\n  stats.hp = 0\n}}\nproc p(r: Stats) {{\n  w()\n}}\nproc q() {{\n  p(stats)\n}}\n"
    );
    refused(
        &src,
        11,
        3,
        "p(stats): stats is written by p, and stats is passed beside it",
    );
}

#[test]
fn passing_an_actors_field_the_callee_writes_is_refused() {
    // Not the other-argument rule: `o` may be any K, this one included.
    let src = "proc hurt(o: K, n: u8) {\n  o.hp = n\n}\nactor K 8x8 {\n  hp: u8 = 3\n  rival: K? = none\n  if let o = rival {\n    hurt(o, hp)\n  }\n  wait 1\n}\npool ks: K[2]\n";
    refused(
        src,
        8,
        5,
        "hurt(o, hp): K.hp is written by hurt, and hp is passed beside it",
    );
}

#[test]
fn passing_a_field_a_protocol_write_reaches_is_refused() {
    let src = "protocol Hp { hp: u8 }\nproc hurt(o: Hp, n: u8) {\n  o.hp = n\n}\nactor K: Hp 8x8 {\n  hp: u8 = 3\n  rival: K? = none\n  if let o = rival {\n    hurt(o, hp)\n  }\n  wait 1\n}\npool ks: K[2]\n";
    refused(
        src,
        9,
        5,
        "hurt(o, hp): Hp.hp is written by hurt, and hp is passed beside it",
    );
}

#[test]
fn passing_a_global_the_callee_only_reads_is_accepted() {
    clean(&format!(
        "{STATS}proc p(r: Stats) -> u8 {{\n  g = stats.hp\n  return r.hp\n}}\nproc q() {{\n  g = p(stats)\n}}\n"
    ));
}

#[test]
fn passing_another_global_is_accepted() {
    clean(&format!(
        "{STATS}var other: Stats = Stats(hp: 1, mp: 1)\nproc p(r: Stats) {{\n  stats.hp = r.hp\n}}\nproc q() {{\n  p(other)\n}}\n"
    ));
}

#[test]
fn passing_a_computed_value_or_a_local_is_accepted() {
    clean(&format!(
        "{STATS}proc p(h: u8) {{\n  stats.hp = h\n}}\nproc q() {{\n  p(stats.hp + 1)\n  let s = stats.hp\n  p(s)\n}}\n"
    ));
}

#[test]
fn an_inout_argument_is_not_this_rule() {
    // `&stats` is the callee's to write; exclusivity's inout rule covers it.
    clean(&format!(
        "{STATS}proc p(inout r: Stats) {{\n  r.hp = 0\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    ));
}
