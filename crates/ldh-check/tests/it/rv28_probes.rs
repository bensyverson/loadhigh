//! Probes from the independent review rv28 (leaf `r1lDNY`) of 162d54c
//! (the Forty-ninth and Fiftieth rounds' checker rulings), 6db629d (the
//! rv26 fixes) and f99faf7's checker files. Each asserts what the rulings
//! and the design state; the ones under a finding's heading were red, each
//! ignored with its finding until leaf `6NHnRu` fixed it (rv28_fixes.rs has
//! their siblings). The rest pin what was checked and found sound.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE :line:col message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic as `CODE :line`.
fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const BALL: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\n";

/// A table of two rows (lines 1 to 5).
const FOES: &str = "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1\n  B: 2\n}\n";

// ---- F1: the effects CFG does not read `kill self` as the end of the trail --

/// Rulings ▸ Forty-ninth round 8: a trail stops at its own `kill self` (04
/// §3), and 03 ▸ Optional references (Revision 76) says it "leaves as
/// `return` does". The flow walk reads it so; effects/cfg.rs does not
/// (`paths`, line 219, and `stmts`, line 57, know only `return`, `goto`,
/// `break` and `continue`), so a loop whose only wait-free path kills the
/// trail is D-LOOP-WITHOUT-WAIT, a false error on a natural state machine.
#[test]
fn a_loop_whose_wait_free_path_kills_self_needs_no_wait() {
    clean(
        "enum St { go, done }\nactor Hunter 8x8 {\n  st: St = .go\n  loop {\n    if st == .done {\n      kill\n    } else {\n      yield\n    }\n  }\n}\n",
    );
    clean("actor Hunter 8x8 {\n  hp: u8 = 1\n  loop {\n    hp -= 1\n    kill self\n  }\n}\n");
}

/// The same reading: a statement after the trail's own `kill self` never
/// runs, W-UNREACHABLE as after `return`.
#[test]
fn a_statement_after_kill_self_is_unreachable() {
    let got = codes("actor Hunter 8x8 {\n  hp: u8 = 1\n  kill self\n  hp = 2\n}\n");
    assert_eq!(got, ["W-UNREACHABLE :4"]);
}

/// The other paths stay judged: a path that neither kills nor waits.
#[test]
fn a_loop_with_a_path_that_neither_kills_nor_waits_is_still_refused() {
    assert_eq!(
        codes(
            "actor Hunter 8x8 {\n  hp: u8 = 1\n  loop {\n    if hp == 0 { kill self }\n    hp -= 1\n  }\n}\n"
        ),
        ["D-LOOP-WITHOUT-WAIT :3"]
    );
}

// ---- F2: an exhaustive match on a row is not total for the flow walk --------

/// Rulings ▸ Forty-ninth round 19: a match on a row is exhaustive over the
/// rows, as an enum's. optional_stmts.rs ▸ match_stmt (line 187) counts
/// only a union or an enum as total, so a row match whose every arm leaves
/// still falls through: a false D-OPTIONAL-UNCHECKED after it and a false
/// D-ELSE-MUST-LEAVE on a guard's `else` that ends in it.
#[test]
fn an_exhaustive_row_match_whose_arms_all_leave_leaves() {
    clean(&format!(
        "{FOES}{BALL}proc t(b: Ball?, r: foes.Row) {{\n  guard let b else {{\n    match r {{\n      .A => {{ return }}\n      .B => {{ return }}\n    }}\n  }}\n  b.vx = 1\n}}\n"
    ));
    clean(&format!(
        "{FOES}{BALL}proc t(b: Ball?, r: foes.Row) {{\n  guard let c = b else {{\n    match r {{\n      .A => {{ return }}\n      .B => {{ return }}\n    }}\n  }}\n  c.vx = 1\n}}\n"
    ));
}

/// The enum form, which is right today.
#[test]
fn an_exhaustive_enum_match_whose_arms_all_leave_leaves() {
    clean(&format!(
        "enum Mood {{ calm, mad }}\n{BALL}proc t(b: Ball?, m: Mood) {{\n  guard let c = b else {{\n    match m {{\n      .calm => {{ return }}\n      .mad => {{ return }}\n    }}\n  }}\n  c.vx = 1\n}}\n"
    ));
}

// ---- F3: a `finally` is walked from the branches' normal ends only ----------

/// 6db629d moved D-ELSE-MUST-LEAVE into the flow walk, which judges an
/// `else` only where a path enters it. optional_stmts.rs ▸ branches (lines
/// 414 to 429) walks a `finally` from the join of the branches' normal
/// ends, None when every branch leaves, though the `finally` runs on every
/// way out (04 §3): an `else` there that does not leave is no longer
/// refused (else_leaves.rs refused it).
#[test]
fn an_else_in_a_finally_after_branches_that_leave_is_judged() {
    let got = codes(&format!(
        "{BALL}var flag: bool = false\ntask t(b: Ball?) {{\n  race {{\n    return\n  }} with {{\n    return\n  }} finally {{\n    guard let c = b else {{ flag = true }}\n    c.vx = 1\n  }}\n  wait 1\n}}\n"
    ));
    assert!(
        got.contains(&"D-ELSE-MUST-LEAVE :11".to_owned()),
        "{got:#?}"
    );
}

/// The same cause: on the path that left by `return`, `b` is none and the
/// `finally` still runs, so its access is unchecked.
#[test]
fn a_finally_is_walked_from_every_way_out_of_the_race() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball?) {{\n  race {{\n    if b == none {{ return }}\n    wait 1\n  }} with {{\n    if b == none {{ return }}\n    wait 2\n  }} finally {{\n    b.vx = 1\n  }}\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :12"]
    );
}

// ---- F4: a named constant is not a constant to the zero and count rules ------

/// Rulings ▸ Fiftieth round 8 and 9: a division or remainder by a constant
/// zero, and a constant shift count at or past the width, are compile
/// errors; a top-level `let` is a compile-time constant (03 ▸ Inference).
/// constant_ops.rs reads only a type the checker folded (`Ty::IntLit`),
/// and a `let`'s name types as its declared type, so each passes clean.
#[test]
fn a_named_constant_zero_divisor_or_wide_count_is_refused() {
    let first = |src: &str| codes(src).first().cloned().unwrap_or_default();
    assert_eq!(
        first("let Z = 0\nproc p(w: u8) {\n  let a: u8 = w / Z\n}\n"),
        "D-DIVIDE-BY-ZERO :3"
    );
    assert_eq!(
        first("let Z: u8 = 0\nproc p(w: u8) {\n  var x: u8 = w\n  x %= Z\n}\n"),
        "D-DIVIDE-BY-ZERO :4"
    );
    assert_eq!(
        first("let SH: u8 = 8\nproc p(w: u8) {\n  let a: u8 = w << SH\n}\n"),
        "D-LITERAL-RANGE :3"
    );
    assert_eq!(
        first("let Z = 0\nscene Main {\n  wait Z\n  yield\n}\n"),
        "D-WAIT-ZERO :3"
    );
}

// ---- F5: a fixed-point shift's raw width is not checked ---------------------

/// 04 §6 ▸ Shifts: the width is `fx` 16 and `px` 24 raw bits, and a
/// constant count at or past it is a compile error. constant_ops.rs ▸
/// checked_shift and compound_constant check only a `Ty::Int` left side.
#[test]
fn a_constant_shift_past_a_fixed_point_width_is_refused() {
    assert_eq!(
        codes("proc p(f: fx, x: px) {\n  let a: fx = f << 16\n  let b: px = x >> 24\n}\n"),
        ["D-LITERAL-RANGE :2", "D-LITERAL-RANGE :3"]
    );
}

// ---- F6: a cycle through a table cell ---------------------------------------

/// A table's cells are compile-time values too, so `let A = foes.X.hp`
/// with the cell `X: A` reads itself. const_cycles.rs ▸ decls follows only
/// `let`s and `fn`s.
#[test]
fn a_constant_cycle_through_a_table_cell_is_refused() {
    let got = codes(
        "record Foe { hp: u8 }\nlet A: u8 = foes.X.hp\ntable foes: Foe (hp) {\n  X: A\n}\nscene Main {\n  yield\n}\n",
    );
    assert_eq!(got, ["D-RECURSION :2"]);
}

// ---- F7: a literal shifted by a negative literal ----------------------------

/// A negative constant count is D-LITERAL-RANGE (08), but on two literals
/// constant_ops.rs ▸ checked_shift requires `n >= 0` for the 64-bit case
/// and shift_count a typed left side, so `1 << -1` is typed nothing and
/// assigned anywhere silently.
#[test]
fn a_literal_shifted_by_a_negative_literal_is_refused() {
    let got = codes("proc p() {\n  let a: u8 = 1 << -1\n}\n");
    assert_eq!(got, ["D-LITERAL-RANGE :2"]);
}

// ---- F8: a none arm on a value that has no none ------------------------------

/// Rulings ▸ Forty-ninth round 23 and 25: a `none =>` arm on a value known
/// to exist is D-NEVER-NONE, and a value of a type with no none (`if let x
/// = 5`) is refused too. An enum or a row never is none; the arm is clean.
#[test]
fn a_none_arm_on_an_enum_or_a_row_is_never_none() {
    let got = codes(
        "enum Mood { calm, mad }\nproc q(m: Mood) {\n  match m {\n    none => { }\n    _ => { }\n  }\n}\n",
    );
    assert_eq!(got, ["D-NEVER-NONE :4"]);
    let got = codes(&format!(
        "{FOES}proc q(r: foes.Row) {{\n  match r {{\n    none => {{ }}\n    _ => {{ }}\n  }}\n}}\n"
    ));
    assert_eq!(got, ["D-NEVER-NONE :8"]);
}

// ---- F9: the row-literal remedy rewrites the comparison ---------------------

/// literal_compared.rs writes `compare with a row name: r == foes.A`
/// whatever the operator, so `r != 1` and `r < 2` are told to write `==`,
/// which changes what the test means (08 ▸ style: a remedy must not).
/// (Fix leaf `6NHnRu`: this asserted `r != foes.A`, the first row, which
/// the old remedy named whatever the literal; a row's number is its place
/// from 0 (`r as u8 == 1` compares it, 03 ▸ Arrays), so 1 numbers `B`.)
#[test]
fn the_row_literal_remedy_keeps_the_operator() {
    let got = all(&format!(
        "{FOES}proc q(r: foes.Row) {{\n  if r != 1 {{ }}\n}}\n"
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].ends_with("r != foes.B"), "{got:#?}");
}

// ---- F10: a Dir? loses its narrowing at a wait -------------------------------

/// Rulings ▸ Forty-ninth round 9: a wait ends the narrowing of a killable
/// kind only; nothing kills a `Dir?`, the one optional value. optional_
/// waits.rs ▸ outlives_waits answers false for every type but a kind or a
/// protocol, so after a wait the recheck is no longer D-NEVER-NONE, as it
/// is with no wait and as it is for a Ball nothing kills.
#[test]
fn a_wait_keeps_the_narrowing_of_a_dir_optional() {
    assert_eq!(
        codes("task t(d: Dir?) {\n  guard let d else { return }\n  wait 1\n  if let d { }\n}\n"),
        ["D-NEVER-NONE :4"]
    );
}

#[test]
fn a_dir_optional_rechecked_with_no_wait_is_never_none() {
    assert_eq!(
        codes("task t(d: Dir?) {\n  guard let d else { return }\n  if let d { }\n  wait 1\n}\n"),
        ["D-NEVER-NONE :3"]
    );
}

// ---- F11: a step and a typed write: the example does not check ---------------

/// The D-ANNOTATION-NEEDED example `var k: T = 0` must check once written
/// (08 ▸ style). With a typed write beside a step, literal_locals.rs ▸
/// untyped_local (line 208) leaves the steps untyped, the walk's step is
/// taken as the widening write, and the example names its `i16`, which
/// `k = w` (a u16) then narrows into; through `&k` a second error follows.
///
/// Since the hard line (rulings ▸ Fifty-second round 1) the step keeps the
/// local's type, so only the typed write (or `&k`) promotes it, and the one
/// diagnostic is W-WIDENED-LOCAL, whose example must check once written.
#[test]
fn the_widening_example_after_a_step_and_a_typed_write_checks() {
    let src = "proc p(w: u16) {\n  var k = 0\n  k = k - 1\n  k = w\n}\n";
    let got = checked(src);
    // The step reads `k` before the typed write promotes it, which the
    // elaborator refuses (part 12 Revision 14) and the checker since the
    // cut-over (leaf kVipam); the warning's example still checks.
    assert_eq!(codes(src), ["W-WIDENED-LOCAL :2", "D-ANNOTATION-NEEDED :2"]);
    let remedy = got[0].remedy.clone().unwrap_or_default();
    let example = remedy
        .strip_prefix("write the type: ")
        .and_then(|r| r.strip_suffix(" (ldh fix writes it)"))
        .unwrap_or(&remedy);
    let fixed = src.replace("var k = 0", example);
    clean(&fixed);
    let inout = "proc twice(inout x: u16) {\n  x = 300\n}\nproc p() {\n  var k = 0\n  k = k - 1\n  twice(&k)\n}\n";
    assert_eq!(
        codes(inout),
        ["W-WIDENED-LOCAL :5", "D-ANNOTATION-NEEDED :5"]
    );
}

// ---- sound: W-WIDENED-LOCAL ---------------------------------------------------

#[test]
fn each_widened_local_warns_once_at_its_own_declaration() {
    // Sibling scopes, one branch, a loop, an actor body and a handler.
    assert_eq!(
        codes(
            "var flag: bool = false\nproc p(w: u16, l: u32) {\n  if flag {\n    var c = 0\n    c = w\n  } else {\n    var c = 0\n    c = l\n  }\n}\n"
        ),
        ["W-WIDENED-LOCAL :4", "W-WIDENED-LOCAL :7"]
    );
    // A typed write in a loop: a step (`k = k - 1`) widened nothing since
    // the hard line (rulings ▸ Fifty-second round 1), so it draws no warning.
    assert_eq!(
        codes("task t(w: u16) {\n  var k = 0\n  loop {\n    k = w\n    wait 1\n  }\n}\n"),
        ["W-WIDENED-LOCAL :2"]
    );
    assert_eq!(
        codes("task t() {\n  var k = 0\n  loop {\n    k = k - 1\n    wait 1\n  }\n}\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        codes(
            "actor A 8x8 {\n  hp: u16 = 0\n  var c = 0\n  c = hp\n  on hit A as o {\n    var d = 0\n    d = hp\n  }\n  yield\n}\n"
        ),
        ["W-WIDENED-LOCAL :3", "W-WIDENED-LOCAL :6"]
    );
}

/// The error in one proc does not swallow the warning in its sibling, and
/// the warning names the last type and its cause.
#[test]
fn an_error_and_a_warning_on_same_named_locals_stay_apart() {
    assert_eq!(
        codes(
            "proc a(w: u16, l: u32) {\n  var c = 0\n  c = w\n  let n: u16 = c\n  c = l\n}\nproc b(w: u16) {\n  var c = 0\n  c = w\n}\n"
        ),
        ["D-ANNOTATION-NEEDED :2", "W-WIDENED-LOCAL :8"]
    );
    let got = all("proc p(w: u16, s: i8) {\n  var c = 0\n  c = w\n  c = s\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("c is inferred as i32") && got[0].contains("c = s at :4"),
        "{got:#?}"
    );
    clean("proc p(w: u16, s: i8) {\n  var c: i32 = 0\n  c = w\n  c = s\n}\n");
    let got = all("proc neg(inout x: i8) {\n  x = -1\n}\nproc p() {\n  var c = 0\n  neg(&c)\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("passing &c to neg at :6"), "{got:#?}");
}

// ---- sound: what makes a kind killable ------------------------------------------

/// `kill self` and a bare `kill` in the kind's own body or handler, and a
/// pool `for` that kills, each make the kind killable, so a wait ends its
/// narrowing.
#[test]
fn every_spelling_of_a_kill_makes_the_kind_killable() {
    let after = "task t(b: Ball?) {\n  if b == none { return }\n  wait 1\n  b.vx = 1\n}\n";
    for (decl, line) in [
        (
            "actor Ball 8x8 {\n  vx: i8 = 0\n  wait 5\n  kill self\n}\n",
            9,
        ),
        (
            "actor Ball 8x8 {\n  vx: i8 = 0\n  on hit Ball as o { kill }\n  yield\n}\n",
            9,
        ),
        (
            "actor Ball 8x8 {\n  vx: i8 = 0\n}\npool balls: Ball[4]\nproc clear() {\n  for b in balls { kill b }\n}\n",
            11,
        ),
    ] {
        let src = format!("{decl}{after}");
        assert_eq!(
            codes(&src),
            [format!("D-OPTIONAL-UNCHECKED :{line}")],
            "{src}"
        );
    }
}

#[test]
fn a_parenthesized_kill_self_leaves() {
    clean(&format!(
        "{BALL}actor Hunter 8x8 {{\n  let s = spawn Ball(pos: (0, 0))\n  guard let s else {{ kill (self) }}\n  s.vx = 1\n  yield\n}}\n"
    ));
}

// ---- sound: constants ----------------------------------------------------------

#[test]
fn constant_zero_divisors_and_counts_in_every_written_form_are_refused() {
    assert_eq!(
        codes(
            "proc p(n: u8) {\n  var x: u8 = n\n  x %= 0x0\n  x /= (1 - 1)\n  x <<= -1\n  x >>= 0x10\n}\n"
        ),
        [
            "D-DIVIDE-BY-ZERO :3",
            "D-DIVIDE-BY-ZERO :4",
            "D-LITERAL-RANGE :5",
            "D-LITERAL-RANGE :6"
        ]
    );
    assert_eq!(
        codes("let Q: u8 = 10 / 0\nlet R: u8 = 10 % (3 - 3)\nscene Main {\n  yield\n}\n"),
        ["D-DIVIDE-BY-ZERO :1", "D-DIVIDE-BY-ZERO :2"]
    );
}

/// One report per cycle, at its first `let`; a `let` that only reads a
/// cycle, a local or parameter named like a constant, and a `fn` that
/// recurses alone are not constant cycles; the cycle's uses add nothing.
#[test]
fn constant_cycles_are_reported_once_each_and_only_where_they_are() {
    let main = "scene Main {\n  yield\n}\n";
    assert_eq!(
        codes(&format!("let A: u8 = A + 1\n{main}")),
        ["D-RECURSION :1"]
    );
    assert_eq!(
        codes(&format!(
            "let A: u8 = B\nlet B: u8 = C\nlet C: u8 = D\nlet D: u8 = A\nlet E: u8 = A\n{main}"
        )),
        ["D-RECURSION :1"]
    );
    assert_eq!(
        codes(&format!(
            "let A: u8 = B\nlet B: u8 = A\nlet C: u8 = D\nlet D: u8 = C\n{main}"
        )),
        ["D-RECURSION :1", "D-RECURSION :3"]
    );
    assert_eq!(
        codes(&format!(
            "let A: u8 = B\nlet B: u8 = A\nproc p() {{\n  let x: u8 = 10 / A\n  let y: u8[4] = [0, 0, 0, 0]\n  let z: u8 = y[B]\n}}\n{main}"
        )),
        ["D-RECURSION :1"]
    );
    clean(&format!(
        "let A: u8 = f()\nfn f() -> u8 {{\n  let A: u8 = 3\n  return A\n}}\nlet B: u8 = g(2)\nfn g(B: u8) -> u8 {{\n  return B\n}}\n{main}"
    ));
    assert_eq!(
        codes(&format!(
            "fn f(n: u8) -> u8 {{\n  return f(n)\n}}\nlet A: u8 = f(1)\n{main}"
        )),
        ["D-RECURSION :1"]
    );
}

// ---- sound: vectors with scalars -------------------------------------------------

/// A typed integer scalar scales a vector through its cast since the hard
/// line (rulings ▸ Fifty-second round 3): `v * n` is written `v * (n as px)`.
#[test]
fn vectors_scaled_by_each_scalar_row_check() {
    clean(
        "proc p(v: v2, e: vel2, f: fx, x: px, n: u8, d: Dir) {\n  var a: v2 = v * 2\n  a = 2 * v\n  a = v / 2\n  a = v * -1\n  a = v * 0x10\n  var b: vel2 = e * 0.5\n  b = e * f\n  a = e * x\n  a = v * (n as px)\n  a += d * 2\n  a = d * f\n}\n",
    );
    assert_eq!(
        all("proc p(v: v2, w: u16) {\n  var a: v2 = w * v\n}\n"),
        [
            // The hard line's wording (rulings ▸ Fifty-second round 3).
            "D-MIXED-TYPES :2:15 w * v mixes u16 w with v2 v; two numbers that meet are one type | write (w as px) * v (interpreter-checked)"
        ]
    );
}

// ---- sound: rows -----------------------------------------------------------------

#[test]
fn a_dotted_row_checks_as_an_argument_a_return_and_a_field() {
    clean(&format!(
        "{FOES}proc q(r: foes.Row) {{ }}\nfn f() -> foes.Row {{\n  return .B\n}}\nactor H 8x8 {{\n  r: foes.Row = .A\n  q(.A)\n  r = .B\n  yield\n}}\n"
    ));
}

/// A field of a row is in ROM through every place that holds one: an
/// `inout` argument, a compound assignment, a global, an owner field (bare
/// or through `self`) and the row's name.
#[test]
fn every_write_through_a_row_is_a_rom_write() {
    assert_eq!(
        codes(&format!(
            "{FOES}proc bump(inout x: u8) {{\n  x = 3\n}}\nproc q(r: foes.Row) {{\n  bump(&r.hp)\n  var s = foes.A\n  bump(&s.hp)\n  s.hp += 1\n}}\n"
        )),
        ["D-ROM-WRITE :10", "D-ROM-WRITE :12", "D-ROM-WRITE :13"]
    );
    assert_eq!(
        codes(&format!(
            "{FOES}var cur: foes.Row = .A\nactor H 8x8 {{\n  r: foes.Row = .A\n  r.hp = 3\n  self.r.hp = 4\n  cur.hp = 5\n  foes.A.hp = 6\n  yield\n}}\n"
        )),
        [
            "D-ROM-WRITE :9",
            "D-ROM-WRITE :10",
            "D-ROM-WRITE :11",
            "D-ROM-WRITE :12"
        ]
    );
}

#[test]
fn a_row_match_is_judged_in_a_race_branch_a_global_and_a_pair_binder() {
    assert_eq!(
        codes(&format!(
            "{FOES}var cur: foes.Row = .A\ntask t() {{\n  race {{\n    match cur {{\n      .A => {{ wait 1 }}\n    }}\n  }} with {{\n    wait 2\n  }}\n  for (k, s) in foes {{\n    match k {{\n      foes.B => {{ }}\n    }}\n  }}\n}}\n"
        )),
        ["D-MATCH-NOT-EXHAUSTIVE :9", "D-MATCH-NOT-EXHAUSTIVE :16"]
    );
}

#[test]
fn a_row_beside_any_spelling_of_an_integer_literal_is_refused_once() {
    assert_eq!(
        codes(&format!(
            "{FOES}proc q(r: foes.Row) {{\n  if r == (1) {{ }}\n  if r == -1 {{ }}\n  if r < 2 {{ }}\n}}\n"
        )),
        [
            "D-TYPE-MISMATCH :7",
            "D-TYPE-MISMATCH :8",
            "D-TYPE-MISMATCH :9"
        ]
    );
}

// ---- sound: let clauses of optional values -----------------------------------------

/// Rulings ▸ Forty-ninth round 25 refuses a `let` clause of a value with no
/// none; a ring's results are optional and stay legal. (Leaf `FmVzKb`: a
/// pop inside a clause is D-PROC-IN-EXPRESSION, as a proc call there is,
/// question 415; this bound each pop to a local first, which rulings ▸
/// Seventy-third round 7 refuses, so the clauses take `top`, which writes
/// nothing.)
#[test]
fn a_let_clause_of_a_ring_result_is_legal() {
    clean(
        "proc w(inout h: ring<u8, 4>) {\n  if let t = h.top() {\n    h.push(t)\n  }\n  guard let u = h.top() else { return }\n  h.push(u)\n}\n",
    );
}
