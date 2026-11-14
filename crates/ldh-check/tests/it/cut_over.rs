//! The cut-over (leaf `kVipam`): the elaborator's verdict is the checker's.
//! A program the elaborator refuses is refused by `ldh_check::check`, and
//! one it accepts has a typed AST. Each case here was accepted with no
//! typed AST, or refused falsely, before it.

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// The checker's error codes on `src`, and whether it gave a typed AST.
fn verdict(src: &str) -> (Vec<&'static str>, bool) {
    let parses = [parse(src)];
    let c = ldh_check::check(&parses);
    let codes = c
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    (codes, c.runnable().is_some())
}

/// `src` checks clean of errors and has a typed AST.
#[track_caller]
fn accepted(src: &str) {
    let (codes, typed) = verdict(src);
    assert!(
        codes.is_empty() && typed,
        "{src}\n  {codes:?}, typed {typed}"
    );
}

/// `src` is refused with `code` among its errors.
#[track_caller]
fn refused(src: &str, code: &str) {
    let (codes, _) = verdict(src);
    assert!(codes.contains(&code), "wanted {code}:\n{src}\n  {codes:?}");
}

fn scene(decls: &str, body: &str) -> String {
    format!("{decls}scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n")
}

// ---- an effectful right side's hidden local takes its write's type --------

/// `xs[i] = rand(0, 300)` and `score |= rand(0, 300)` run `rand` into a
/// hidden local first (part 12 ▸ The sugar table), which the elaborator
/// left untyped (D-ANNOTATION-NEEDED); `rand` is typed by its place or its
/// operator's partner, as when written alone.
#[test]
fn an_effectful_right_sides_hidden_local_is_typed_by_its_write() {
    let decls = "var score: u16 = 0\nvar xs: u16[4] = [0, 0, 0, 0]\n";
    accepted(&format!(
        "{decls}proc p(i: u8) {{\n  xs[i] = rand(0, 300)\n}}\n"
    ));
    accepted(&format!(
        "{decls}proc p() {{\n  score |= rand(0, 300)\n}}\n"
    ));
    accepted(&format!(
        "{decls}proc p() {{\n  score += rand(0, 300)\n}}\n"
    ));
    // A bound the place does not hold is refused as it is written alone.
    refused(
        "var bs: u8[4] = [0, 0, 0, 0]\nproc p(i: u8) {\n  bs[i] = rand(0, 300)\n}\n",
        "D-LITERAL-RANGE",
    );
    // No row adds a scalar to a `v2` (04 §6), so `rand` there meets `v2`.
    refused(
        "actor K 8x8 {\n  spot: v2 = (0, 0)\n  on tick {\n    spot += rand(0, 3)\n  }\n}\n",
        "D-TYPE-MISMATCH",
    );
}

// ---- review rv69 F5: a local from an unwrapped chain ----------------------

const F: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\nrecord U {\n  mate: Ball?\n}\nactor F 8x8 {\n  ms: Ball[2] = [Ball(), Ball()]\n  us: U[2] = [U(mate: none), U(mate: none)]\n}\nvar n: u8 = 0\n";

/// Inside `if let f` with `f: F?`, a field read through an element of
/// `f.ms` or `f.us` reaches an optional unchecked: today's typing left
/// `f.ms` and `f.us[0]` Unknown there and said nothing.
#[test]
fn rv69_f5_a_local_from_an_unwrapped_chain_is_judged() {
    for stmt in [
        "for b in f.ms {\n      n = b.mate.hp\n    }",
        "let m = f.us[0]\n    n = m.mate.hp",
        "let m = f.ms\n    n = m[0].mate.hp",
    ] {
        let src = format!("{F}proc a(f: F?) {{\n  if let f {{\n    {stmt}\n  }}\n}}\n");
        refused(&src, "D-OPTIONAL-UNCHECKED");
    }
}

// ---- fix64b: `none` and literals with no context --------------------------

#[test]
fn none_with_no_context_is_refused() {
    refused("proc p() {\n  let x = none\n}\n", "D-ANNOTATION-NEEDED");
    refused(
        "proc p(b: bool) {\n  let x = if b { none } else { none }\n}\n",
        "D-ANNOTATION-NEEDED",
    );
    refused("proc p() {\n  if none { }\n}\n", "D-TYPE-MISMATCH");
}

#[test]
fn a_list_of_a_literal_and_none_is_one_annotation_needed() {
    let (codes, _) = verdict("proc p() {\n  let x = [1, none]\n}\n");
    assert_eq!(codes, ["D-ANNOTATION-NEEDED"]);
}

#[test]
fn an_if_of_none_and_a_literal_beside_a_bool_refuses_the_literal() {
    refused(
        "proc p(b: bool) {\n  let c = b && (if b { none } else { 1 })\n}\n",
        "D-TYPE-MISMATCH",
    );
}

// ---- rand's arguments -----------------------------------------------------

#[test]
fn rand_with_one_or_bool_arguments_is_refused() {
    let decls = "var x: u8 = 0\n";
    let (one, _) = verdict(&scene(decls, "  x = rand(3)"));
    assert!(!one.is_empty(), "rand(3): {one:?}");
    let (bools, _) = verdict(&scene(decls, "  x = rand(true, false)"));
    assert!(!bools.is_empty(), "rand(true, false): {bools:?}");
}
