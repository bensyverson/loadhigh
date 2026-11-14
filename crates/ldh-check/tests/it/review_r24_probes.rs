//! Independent review of 43d5326 (rulings ▸ Twenty-fourth and Twenty-fifth
//! rounds: Swift-style members, D-TYPE-MISMATCH, D-ANNOTATION-NEEDED,
//! D-BARE-MEMBER). A `probe_` test asserts the behavior the rulings require
//! and fails today where it found a defect; a `guard_` test pins behavior
//! found sound.

use ldh_diag::Diagnostic;

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<Diagnostic> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

fn codes(src: &str) -> Vec<String> {
    full(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = codes(src);
    assert!(got.is_empty(), "{src}\n{got:?}");
}

#[track_caller]
fn refused(src: &str) {
    assert!(!full(src).is_empty(), "accepted silently:\n{src}");
}

#[track_caller]
fn has(src: &str, code: &str) {
    let got = codes(src);
    assert!(
        got.iter().any(|c| c.starts_with(&format!("{code}:"))),
        "{src}\nwanted {code}, got {got:?}"
    );
}

/// The source with every fix applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = full(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

const DECLS: &str = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\nenum Mood { calm, angry }\nrecord Stats { hp: u8, atk: u8 }\n";

fn prog(body: &str) -> String {
    format!(
        "{DECLS}proc face(d: Dir) {{ }}\nproc step(n: u8) {{ }}\nfn turn(d: Dir) -> Dir {{\n  return d\n}}\nfn maybe() -> Dir? {{\n  return none\n}}\nproc f(a: Action, m: Mood, d: Dir, o: Dir?, flag: bool, k: u8, s: Stats) {{\n{body}\n}}\n"
    )
}

// ---- D-BARE-MEMBER on a binder (open question 37) --------------------------

/// Twenty-fifth round 1: "a bare name is always a name: in a pattern it
/// binds … So `let down = …` is an ordinary binding." Open question 37 only
/// meant to catch a match arm that would swallow every value; a `let` or
/// `if let` single-name pattern is irrefutable, so binding is its only
/// meaning. Today `let left = turn(d)` is D-BARE-MEMBER because the
/// initializer's type, Dir, has a member `left`, and the fix writes
/// `let .left = turn(d)`, a refutable pattern with no `else`.
#[test]
fn probe_let_binder_named_like_a_member_of_its_initializers_type_binds() {
    clean(&prog("  let left = turn(d)\n  face(left)"));
}

#[test]
fn probe_if_let_binder_named_like_a_member_binds() {
    clean(&prog("  if let up = maybe() { face(up) }"));
}

/// The fix D-BARE-MEMBER offers on a `let` binder must not change meaning:
/// if it fires at all, applying it must leave a clean program.
#[test]
fn probe_bare_member_fix_on_a_let_binder_rechecks_clean() {
    let src = prog("  let right = turn(d)\n  face(right)");
    let out = fixed(&src);
    let parse = ldh_syntax::check("t.ldh", &out);
    assert!(parse.errors().is_empty(), "{out}\n{:?}", parse.errors());
    clean(&out);
}

/// Guard: the case open question 37 is for still fires.
#[test]
fn guard_bare_member_in_a_match_arm_fires() {
    has(
        &prog("  match d {\n    up => step(1)\n    _ => step(2)\n  }"),
        "D-BARE-MEMBER",
    );
}

/// Guard: no action at a distance — a bare arm named like a member of an
/// unrelated enum binds, silently.
#[test]
fn guard_bare_arm_named_like_another_types_member_binds() {
    clean(&prog(
        "  match a {\n    .Fire => step(1)\n    calm => step(2)\n  }",
    ));
}

/// Guard: an actor field named like a member is a name, not a slip.
#[test]
fn guard_owner_field_named_like_a_member_is_a_name() {
    clean("actor A 8x8 {\n  left: Dir = .left\n  on press a {\n    let d: Dir = left\n  }\n}\n");
}

// ---- `.member` against a type with no members ------------------------------

/// 03 ▸ Inference rule 2: "A member the expected type lacks is
/// D-UNKNOWN-NAME". `u8` has no member `up`, yet `.up` there is typed
/// Unknown and nothing is reported (implicit.rs `implicit_member` returns
/// Unknown whenever `Members::of(want)` is None).
#[test]
fn probe_member_where_a_number_is_expected_is_refused() {
    refused(&prog("  let x: u8 = .up"));
    refused(&prog("  step(.up)"));
}

#[test]
fn probe_member_where_a_record_or_bool_is_expected_is_refused() {
    refused(&prog("  let t: Stats = .calm"));
    refused(&prog("  var b: bool = false\n  b = .angry"));
}

// ---- `.member` with no expected type, beyond a bare let initializer --------

/// 03 ▸ Inference rule 2: with no expected type, `.member` "is
/// D-ANNOTATION-NEEDED (rule 5)". Only `let x = .m` and `let x = .m(…)` are
/// caught; any wrapper makes it silently Unknown (expr.rs: `Expr::Member(_)
/// => Ty::Unknown`).
#[test]
fn probe_parenthesized_member_in_an_untyped_let_needs_an_annotation() {
    has(&prog("  let e = (.down)"), "D-ANNOTATION-NEEDED");
}

#[test]
fn probe_member_in_arithmetic_or_a_cast_is_not_silent() {
    refused(&prog("  let e = .down as u8"));
    refused(&prog("  let e: u8 = .down + 1"));
}

/// `0...n` is Swift's closed range; since 43d5326 it parses as `0 .. .n`, a
/// range to an implicit member with no expected type, and checks clean.
/// Before the commit it was a syntax error.
///
/// Adjusted (leaf uqoIRB, rulings ▸ Twenty-eighth round 5): `...` is now
/// refused by the parser, D-RANGE-SPELLING, so `refused`, which first asks
/// for a clean parse, cannot hold it; the syntax errors are read instead.
#[test]
fn probe_swift_closed_range_is_not_silently_a_range_to_a_member() {
    let parse = ldh_syntax::check("t.ldh", &prog("  for i in 0...k { step(i) }"));
    assert!(
        parse
            .errors()
            .iter()
            .any(|d| d.code.name() == "D-RANGE-SPELLING"),
        "{:?}",
        parse.errors()
    );
}

// ---- spellings the rulings allow (no false errors) -------------------------

#[test]
fn guard_members_in_every_typed_position_check_clean() {
    clean(&prog(
        "  let a1: Dir = .down\n  var a2: Dir = .up\n  a2 = .left\n  face(.right)\n  if d == .up { step(1) }\n  if .up != d { step(1) }\n  if o == .up { step(1) }\n  let a3: Dir? = .left\n  let a4: Action = .Fight(target: 3)\n  let a5: Action = Action.Heal(target: k)\n  let a6: Dir = Dir.up\n  let a7: Dir[2] = [.up, .down]\n  let a8 = a is .Fire\n  let a9 = a is Action.Run",
    ));
    clean("task t(d: Dir) {\n  wait until d == .left\n}\n");
}

#[test]
fn guard_members_in_defaults_constructions_and_spawns_check_clean() {
    clean(
        "record R { d: Dir = .up, m: u8 = 0 }\nactor A 8x8 {\n  facing: Dir = .down\n}\nscene S {\n  let r = R(d: .left)\n  spawn A(facing: .right)\n}\n",
    );
}

#[test]
fn guard_typed_if_expression_branches_check_clean() {
    clean(&prog("  let e: Dir = if flag { .up } else { .down }"));
}

#[test]
fn guard_nested_payload_patterns_check_clean() {
    clean(
        "union O { wrap(e: Mood), nothing }\nenum Mood { calm, angry }\nfn f(o: O) -> u8 {\n  match o {\n    .wrap(.calm) => { return 1 }\n    .wrap(m) => { return 2 }\n    .nothing => { return 3 }\n  }\n  return 0\n}\n",
    );
}

/// Guard: an enum member and a union variant sharing a name resolve by the
/// expected type alone.
#[test]
fn guard_shared_member_names_resolve_by_expected_type() {
    clean(
        "union U { up, Hit(n: u8) }\nenum Mood { up, down }\nproc face(d: Dir) { }\nproc mood(m: Mood) { }\nproc f() {\n  let u: U = .up\n  let m: Mood = .up\n  face(.up)\n  mood(.down)\n}\n",
    );
    has(
        "enum Mood { up, down }\nproc face(d: Dir) { }\nproc f() {\n  let m: Mood = .up\n  face(m)\n}\n",
        "D-TYPE-MISMATCH",
    );
}

// ---- a qualified pattern of another type -----------------------------------

/// A pattern `Mood.up` on a `Dir` subject names a member of the wrong type;
/// today it counts toward Dir's exhaustiveness (patterns.rs: coverage
/// compares only the last segment) and nothing is reported.
#[test]
fn probe_qualified_pattern_of_another_enum_is_refused() {
    refused(
        "enum Mood { up, down, left, right }\nfn f(d: Dir) -> u8 {\n  match d {\n    Mood.up => { return 1 }\n    Mood.down => { return 2 }\n    Mood.left => { return 3 }\n    Mood.right => { return 4 }\n  }\n  return 0\n}\n",
    );
}

// ---- D-TYPE-MISMATCH -------------------------------------------------------

#[test]
fn guard_implicit_conversions_are_not_mismatches() {
    clean(
        "actor E 8x8 {\n  hp: u8 = 0\n}\npool es: E[4]\nprotocol P { hp: u8 }\nactor Q: P 8x8 {\n  hp: u8 = 0\n}\nproc f(q: Q) {\n  var e: E? = none\n  let t: P? = q\n  let x: text = \"hi\"\n  let v: fx = 0.5\n  let n: i16 = -3\n}\n",
    );
}

#[test]
fn guard_tuples_rows_and_indexes_are_not_mismatches() {
    clean(
        "record Stats { hp: u8, atk: u8 }\ntable foes: Stats (hp, atk) {\n  SLIME: 12 5\n  BAT: 9 6\n}\nvar party: Stats[2] = [Stats(hp: 1, atk: 1), Stats(hp: 2, atk: 2)]\nactor A 8x8 {\n  on press a {\n    pos = (8, 16)\n    let p: v2 = (8, 16)\n    let s: Stats = foes.SLIME\n    let t: Stats = foes[1]\n    let i: party.Index = 1\n  }\n}\n",
    );
}

/// The `as` fix must re-parse and re-check clean. A proc may be called only
/// as a statement or a whole right-hand side (03 ▸ Callables), so
/// `ready() as u8` is D-PROC-IN-EXPRESSION.
///
/// Rewritten to the leaf (uqoIRB F4: "withhold the fix for a proc call or
/// an await"): the probe asked that the fixed program check clean, which no
/// edit in place can give, since the call must stay a whole right-hand side.
#[test]
fn probe_as_fix_on_a_proc_call_rechecks_clean() {
    let src = "proc ready() -> bool {\n  return true\n}\nproc f() {\n  let n: u8 = ready()\n}\n";
    has(src, "D-TYPE-MISMATCH");
    let out = fixed(src);
    assert_eq!(out, src, "the as fix is withheld on a proc call");
    has(&out, "D-TYPE-MISMATCH");
    assert!(
        !codes(&out)
            .iter()
            .any(|c| c.starts_with("D-PROC-IN-EXPRESSION"))
    );
}

/// Likewise `await` is only a whole right-hand side, so `(await t()) as u8`
/// does not parse.
#[test]
fn probe_as_fix_on_an_await_reparses() {
    let src = "task t() -> bool {\n  yield\n  return true\n}\nscene S {\n  var n: u8 = 0\n  n = await t()\n}\n";
    if !codes(src).iter().any(|c| c.starts_with("D-TYPE-MISMATCH")) {
        return; // no mismatch on an await: nothing to fix
    }
    let out = fixed(src);
    let parse = ldh_syntax::check("t.ldh", &out);
    assert!(parse.errors().is_empty(), "{out}\n{:?}", parse.errors());
}

// ---- D-ANNOTATION-NEEDED fix -----------------------------------------------

#[test]
fn guard_annotation_fix_rechecks_clean() {
    for body in [
        "  var e = .angry\n  e = .calm",
        "  let e = .Run\n  let b = e is .Run",
    ] {
        let src = prog(body);
        has(&src, "D-ANNOTATION-NEEDED");
        clean(&fixed(&src));
    }
    let src = "let D = .Back\n";
    has(src, "D-ANNOTATION-NEEDED");
    clean(&fixed(src));
}

// ---- `is` (open question 35) -----------------------------------------------

/// `x is .Nosuch` names a variant the subject's type lacks; 03 ▸ Inference
/// rule 2 makes that D-UNKNOWN-NAME, but expr.rs types `Expr::Is` by its
/// operand alone and never reads the variant (`IsExpr::qualifier`, added
/// for this, has no caller).
#[test]
fn probe_is_with_a_variant_the_type_lacks_is_refused() {
    refused(&prog("  let b = a is .Nosuch"));
    refused(&prog("  let b = a is Mood.calm"));
}

// ---- D-PATTERN-MISSING-PAYLOAD's text on a qualified pattern ----------------

/// The catalog now hard-codes the dot (`pattern .{variant} …`, remedy "fix
/// writes .{variant}(_)"), but for a qualified `Action.Heal` the fix writes
/// `Action.Heal(_)`: the message names a pattern that was not written and
/// the remedy describes another edit than the fix makes.
#[test]
fn probe_missing_payload_text_matches_a_qualified_pattern_and_its_fix() {
    let src = prog("  match a {\n    Action.Heal => step(1)\n    _ => step(2)\n  }");
    let d = full(&src)
        .into_iter()
        .find(|d| d.code.name() == "D-PATTERN-MISSING-PAYLOAD")
        .expect("D-PATTERN-MISSING-PAYLOAD");
    let replacement = d.fixes[0].replacement.clone();
    assert_eq!(replacement, "Action.Heal(_)");
    assert!(
        d.message.starts_with("pattern Action.Heal "),
        "{}",
        d.message
    );
    assert!(
        d.remedy.as_deref().unwrap_or("").contains(&replacement),
        "{:?}",
        d.remedy
    );
}

/// D-BARE-MEMBER also fires on a `for` binder named like a member of the
/// element type, the same class as the `let` probe above.
#[test]
fn probe_for_binder_named_like_a_member_binds() {
    clean(&prog(
        "  let ds: Dir[2] = [.up, .down]\n  for up in ds { face(up) }",
    ));
}

// ---- linearity -------------------------------------------------------------

/// Guard: a long array of members and many enums check in linear time
/// (a rough bound: 8x the input costs well under 64x the time).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_guard_many_members_check_linearly() {
    let make = |n: usize| {
        let mut s = String::new();
        for i in 0..n {
            s.push_str(&format!("enum E{i} {{ a, b, c }}\nproc q{i}(e: E{i}) {{ }}\nproc p{i}(e: E{i}) {{\n  let x: E{i} = .a\n  if e == .b {{ q{i}(.c) }}\n  match e {{\n    .a => {{ }}\n    .b => {{ }}\n    .c => {{ }}\n  }}\n}}\n"));
        }
        let items: Vec<&str> = std::iter::repeat_n(".up", n * 4).collect();
        s.push_str(&format!("let L: Dir[{}] = [{}]\n", n * 4, items.join(", ")));
        s
    };
    let time = |n: usize| {
        let src = make(n);
        let start = std::time::Instant::now();
        let got = codes(&src);
        assert!(got.is_empty(), "{got:?}");
        start.elapsed()
    };
    time(50);
    let small = time(200);
    let big = time(1600);
    assert!(big < small * 32, "200 units {small:?}, 1600 units {big:?}");
}
