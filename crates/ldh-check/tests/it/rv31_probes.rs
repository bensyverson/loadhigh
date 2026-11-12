//! Review rv31 probes: optional chaining `?.`, `??` and pool subscripts as
//! `Kind?` in ldh-check (commits 620435f and 5009f2c; the optional-chaining
//! design, project/2026-11-11-optional-chaining-design.md). A defect probe
//! asserts the correct behavior and is ignored with its finding's number;
//! the rest pin what was checked and found sound.

const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
  hp: u8 = 3
  target: Foe? = none
  facing: Dir? = none
  hist: ring<u8, 4>
  xs: u8[4]
}
actor Foe 8x8 {
  hp: u8 = 1
  next: Foe? = none
}
pool bs: Ball[4]
var g: u8 = 0
var flag: bool = false
scene Main {
  yield
}
";

fn diags(body: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{DECLS}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

/// Each diagnostic as `CODE :line`, its line counted within `body`.
fn codes(body: &str) -> Vec<String> {
    let lines = DECLS.lines().count() as u32;
    diags(body)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line - lines))
        .collect()
}

/// `body` with every fix of every diagnostic applied, latest first.
fn fixed(body: &str) -> String {
    let src = format!("{DECLS}{body}");
    let mut edits: Vec<_> = diags(body).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src;
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out[DECLS.len()..].to_owned()
}

#[track_caller]
fn clean(body: &str) {
    assert_eq!(codes(body), Vec::<String>::new(), "{body}");
}

#[track_caller]
fn refused(body: &str) {
    assert!(!codes(body).is_empty(), "accepted:\n{body}");
}

// ---- F1: a default the fix of `?.` still needs is called never used ------

/// `b?.target ?? f` on a narrowed `b`: the fix of `?.` gives `b.target ??
/// f`, and `b.target` is a `Foe?`, so the default is still used. The flow
/// walk reports `?? f` as never used and its fix drops it, leaving `var t:
/// Foe = b.target`, which may be none (optional_never.rs ▸ default_unused).
#[test]
#[ignore = "rv31 F1: a lone-link chain whose last member is optional draws D-NEVER-NONE on its ??, and the fix drops a default that is used"]
fn rv31_f1_a_default_after_an_optional_member_is_used() {
    let body =
        "proc p(b: Ball?, f: Foe) {\n  if let b {\n    var t: Foe = b?.target ?? f\n  }\n}\n";
    assert_eq!(codes(body), ["D-NEVER-NONE :3"]);
    assert!(
        fixed(body).contains("var t: Foe = b.target ?? f"),
        "{}",
        fixed(body)
    );
}

/// The checker's own judgment of the same line on a `b` that is not
/// optional by its type is right: only the `?.`.
#[test]
fn rv31_a_default_after_an_optional_member_on_a_plain_reference_is_kept() {
    let body = "proc p(b: Ball, f: Foe) {\n  var t: Foe = b?.target ?? f\n}\n";
    assert_eq!(codes(body), ["D-NEVER-NONE :2"]);
    assert_eq!(
        fixed(body),
        "proc p(b: Ball, f: Foe) {\n  var t: Foe = b.target ?? f\n}\n"
    );
}

// ---- F2: the `?.` fix after a space does not parse ------------------------

/// `b ?.hp` parses (a space before `?.` is allowed, both grammars), but
/// the fix writes `.` for `?.` alone: `b .hp`, where a `.` after a space
/// starts an implicit member, a syntax error.
#[test]
#[ignore = "rv31 F2: the D-NEVER-NONE fix of `b ?.hp` gives `b .hp`, which does not parse"]
fn rv31_f2_the_chain_fix_after_a_space_parses() {
    let body = "proc p(b: Ball) {\n  g = b ?.hp\n  b ?.hp = 2\n}\n";
    assert_eq!(codes(body), ["D-NEVER-NONE :2", "D-NEVER-NONE :3"]);
    let out = format!("{DECLS}{}", fixed(body));
    let parse = ldh_syntax::check("t.ldh", &out);
    assert!(parse.errors().is_empty(), "{out}\n{:?}", parse.errors());
}

// ---- F3: a chained value escapes where D-OPTIONAL-RESULT is not hooked -----

/// Stored through an `if` expression or a cast, a chained `u8?` reaches a
/// `u8` or `u16` with no diagnostic.
#[test]
#[ignore = "rv31 F3: a chained value stored through an if expression or a cast is not refused"]
fn rv31_f3_a_chained_value_stored_through_an_if_or_a_cast_is_refused() {
    refused("proc p(b: Ball?) {\n  g = if flag { b?.hp } else { 0 }\n}\n");
    refused("proc p(b: Ball?) {\n  let w: u16 = b?.hp as u16\n}\n");
}

/// As a subscript or a range bound, a chained value is computed with.
#[test]
#[ignore = "rv31 F3: a chained value as a subscript or a range bound is not refused"]
fn rv31_f3_a_chained_value_as_an_index_or_a_bound_is_refused() {
    refused("proc p(b: Ball?, c: Ball) {\n  g = c.xs[b?.hp]\n}\n");
    refused("proc p(b: Ball?) {\n  for i in 0..b?.hp {\n    g = 1\n  }\n}\n");
}

/// A chained `bool?` used as a condition, under `!`, `&&` or `expect`.
#[test]
#[ignore = "rv31 F3: a chained bool? as a condition, under ! or &&, or in expect is not refused"]
fn rv31_f3_a_chained_bool_as_a_condition_is_refused() {
    refused("proc p(b: Ball?) {\n  if b?.alive {\n    g = 1\n  }\n}\n");
    refused("proc p(b: Ball?) {\n  if b?.alive && flag {\n    g = 1\n  }\n}\n");
    refused("proc p(b: Ball?) {\n  flag = !b?.alive\n}\n");
    refused("test t \"x\" {\n  expect bs[0]?.alive\n}\n");
}

/// The consumers the ruling names stay clean (pinned beside F3).
#[test]
fn rv31_the_ruled_consumers_of_a_chained_value_are_clean() {
    clean(
        "proc p(b: Ball?, c: Ball?) {\n  match b?.hp {\n    3 => { g = 1 }\n    _ => { }\n  }\n  let k = b?.hp == 3\n  flag = b?.hp != none\n  g = (b?.hp ?? 0) + 1\n  g = b?.xs[b?.hp ?? 0] ?? 0\n  flag = b?.hp == c?.hp\n}\n",
    );
}

// ---- F4: an optional reference reaches a plain one -------------------------

/// A pool subscript is `Ball?` and never narrows, and a chain ending in a
/// reference is optional, but either is passed, stored and returned where
/// a plain reference is wanted with no diagnostic (mismatch.rs: `(_,
/// Optional(_)) => None`). The design's P6 assumes `hurt(b, 1)` with `b:
/// Ball?` needs `if let b`.
#[test]
#[ignore = "rv31 F4: a pool subscript or chained reference passed, stored or returned as a plain reference is not refused"]
fn rv31_f4_an_optional_reference_is_not_a_plain_one() {
    refused("proc hurt(b: Ball) {\n  b.hp = 1\n}\nproc p() {\n  hurt(bs[0])\n}\n");
    refused("proc p() {\n  var k: Ball = bs[0]\n}\n");
    refused("fn r() -> Ball {\n  return bs[0]\n}\n");
    refused("proc p(b: Ball?) {\n  var k: Foe = b?.target\n}\n");
}

// ---- F5: a lend through a chain ------------------------------------------

/// `&b?.hp` to an `inout` is typed as the plain `u8` and accepted, though
/// there is no `hp` to lend when `b` is none; no rule covers it (P7 covers
/// `=` and compound writes only).
#[test]
#[ignore = "rv31 F5: a place lent to an inout through a chain is accepted, typed as the plain member"]
fn rv31_f5_a_lend_through_a_chain_is_refused() {
    refused("proc inc(inout n: u8) {\n  n += 1\n}\nproc p(b: Ball?) {\n  inc(&b?.hp)\n}\n");
}

/// Exclusivity sees two lends through one chain as aliasing (sound).
#[test]
fn rv31_exclusivity_sees_lends_through_a_chain() {
    assert_eq!(
        codes(
            "proc two(inout a: u8, inout b: u8) {\n  a = b\n}\nproc p(b: Ball?) {\n  two(&b?.hp, &b?.hp)\n}\n"
        ),
        ["D-EXCLUSIVITY :5"]
    );
}

// ---- F6: the flow walk reads a chain's type as a field's -----------------

/// `l?.mate.owner.hp` with plain reference fields: every link after `?.`
/// is present when `l` is, so the chain is correct; the flow walk reads
/// `l?.mate.owner`'s chained type, `Foe?`, as the field's own and reports
/// it (optional_judge.rs ▸ of_field_expr, `Expr::Field(_)`).
#[test]
#[ignore = "rv31 F6: a chain through plain reference fields draws a false D-OPTIONAL-UNCHECKED from the flow walk"]
fn rv31_f6_a_chain_through_plain_reference_fields_is_clean() {
    clean(
        "actor Link 8x8 {\n  owner: Foe\n  mate: Link\n}\nproc p(l: Link?) {\n  g = l?.owner.hp ?? 0\n  g = l?.mate.owner.hp ?? 0\n  l?.mate.owner.hp = 1\n}\n",
    );
}

/// The same reading reports one unchecked link twice, with two remedies.
#[test]
#[ignore = "rv31 F6: one unchecked link mid-chain is reported twice, by the checker and the flow walk"]
fn rv31_f6_an_unchecked_link_mid_chain_is_reported_once_per_link() {
    let lines = DECLS.lines().count() as u32;
    let got: Vec<String> = diags("proc p(f: Foe?) {\n  g = f?.next.next.hp ?? 0\n}\n")
        .iter()
        .map(|d| {
            format!(
                "{} :{} {}",
                d.code.name(),
                d.primary.line - lines,
                d.message
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            "D-OPTIONAL-UNCHECKED :2 f?.next may be none here (its type is Foe?)",
            "D-OPTIONAL-UNCHECKED :2 f?.next.next may be none here (its type is Foe?)",
        ]
    );
}

// ---- F7: a parenthesized chain or subscript read through ------------------

/// A parenthesized chain ends the chain, so `(b?.target).hp`, `(bs[0]).hp`
/// and `(b?.xs)[0]` read through what may be none, with no diagnostic (the
/// flow walk skips a parenthesized base, as it does for `(c).hp` with `c:
/// Ball?`, which is older).
#[test]
#[ignore = "rv31 F7: a read through a parenthesized chain or pool subscript passes"]
fn rv31_f7_a_read_through_a_parenthesized_optional_is_refused() {
    refused("proc p(b: Ball?) {\n  g = (b?.target).hp\n}\n");
    refused("proc p() {\n  g = (bs[0]).hp\n}\n");
    refused("proc p(b: Ball?) {\n  g = (b?.xs)[0]\n}\n");
}

// ---- F9: long places --------------------------------------------------------

const NODE: &str = "actor Foe 8x8 {\n  hp: u8 = 1\n  next: Foe? = none\n}\nvar g: u8 = 0\n";

/// A place is flat, so no depth limit caps it; each `.` after an optional
/// link is its own D-OPTIONAL-UNCHECKED quoting the whole prefix, so the
/// output grows with the square of the place's length (8,000 links: 8,001
/// diagnostics and 320 MB of text, measured by this review).
#[test]
#[ignore = "rv31 F9: a long place of . after an optional link gives one prefix-quoting diagnostic per link"]
fn rv31_f9_a_long_unchecked_place_reports_a_bounded_amount() {
    let src = format!(
        "{NODE}proc p(f: Foe?) {{\n  f?.next{}.hp = 1\n}}\n",
        ".next".repeat(1000)
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty());
    let d = ldh_check::check(&[parse]).diagnostics;
    let bytes: usize = d.iter().map(|d| d.message.len()).sum();
    assert!(bytes < 100_000, "{} diagnostics, {bytes} bytes", d.len());
}

// ---- depth: chains at the parser's limit (sound) ------------------------------

/// Checks `src`, syntax errors and all.
fn check_any(src: &str) -> usize {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses).diagnostics.len()
}

fn deepest_accepted(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| ldh_syntax::check("t.ldh", &make(n)).errors().is_empty();
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 4096 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn opt_links(n: usize) -> String {
    format!(
        "{NODE}proc p(f: Foe?) {{\n  g = f{}?.hp ?? 0\n}}\n",
        "?.next".repeat(n)
    )
}

fn dot_links(n: usize) -> String {
    format!(
        "{NODE}proc p(f: Foe?) {{\n  g = f?.next{}.hp ?? 0\n}}\n",
        ".next".repeat(n)
    )
}

fn defaults(n: usize) -> String {
    format!(
        "{NODE}proc p(f: Foe?) {{\n  let t = {}f\n}}\n",
        "f ?? ".repeat(n)
    )
}

/// `f?.next?.next…`, `f?.next.next…` (each `.` D-OPTIONAL-UNCHECKED) and
/// `f ?? f ?? …` at the parser's deepest, past it and at 10,000 check on
/// the 2 MiB test thread (opt_field, chain_member and coalesce recurse once
/// per link; optional_flow's walk once per node).
#[test]
fn rv31_long_chains_and_defaults_check_at_the_parsers_limit() {
    let shapes: [&dyn Fn(usize) -> String; 3] = [&opt_links, &dot_links, &defaults];
    for make in shapes {
        let n = deepest_accepted(make);
        assert!(n > 500, "{n}: {}", make(1));
        check_any(&make(n));
        check_any(&make(n + 50));
        check_any(&make(10000));
    }
}

/// A long place of `?.` links is flat and checks.
#[test]
fn rv31_a_long_chained_place_checks_clean() {
    let src = format!(
        "{NODE}proc p(f: Foe?) {{\n  f{}?.hp = 1\n}}\n",
        "?.next".repeat(4000)
    );
    assert_eq!(check_any(&src), 0);
}

// ---- sound: idioms over pool subscripts, effects, P6 -----------------------

/// Pool idioms that a `Kind?` subscript must not break.
#[test]
fn rv31_pool_idioms_stay_clean() {
    clean(
        "proc q(ps: pool Ball) {\n  g = ps[0]?.hp ?? 0\n}\nproc p(i: u8) {\n  g = bs.len\n  q(bs)\n  for b in bs {\n    if let t = b.target { t.hp = 1 }\n  }\n  if let b = bs[i] { b.hp = 1 }\n  if let b = bs[0], b.hp > 2 { g = 1 }\n  match bs[0] {\n    none => { }\n    b => { b.hp = 1 }\n  }\n  for j in 0..4 {\n    bs[j]?.hp = 1\n  }\n  let u = bs[0] ?? bs[1]\n}\ntest t \"x\" {\n  expect bs[0] != none\n  set bs[0]?.hp = 2\n  expect bs[0]?.hp == 2\n}\n",
    );
}

/// Writes through deeper chains and pool subscripts are effect writes.
#[test]
fn rv31_writes_through_chains_are_effect_writes() {
    assert_eq!(
        codes("fn f(b: Ball?) -> u8 {\n  b?.target?.next?.hp = 1\n  return 0\n}\n"),
        ["D-FN-IMPURE :2"]
    );
    assert_eq!(
        codes("fn f() -> u8 {\n  bs[0]?.hp = 1\n  return 0\n}\n"),
        ["D-FN-IMPURE :2"]
    );
}

/// A read through a two-link chain reads the far field.
#[test]
fn rv31_a_read_through_two_links_reads_the_far_field() {
    let src = format!("{DECLS}proc r(b: Ball?) {{\n  g = b?.target?.hp ?? 0\n}}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let r = checked.program.effects.callable("r").unwrap();
    let hp = ldh_check::Target::Field {
        owner: "Foe".into(),
        field: "hp".into(),
    };
    assert!(r.reads.contains(&hp), "{r:?}");
}

/// P6: the head of a whole right-hand side's `??` may be a proc, in an
/// actor too; nested inside it, or under a `??` that is not the whole
/// right-hand side, a proc is refused.
#[test]
fn rv31_procs_under_a_default_as_ruled() {
    clean(
        "actor Hero 8x8 {\n  t: Foe? = none\n  every frame {\n    let u = pick()?.next ?? t\n  }\n}\nproc pick() -> Foe? {\n  return none\n}\n",
    );
    let head = "proc pick() -> Foe? {\n  return none\n}\nproc other() -> u8 {\n  return 1\n}\n";
    for line in [
        "g = (pick()?.hp ?? 0) + 1",
        "g = pick()?.hp ?? other()",
        "if pick()?.hp ?? 0 == 3 { g = 1 }",
    ] {
        let got = codes(&format!("{head}proc p() {{\n  {line}\n}}\n"));
        assert_eq!(got, ["D-PROC-IN-EXPRESSION :8"], "{line}");
    }
}

/// D-NEVER-NONE's `??` fix inside a template hole edits the right bytes.
#[test]
fn rv31_the_default_fix_in_a_template_hole() {
    assert_eq!(
        fixed("proc p(c: Ball) {\n  text \"{c.hp ?? 0}\" at (0, 0)\n}\n"),
        "proc p(c: Ball) {\n  text \"{c.hp}\" at (0, 0)\n}\n"
    );
}
