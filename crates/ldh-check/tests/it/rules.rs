//! One or more small programs per resolution and typing rule: each gives
//! its code at its position, and a near miss gives nothing.

fn diags(src: &str) -> Vec<(String, u32, u32)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.primary.col))
        .collect()
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, col: u32) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, k)| c == code && *l == line && *k == col),
        "want {code} at {line}:{col}, got {got:?}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:?}");
}

#[test]
fn an_undeclared_name_is_unknown() {
    expect(
        "var hp: u8 = 1\nproc f() {\n  hq = 2\n}\n",
        "D-UNKNOWN-NAME",
        3,
        3,
    );
    expect(
        "var hp: u8 = 1\nfn f() -> u8 {\n  return hq + 1\n}\n",
        "D-UNKNOWN-NAME",
        3,
        10,
    );
    clean("var hp: u8 = 1\nproc f() {\n  hp = 2\n}\n");
}

#[test]
fn locals_are_block_scoped() {
    expect(
        "proc f() {\n  if true { let k: u8 = 1 }\n  let j: u8 = k\n}\n",
        "D-UNKNOWN-NAME",
        3,
        15,
    );
}

#[test]
fn an_undeclared_type_is_unknown() {
    expect("var hp: Stat = 1\n", "D-UNKNOWN-NAME", 1, 9);
}

#[test]
fn a_wider_value_into_a_narrower_variable_is_narrowing() {
    // A u8 difference is a u8 (the hard line, rulings ▸ Fifty-second round
    // 1), so the wider value is a u16 one.
    expect(
        "var hp: u8 = 30\nproc f(d: u16) {\n  hp = (hp as u16) - d\n}\n",
        "D-NARROWING",
        3,
        3,
    );
    expect(
        "var a: u16 = 1\nvar b: u8 = 1\nproc f() {\n  b = a\n}\n",
        "D-NARROWING",
        4,
        3,
    );
    clean("var hp: u8 = 30\nproc f(d: u8) {\n  hp = hp - d\n  hp -= d\n}\n");
    clean("var hp: u8 = 30\nproc f(d: u16) {\n  hp = ((hp as u16) - d) as u8\n}\n");
    clean("var a: u16 = 1\nvar b: u8 = 1\nproc f() {\n  a = b\n}\n");
}

#[test]
fn a_literal_out_of_range_for_its_context_is_refused() {
    expect("var a: i8 = 200\n", "D-LITERAL-RANGE", 1, 13);
    expect(
        "proc f() {\n  var v: fx = 144\n}\n",
        "D-LITERAL-RANGE",
        2,
        15,
    );
    clean("var a: i8 = -128\nvar b: u8 = 255\n");
}

#[test]
fn an_inexact_fixed_literal_warns() {
    expect("var g: fx = 0.05\n", "W-INEXACT-LITERAL", 1, 13);
    clean("var g: fx = 0.25\nvar h: fx = 0.05078125\n");
}

/// The hard line (rulings ▸ Fifty-second round 3): an integer with `fx`
/// needs its cast at every width, the `i8` that fits `fx` exactly too.
#[test]
fn an_integer_with_fx_is_mixed() {
    expect(
        "var a: u8 = 1\nvar v: fx = 1.5\nproc f() {\n  v = a * v\n}\n",
        "D-MIXED-TYPES",
        4,
        7,
    );
    expect(
        "var a: i8 = 1\nvar v: fx = 1.5\nproc f() {\n  v = a * v\n}\n",
        "D-MIXED-TYPES",
        4,
        7,
    );
    clean("var a: i8 = 1\nvar v: fx = 1.5\nproc f() {\n  v = (a as fx) * v\n}\n");
}

#[test]
fn an_optional_value_type_is_refused() {
    expect("var a: u8? = none\n", "D-OPTIONAL-VALUE", 1, 8);
    clean("enum E { a }\nactor K 8x8 {\n  x: u8 = 0\n}\nvar d: Dir? = none\nvar k: K? = none\n");
}

#[test]
fn assigning_a_let_is_refused() {
    expect(
        "proc f() {\n  let x: u8 = 1\n  x = 2\n}\n",
        "D-LET-REASSIGNED",
        3,
        3,
    );
    expect(
        "record S { hp: u8 = 1 }\nproc f() {\n  let s = S()\n  s.hp = 2\n}\n",
        "D-LET-REASSIGNED",
        4,
        3,
    );
    expect(
        "let MAX: u8 = 3\nproc f() {\n  MAX = 4\n}\n",
        "D-LET-REASSIGNED",
        3,
        3,
    );
    clean("proc f() {\n  var x: u8 = 1\n  x = 2\n}\n");
}

#[test]
fn a_write_to_a_read_only_parameter_is_refused() {
    expect(
        "record S { hp: u8 = 1 }\nproc f(s: S) {\n  s.hp = 2\n}\n",
        "D-PARAM-READONLY",
        3,
        3,
    );
    clean("record S { hp: u8 = 1 }\nproc f(inout s: S) {\n  s.hp = 2\n}\n");
}

#[test]
fn a_task_takes_no_inout() {
    expect(
        "record S { hp: u8 = 1 }\ntask t(inout s: S) {\n  wait 1\n}\n",
        "D-INOUT-IN-TASK",
        2,
        8,
    );
}

#[test]
fn a_local_may_not_shadow_a_field_or_a_builtin() {
    expect(
        "actor K 8x8 {\n  cpu: bool = false\n  every frame {\n    let cpu = true\n  }\n}\n",
        "D-SHADOWS-FIELD",
        4,
        9,
    );
    expect(
        "proc f() {\n  let ticks: u8 = 0\n}\n",
        "D-SHADOWS-BUILTIN",
        2,
        7,
    );
}

#[test]
fn a_conformer_declares_every_protocol_field() {
    expect(
        "protocol P { cell: u8 }\nactor K: P 8x8 {\n  hp: u8 = 0\n}\n",
        "D-PROTOCOL-FIELD-MISSING",
        2,
        7,
    );
    clean("protocol P { cell: u8 }\nactor K: P 8x8 {\n  cell: u8 = 0\n}\n");
}

#[test]
fn a_let_protocol_field_is_read_only_through_the_protocol() {
    expect(
        "protocol T { let name: text, mood: u8 }\nproc f(t: T) {\n  t.name = \"x\"\n}\n",
        "D-PROTOCOL-FIELD-READONLY",
        3,
        3,
    );
    clean("protocol T { let name: text, mood: u8 }\nproc f(t: T) {\n  t.mood = 1\n}\n");
}

#[test]
fn a_match_names_every_variant() {
    expect(
        "union A { Hit(d: u8), Miss, Dodge }\nfn f(a: A) -> u8 {\n  match a {\n    .Hit(_) => { return 1 }\n  }\n  return 0\n}\n",
        "D-MATCH-NOT-EXHAUSTIVE",
        3,
        3,
    );
    clean(
        "union A { Hit(d: u8), Miss }\nfn f(a: A) -> u8 {\n  match a {\n    .Hit(d) => { return d }\n    .Miss => { return 0 }\n  }\n  return 0\n}\n",
    );
    clean(
        "enum E { a, b }\nfn f(e: E) -> u8 {\n  match e {\n    .a => { return 1 }\n    _ => { return 0 }\n  }\n  return 0\n}\n",
    );
}

#[test]
fn a_bare_payload_variant_matches_nothing() {
    expect(
        "union A { Hit(d: u8), Miss }\nfn f(a: A) -> u8 {\n  match a {\n    .Hit => { return 1 }\n    .Miss => { return 0 }\n  }\n  return 0\n}\n",
        "D-PATTERN-MISSING-PAYLOAD",
        4,
        5,
    );
    // The slip reports once: the arm still counts toward exhaustiveness.
    let got = diags(
        "union A { Hit(d: u8), Miss }\nfn f(a: A) -> u8 {\n  match a {\n    .Hit => { return 1 }\n    .Miss => { return 0 }\n  }\n  return 0\n}\n",
    );
    assert_eq!(got.len(), 1, "{got:?}");
    // Changed by rulings ▸ Twenty-fifth round 1: a bare name in a pattern
    // always binds, so this was D-PATTERN-MISSING-PAYLOAD under 03's
    // withdrawn rule (a single name resolved to a variant first) and is
    // now a binding named door.
    clean("union A { door(d: u8), Miss }\nproc f() {\n  let door = 3\n}\n");
}

#[test]
fn a_table_is_rom() {
    expect(
        "record S { hp: u8 = 0 }\ntable kinds: S (hp) {\n  SLIME: 12\n}\nproc f() {\n  kinds.SLIME.hp = 3\n}\n",
        "D-ROM-WRITE",
        6,
        3,
    );
}

#[test]
fn a_pooled_kind_has_no_single_slot() {
    expect(
        "actor P 8x8 {\n  hp: u8 = 0\n}\npool ps: P[2]\nscene S {\n  let h = P.hp\n}\n",
        "D-NOT-SINGLE-KIND",
        6,
        11,
    );
}

#[test]
fn a_single_kind_is_read_only_under_a_spawn_or_an_alive_guard() {
    let thief = "actor T 8x8 {\n  hp: u8 = 0\n}\n";
    expect(
        &format!(
            "{thief}actor G 8x8 {{\n  every frame {{\n    if T.hp == 0 {{ flip = true }}\n  }}\n}}\n"
        ),
        "D-SINGLE-KIND-UNGUARDED",
        6,
        8,
    );
    clean(&format!(
        "{thief}actor G 8x8 {{\n  every frame {{\n    if T.alive {{\n      if T.hp == 0 {{ flip = true }}\n    }}\n  }}\n}}\n"
    ));
    clean(&format!(
        "{thief}scene S {{\n  spawn T()\n  let h = T.hp\n}}\n"
    ));
}

#[test]
fn an_actor_argument_written_by_the_callee_may_not_overlap_another() {
    let src = "record B { g: bool = true }\nproc animate(h: H, b: B) {\n  h.flip = b.g\n}\nactor H 8x8 {\n  body: B = B()\n  every frame {\n    animate(self, self.body)\n  }\n}\n";
    expect(src, "D-EXCLUSIVITY", 8, 5);
    clean(
        "record B { g: bool = true }\nproc show(h: H, b: B) {\n  let x = b.g\n}\nactor H 8x8 {\n  body: B = B()\n  every frame {\n    show(self, self.body)\n  }\n}\n",
    );
    only(
        &format!("{TWO_INOUT}proc f(i: u8, j: u8) {{\n  two(&xs[i], &xs[j])\n}}\n"),
        "D-EXCLUSIVITY",
        7,
        3,
    );
}

/// A callee with two `inout` records, and an array of them.
const TWO_INOUT: &str = "record B { g: u8 = 0 }\nproc two(inout a: B, inout b: B) {\n  a.g = 1\n}\nvar xs: B[4] = [B(), B(), B(), B()]\n";

/// The program gives exactly one diagnostic: `code` at `line:col`.
#[track_caller]
fn only(src: &str, code: &str, line: u32, col: u32) {
    let got = diags(src);
    assert_eq!(
        got,
        [(code.to_owned(), line, col)],
        "want only {code} at {line}:{col}"
    );
}

#[test]
fn constant_indices_overlap_only_when_equal() {
    clean(&format!(
        "{TWO_INOUT}proc f() {{\n  two(&xs[0], &xs[3])\n}}\n"
    ));
    only(
        &format!("{TWO_INOUT}proc f() {{\n  two(&xs[1], &xs[1])\n}}\n"),
        "D-EXCLUSIVITY",
        7,
        3,
    );
    only(
        &format!("{TWO_INOUT}proc f(i: u8) {{\n  two(&xs[0], &xs[i])\n}}\n"),
        "D-EXCLUSIVITY",
        7,
        3,
    );
}

#[test]
fn a_while_or_an_if_value_guards_only_its_own_body() {
    let thief = "actor T 8x8 {\n  hp: u8 = 0\n}\n";
    clean(&format!(
        "{thief}proc f() {{\n  while T.alive && T.hp > 0 max 4 {{\n    T.hp -= 1\n  }}\n}}\n"
    ));
    expect(
        &format!("{thief}task f() {{\n  while T.alive {{ yield }}\n  let h = T.hp\n}}\n"),
        "D-SINGLE-KIND-UNGUARDED",
        6,
        11,
    );
    expect(
        &format!("{thief}proc f() {{\n  let h = if T.alive {{ 0 }} else {{ T.hp }}\n}}\n"),
        "D-SINGLE-KIND-UNGUARDED",
        5,
        35,
    );
}

#[test]
fn a_narrowed_sub_pattern_covers_nothing() {
    let unions = "union In { Fire, Ice }\nunion Out { Wrap(i: In), Nothing }\n";
    let arms = |a: &str| {
        format!(
            "{unions}fn f(o: Out) -> u8 {{\n  match o {{\n{a}    .Nothing => {{ return 0 }}\n  }}\n  return 0\n}}\n"
        )
    };
    // Each arm narrows; together they cover Wrap, but the checker does not
    // search for that (rulings ▸ Twenty-fifth round 3).
    expect(
        &arms("    .Wrap(.Fire) => { return 1 }\n    .Wrap(.Ice) => { return 2 }\n"),
        "D-MATCH-NOT-EXHAUSTIVE",
        4,
        3,
    );
    clean(&arms(
        "    .Wrap(.Fire) => { return 1 }\n    .Wrap(_) => { return 2 }\n",
    ));
    clean(&arms("    .Wrap(i) => { return 1 }\n"));
}

#[test]
fn a_record_fields_stay_read_only_when_an_actor_inside_is_written() {
    let k = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nrecord Link { a: K }\n";
    expect(
        &format!("{k}proc f(l: Link, o: K) {{\n  l.a = o\n}}\n"),
        "D-PARAM-READONLY",
        7,
        3,
    );
    expect(
        &format!("{k}proc f(m: Link, o: K) {{\n  let l = m\n  l.a = o\n}}\n"),
        "D-LET-REASSIGNED",
        8,
        3,
    );
    clean(&format!(
        "{k}proc f(l: Link) {{\n  l.a.hp = 1\n  l.a.hp += 1\n}}\n"
    ));
}

#[test]
fn a_by_value_parameter_may_not_be_reassigned() {
    // 03 ▸ Parameters: values are passed read-only, without copying.
    only("proc f(d: u8) {\n  d = 3\n}\n", "D-PARAM-READONLY", 2, 3);
    clean("proc f(inout d: u8) {\n  d = 3\n}\n");
}

#[test]
fn a_template_hole_after_an_escape_resolves() {
    expect(
        "proc f() {\n  let t: text = \"\\\\g{nope}\"\n}\n",
        "D-UNKNOWN-NAME",
        2,
        22,
    );
    clean("proc f() {\n  let t: text = \"\\u{7B}nope\\u{7D} \\g{btn_a}\"\n}\n");
}

#[test]
fn the_checked_program_records_types_and_resolutions() {
    let parse = ldh_syntax::check("t.ldh", "var hp: u8 = 3\nproc f() {\n  hp = hp + 1\n}\n");
    let parses = [parse];
    let checked = ldh_check::check(&parses);
    assert!(checked.diagnostics.is_empty());
    let program = &checked.program;
    assert!(program.symbols.global("hp").is_some());
    assert!(program.symbols.callable("f").is_some());
    assert!(!program.expr_types.is_empty());
    assert!(!program.resolutions.is_empty());
}

#[test]
fn an_early_exit_or_a_conjunct_guards_a_single_kind() {
    let thief = "actor T 8x8 {\n  hp: u8 = 0\n}\n";
    clean(&format!(
        "{thief}proc f() {{\n  if !T.alive {{ return }}\n  let h = T.hp\n}}\n"
    ));
    clean(&format!(
        "{thief}proc f() {{\n  let h = T.alive && T.hp == 0\n}}\n"
    ));
    expect(
        &format!("{thief}proc f() {{\n  let h = T.alive || T.hp == 0\n}}\n"),
        "D-SINGLE-KIND-UNGUARDED",
        5,
        22,
    );
}

#[test]
fn an_enum_member_binds_outside_a_match() {
    clean("task f() {\n  let down = true\n  if down { yield }\n}\n");
}

/// `sign` is an `i8`, which meets an `fx` only through its cast (the hard
/// line, rulings ▸ Fifty-second round 3).
#[test]
fn sign_is_an_i8_that_meets_fx_through_its_cast() {
    expect(
        "var v: fx = 0\nproc f(dx: i16) {\n  v = sign(dx) * 0.5\n}\n",
        "D-MIXED-TYPES",
        3,
        7,
    );
    clean("var v: fx = 0\nproc f(dx: i16) {\n  v = (sign(dx) as fx) * 0.5\n}\n");
}

#[test]
fn a_protocol_parameter_reaches_only_its_fields() {
    clean(
        "proc show(a: Actor, w: u8) {\n  a.visible = w > 0\n}\nactor R 8x8 {\n  who: u8 = 0\n  every frame { show(self, who) }\n}\n",
    );
    expect(
        "proc show(a: Actor, p: v2) {\n  a.visible = true\n}\nactor R 8x8 {\n  every frame { show(self, pos) }\n}\n",
        "D-EXCLUSIVITY",
        5,
        17,
    );
}
