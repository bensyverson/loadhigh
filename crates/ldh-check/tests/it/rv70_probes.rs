//! Review rv70's probes of the cut-over (83392276) and the commits before
//! it. Each is ignored and fails under `--include-ignored` while its
//! finding stands.

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Each diagnostic as `CODE line:col message`, and whether a typed AST
/// came out.
fn report(src: &str) -> (Vec<String>, bool) {
    let parses = [parse(src)];
    let c = ldh_check::check(&parses);
    let ds = c
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect();
    (ds, c.typed.is_some())
}

#[track_caller]
fn has(src: &str, code: &str) {
    let (ds, _) = report(src);
    assert!(
        ds.iter().any(|d| d.starts_with(code)),
        "wanted {code}:\n{src}\n{ds:#?}"
    );
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let (ds, _) = report(src);
    assert!(
        !ds.iter().any(|d| d.starts_with(code)),
        "wanted no {code}:\n{src}\n{ds:#?}"
    );
}

const K: &str = "actor K 8x8 {
  hp: u8 = 3
  rival: K? = none
}
pool ks: K[4]
var top: K? = none
var g: u8 = 0
proc bump(inout n: u8, o: K) {
  o.hp = 0
  n = 1
}
proc zap(k: K) {
  kill k
}
";

// ---- F1: a callable whose signature names an unknown type --------------

/// The elaborator types no body of a callable whose parameter names an
/// unknown type, so since the cut-over the side tables hold nothing there
/// and the CST passes that read them go silent in that body. The parent
/// commit (and shadow mode) reported each of these beside the
/// D-UNKNOWN-NAME.
#[test]
#[ignore = "rv70 F1: an unknown parameter type empties its body's side tables"]
fn rv70_f1_a_body_beside_an_unknown_parameter_type_keeps_its_flow_reports() {
    // The flow walk's D-OPTIONAL-UNCHECKED.
    has(
        &format!("{K}proc p(z: Nope, b: K?) {{\n  g = b.hp\n}}\n"),
        "D-OPTIONAL-UNCHECKED",
    );
    // The effect pass's D-REF-ACROSS-WAIT.
    has(
        &format!(
            "{K}task t(z: Nope) {{\n  if let a = top {{\n    zap(a)\n    wait 1\n    g = a.hp\n  }}\n}}\n"
        ),
        "D-REF-ACROSS-WAIT",
    );
    // Exclusivity's D-EXCLUSIVITY.
    has(
        &format!(
            "{K}proc q(z: Nope, b: K) {{\n  if let a = top {{\n    bump(&a.hp, b)\n  }}\n}}\n"
        ),
        "D-EXCLUSIVITY",
    );
    // A result type names it too.
    has(
        &format!("{K}fn f(b: K?) -> Nope {{\n  return b.hp\n}}\n"),
        "D-OPTIONAL-UNCHECKED",
    );
}

// ---- F2: merge drops the only report of a fault ------------------------

/// `pool Nope` as a parameter's type is reported by the resolver alone
/// (the walk says nothing of it, before or after the cut-over), and
/// owners::merge drops the resolver's refusals wherever the walk has an
/// error, here an unrelated D-OPTIONAL-UNCHECKED: the fault is reported
/// only once the other is fixed. Without the read of `top` it is
/// D-UNKNOWN-NAME.
#[test]
#[ignore = "rv70 F2: merge drops the resolver's only report of a fault beside another error"]
fn rv70_f2_an_unknown_pool_kind_is_reported_beside_another_error() {
    let alone = "proc q(z: pool Nope) {\n}\n";
    has(alone, "D-UNKNOWN-NAME");
    has(
        &format!("{K}proc q(z: pool Nope) {{\n  g = top.hp\n}}\n"),
        "D-UNKNOWN-NAME",
    );
}

// ---- F3: `rand` beside a literal operand is typed by the literal -------

/// `rand(0, w)` (a `u16`) in an operand beside the literal `1` draws a
/// second, false error since the cut-over: D-NARROWING "assigning u16
/// (rand(0, w)) to u8 operand of +", where the literal adapts to `u16`
/// (04 ▸ 6) and D-PROC-IN-EXPRESSION is the program's one fault. With
/// `rand(0, 300)` the same typing gives a false D-LITERAL-RANGE "300 does
/// not fit u8" though the place is a `u16`.
#[test]
#[ignore = "rv70 F3: a hidden rand local beside a literal takes the literal's own u8"]
fn rv70_f3_rand_beside_a_literal_is_not_typed_by_it() {
    let d = "var w: u16 = 0\n";
    for body in [
        "w = rand(0, w) + 1",
        "w = 1 + rand(0, w)",
        "let r: u16 = rand(0, w) + 1",
    ] {
        let src = format!("{d}proc go() {{\n  {body}\n}}\n");
        has(&src, "D-PROC-IN-EXPRESSION");
        lacks(&src, "D-NARROWING");
    }
    let src = format!("{d}proc go() {{\n  w = rand(0, 300) + 1\n}}\n");
    has(&src, "D-PROC-IN-EXPRESSION");
    lacks(&src, "D-LITERAL-RANGE");
}

// ---- F4: a literal fault beside an unchecked optional is lost -----------

/// `(b.vx as u8) + 300` with `b: Ball?`: the cast's type is `u8` whatever
/// `b` is, so 300 is a fault of its own; the parent commit reported it
/// beside D-OPTIONAL-UNCHECKED, and with `b: Ball` the cut-over still does.
#[test]
#[ignore = "rv70 F4: D-LITERAL-RANGE lost in an operand beside an optional read"]
fn rv70_f4_a_literal_fault_beside_an_unchecked_optional_is_kept() {
    let d = "actor Ball 8x8 {\n  vx: i8 = 0\n}\nvar w: u16 = 0\n";
    has(
        &format!("{d}proc p(b: Ball) {{\n  w = (b.vx as u8) + 300\n}}\n"),
        "D-LITERAL-RANGE",
    );
    let src = format!("{d}proc p(b: Ball?) {{\n  w = (b.vx as u8) + 300\n}}\n");
    has(&src, "D-OPTIONAL-UNCHECKED");
    has(&src, "D-LITERAL-RANGE");
}

// ---- F5: accepted with no typed AST and no error -----------------------

/// Each program here checks clean and gives no typed AST: the elaborator
/// records a checker defect ("not yet elaborated: …"), which is no
/// diagnostic, and neither the walk nor any CST pass refuses it. The
/// parent commit accepted each too (untyped); none is among
/// scripts/untyped_survey.py's four, since no corpus or test program
/// writes them. The first family also loses the flow walk's
/// D-OPTIONAL-UNCHECKED, which the read `g = xs[i].vx` and the global
/// pool's write `shots[i].vx = 1` both draw.
#[test]
#[ignore = "rv70 F5: elaborator defects accept programs with no typed AST"]
fn rv70_f5_no_program_is_accepted_untyped() {
    let d = "actor Shot 8x8 {\n  vx: i8 = 0\n  mate: Shot? = none\n}\npool shots: Shot[4]\nvar g: i8 = 0\nvar n: u8 = 0\n";
    // Pins: refused, the read and a global pool's write.
    has(
        &format!("{d}proc p(xs: pool Shot, i: u8) {{\n  g = xs[i].vx\n}}\n"),
        "D-OPTIONAL-UNCHECKED",
    );
    has(
        &format!("{d}proc p(i: u8) {{\n  shots[i].vx = 1\n}}\n"),
        "D-OPTIONAL-UNCHECKED",
    );
    let mut silent = Vec::new();
    for body in [
        // "an index of Shot[?] in a place": a pool parameter's subscript
        // written through, unchecked.
        "proc p(xs: pool Shot, i: u8) {\n  xs[i].vx = 1\n}",
        "proc p(xs: pool Shot, i: u8) {\n  xs[i].vx += 1\n}",
        "proc p(xs: pool Shot, i: u8) {\n  xs[i].mate = none\n}",
        "proc t(inout v: i8) {\n  v = 1\n}\nproc p(xs: pool Shot, i: u8) {\n  t(&xs[i].vx)\n}",
        "proc p(xs: pool Shot, i: u8) {\n  xs[i] = none\n}",
        // "the place shots": a pool's slot assigned.
        "proc p(i: u8) {\n  shots[i] = none\n}",
        // "a range outside a for loop".
        "proc p() {\n  let r = 0..3\n}",
        "proc p() {\n  n = (0..3)\n}",
        "proc p() {\n  for i in 0..(0..3) {\n  }\n}",
        // "& against parameter v of q, which is not inout".
        "proc q(v: u8) {\n}\nproc p() {\n  q(&n)\n}",
        // "a construction": `back` outside a menu.
        "proc p() {\n  let x = back\n}",
    ] {
        let src = format!("{d}{body}\n");
        let (ds, typed) = report(&src);
        let refused = ds.iter().any(|d| d.starts_with("D-"));
        if !refused && !typed {
            silent.push(body);
        }
    }
    assert!(silent.is_empty(), "accepted untyped:\n{silent:#?}");
}

// ---- F6: a shift's hidden `rand` local takes the place's type ----------

/// `s <<= rand(0, 3)` runs `rand` into a hidden local, which
/// elab/temp_want.rs (the cut-over) types as the place, `Exactly(i8)`,
/// though the right side of a shift is a count (04 §6 ▸ Shifts), so a
/// valid program is refused: D-TYPE-MISMATCH "expected an unsigned
/// integer in count of <<=, found i8 (rand(0, 3))". `s <<= 2` and `let k
/// = rand(0, 3)` then `s <<= k` are clean; a `px` place is newly refused
/// (the parent accepted it; shadow mode accepted all four).
#[test]
#[ignore = "rv70 F6: a shift count's hidden rand local is typed as the shifted place"]
fn rv70_f6_a_shift_by_rand_is_typed_as_a_count() {
    let d = "var s: i8 = 0\nvar p: px = 0.0\nvar ws: i16[2] = [0, 0]\n";
    let ok = |body: &str| {
        let src = format!("{d}proc go(i: u8) {{\n  {body}\n}}\n");
        let (ds, typed) = report(&src);
        assert!(ds.is_empty() && typed, "{src}\n{ds:#?}, typed {typed}");
    };
    // Pins.
    ok("s <<= 2");
    ok("p <<= 2");
    ok("let k = rand(0, 3)\n  s <<= k");
    // The finding.
    ok("s <<= rand(0, 3)");
    ok("s >>= rand(0, 3)");
    ok("ws[i] <<= rand(0, 3)");
    ok("p <<= rand(0, 2)");
}

// ---- F7: a chain write of an effectful right side ----------------------

/// `top?.w = rand(0, 300)`: the hidden local's want comes from reading
/// the place (elab/temp_want.rs), which a chain place cannot give, so the
/// valid write is refused, D-ANNOTATION-NEEDED "the type of rand(0, 300)
/// is not known here: nothing here expects a type". `top?.w = 5` and
/// `t.w = rand(0, 300)` inside `if let t = top` are clean. The parent
/// commit accepted it (with no typed AST).
#[test]
#[ignore = "rv70 F7: a chain write's effectful right side is D-ANNOTATION-NEEDED"]
fn rv70_f7_a_chain_write_of_rand_is_typed_by_its_place() {
    let d = "actor Ball 8x8 {\n  vx: i8 = 0\n  w: u16 = 0\n}\nvar top: Ball? = none\n";
    let ok = |body: &str| {
        let src = format!("{d}proc go() {{\n  {body}\n}}\n");
        let (ds, typed) = report(&src);
        assert!(ds.is_empty() && typed, "{src}\n{ds:#?}, typed {typed}");
    };
    // Pins.
    ok("top?.w = 5");
    ok("if let t = top {\n    t.w = rand(0, 300)\n  }");
    // The finding.
    ok("top?.w = rand(0, 300)");
    ok("top?.w += rand(0, 300)");
    ok("top?.vx = rand(-3, 3)");
}
