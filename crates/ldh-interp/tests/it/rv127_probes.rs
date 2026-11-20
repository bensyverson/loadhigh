//! Review rv127's probes of commits 98ee2afe, ffa7a8b9 and 871be8d3: the
//! constants `ldh check` evaluates on a constants-only model, power-on's
//! pass over the interpreter's gaps, and question 603's text copies.

use ldh_diag::Severity;
use ldh_interp::TestOutcome;

use crate::support::{check, input, parse_clean};
use crate::waits::{outcomes, passes};

/// The checker's errors for `src`, by code name.
fn errors(src: &str) -> Vec<String> {
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let checked = check(&files);
    checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// `ldh check`'s constant pass over `src`, which the checker accepts.
fn faults(src: &str) -> Vec<String> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::constant_faults(&checked)
        .iter()
        .map(|d| d.message.clone())
        .collect()
}

/// A run of `src` for `ticks` ticks: its length, or its stop.
fn run(src: &str, ticks: u32) -> Result<usize, String> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::trace(&checked, &input(ticks, &[]))
        .map(|r| r.len())
        .map_err(|e| e.to_string())
}

// ---- 871be8d3: constants on the constants-only model -----------------------

/// Controls: a constant that could reach what the constants-only model
/// leaves out (a single actor, a scene's field, a `var`) through a fn's
/// body is refused, so that model never meets one that way.
#[test]
fn rv127_a_constant_reading_varying_state_through_a_fn_is_refused() {
    let single = "actor P 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\nfn hp() -> u8 {\n  return P.hp\n}\nlet K: u8 = hp()\nscene S {\n  spawn P\n  loop { yield }\n}\nstart S\n";
    assert!(
        errors(single)
            .iter()
            .any(|e| e.starts_with("D-LET-NOT-CONSTANT"))
    );
    let scene = "fn lv() -> u8 {\n  return S.level\n}\nlet K: u8 = lv()\nscene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";
    assert!(
        errors(scene)
            .iter()
            .any(|e| e.starts_with("D-SCENE-NOT-CURRENT"))
    );
    let var = "var g: u8 = 5\nfn rd() -> u8 {\n  return g\n}\nlet K: u8 = rd()\nscene S {\n  loop { yield }\n}\nstart S\n";
    assert!(
        errors(var)
            .iter()
            .any(|e| e.starts_with("D-LET-NOT-CONSTANT"))
    );
}

/// A gap constant read only by another constant's fn, the reader read by
/// a `var` at power-on: the run stops on the gap (the nesting guard; the
/// gap was an array rule until leaf IH2f7A, and the stop named it).
#[test]
fn rv127_a_gap_read_through_a_fn_by_a_var_initializer_stops_on_the_gap() {
    let src = format!(
        "{}fn w() -> u8 {{\n  return CURVE\n}}\nlet A: u8 = w() + 1\nvar x: u8 = A\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n",
        crate::const_faults::gap_constant()
    );
    assert!(faults(&src).is_empty());
    let r = run(&src, 2);
    assert!(r.as_ref().is_err_and(|e| e.contains("nest")), "{r:?}");
}

/// Control: a constant cycle through a fn is D-RECURSION, never a run's.
#[test]
fn rv127_a_cycle_through_a_fn_is_refused() {
    let src = "fn a() -> u8 {\n  return A\n}\nlet A: u8 = a() + 1\nscene S {\n  loop { yield }\n}\nstart S\n";
    assert!(errors(src).iter().any(|e| e.starts_with("D-RECURSION")));
}

/// A program the run cannot set up, whose constant reads a gap through a
/// constant: nothing reported, no panic.
#[test]
fn rv127_no_start_gap_chain_is_clean() {
    let src = format!(
        "{}let A: u8 = CURVE + 1\nlet B: u8 = A * 2\n",
        crate::const_faults::gap_constant()
    );
    assert_eq!(faults(&src), Vec::<String>::new());
}

/// Top-level `let` templates, whose holes are read where shown (03 ▸
/// Templates): `ldh check`'s constant pass stores them on the
/// constants-only model, and a run's power-on on the real one. F1: a hole
/// naming a scene's field (`let T: text = "L {S.level}"`, accepted) panics
/// `ldh check` at text_store.rs ▸ find_source, which indexes
/// `model.scenes[s]`'s positions, empty in Model::for_constants (model.rs
/// ▸ position); with no `start` too. The run itself shows `L 1`.
#[test]
fn rv127_f1_constant_templates_on_the_constants_only_model() {
    let cases = [
        ("var", "var hp: u8 = 3\nlet T: text = \"HP {hp}\"\n"),
        ("scene field", "let T: text = \"L {S.level}\"\n"),
        ("second scene field", "let T: text = \"L {Q.level}\"\n"),
        (
            "single",
            "actor P 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\nlet T: text = \"P {P.hp}\"\n",
        ),
        (
            "pool",
            "actor D 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool ds: D[2]\nlet T: text = \"D {ds[0].hp}\"\n",
        ),
    ];
    let mut bad = Vec::new();
    for (name, decls) in cases {
        let src = format!(
            "{decls}scene S {{\n  level: u8 = 1\n  text T at (0, 0)\n  loop {{ yield }}\n}}\nscene Q {{\n  level: u8 = 2\n  loop {{ yield }}\n}}\nstart S\n"
        );
        let e = errors(&src);
        if !e.is_empty() {
            eprintln!("{name}: refused {e:?}");
            continue;
        }
        let f = std::panic::catch_unwind(|| faults(&src));
        let r = std::panic::catch_unwind(|| run(&src, 2));
        eprintln!("{name}: faults {f:?} run {r:?}");
        // Without `start`, the constants-only path alone.
        let no_start = src.replace("start S\n", "");
        let g = std::panic::catch_unwind(|| {
            let files = parse_clean("t.ldh", &no_start);
            let checked = check(&files);
            ldh_interp::constant_faults(&checked).len()
        });
        eprintln!("{name} (no start): {g:?}");
        if f.is_err() || g.is_err() {
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "constant_faults panicked on {bad:?}");
}

// ---- ffa7a8b9: question 603's copies ---------------------------------------

fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

fn too_long(o: &TestOutcome) -> bool {
    matches!(o, TestOutcome::Stopped { error, .. }
        if error.debug_check().map(|c| c.name()) == Some("text_too_long"))
}

/// A local text of `n` glyphs stored through one hole.
fn copied(n: usize) -> String {
    format!(
        "var t: text = \"\"\nscene S {{\n  var s: text = \"{}\"\n  t = \"{{s}}\"\n  wait 100\n}}\nstart S\ntest T \"n\" in S {{\n  tick 2\n}}\n",
        "x".repeat(n)
    )
}

#[test]
fn rv127_exactly_1024_copied_glyphs_pass_and_1025_stop() {
    let at = one(&copied(1024));
    assert!(!too_long(&at), "{at:?}");
    let past = one(&copied(1025));
    assert!(too_long(&past), "{past:?}");
}

/// A kept record hole whose text holds 1,024 glyphs, beside one glyph
/// copied from a local: 1,025 counted together (04 Revision 302).
#[test]
fn rv127_a_kept_values_texts_count_with_the_rest() {
    let src = format!(
        "record R {{ s: text }}\nvar t: text = \"\"\nscene S {{\n  var r: R = R(s: \"{}\")\n  let c: text = \"y\"\n  t = \"{{c}}{{r}}\"\n  wait 100\n}}\nstart S\ntest T \"n\" in S {{\n  tick 2\n}}\n",
        "x".repeat(1024)
    );
    let o = one(&src);
    assert!(too_long(&o), "{o:?}");
}

/// Two levels: a record holding a text that holds a kept record hole,
/// stored again and again, stays flat (no stack growth at 3,000 stores).
#[test]
fn rv127_a_record_hole_two_levels_down_never_nests() {
    let src = "record In { s: text }\nrecord R { i: In, n: u8 }\nvar t: text = \"\"\nscene S {\n  var r: R = R(i: In(s: \"a\"), n: 1)\n  var k: u16 = 0\n  while k < 3000 max 3000 {\n    r.i.s = \"{r}{r.i}\"\n    k += 1\n  }\n  t = r.i.s\n  wait 100\n}\nstart S\ntest T \"flat\" in S {\n  tick 2\n}\n";
    assert_eq!(errors(src), Vec::<String>::new());
    let o = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || format!("{:?}", one(src)))
        .unwrap()
        .join();
    assert_eq!(o.ok().as_deref(), Some("Passed"));
}

/// The copy is taken at the store: a later write to the local's element
/// through an inout parameter does not reach the stored text.
#[test]
fn rv127_a_copy_does_not_alias_its_source() {
    passes(
        "var t: text = \"\"
proc set(inout xs: text[2]) {
  xs[0] = \"z\"
}
scene S {
  var xs: text[2] = [\"a\", \"b\"]
  let i: u8 = 0
  t = \"<{xs[i]}>\"
  set(&xs)
  text t at (0, 0)
  wait 100
}
start S
test T \"alias\" in S {
  tick 2
  expect shown(\"<a>\")
}
",
    );
}

/// A ring parameter's element at a local index: the element the hole
/// names is the one a read `r[i]` gives.
#[test]
fn rv127_a_ring_element_at_a_local_index_is_the_read_one() {
    passes(
        "var t: text = \"\"
var u: text = \"\"
fn at1(r: ring<text, 2>) -> text {
  let i: u8 = 0
  return \"{r[i]}\"
}
fn read1(r: ring<text, 2>) -> text {
  let i: u8 = 0
  let s: text = r[i]
  return \"{s}\"
}
scene S {
  h: ring<text, 2>
  S.h.push(\"a\")
  S.h.push(\"b\")
  S.h.push(\"c\")
  t = at1(S.h)
  u = read1(S.h)
  text t at (0, 0)
  text u at (0, 1)
  wait 100
}
start S
test T \"ring\" in S {
  tick 2
  expect shown(\"b\")
}
",
    );
}

/// A union payload's text field bound by `match`, stored through a hole:
/// the binder is a local, copied at the store (03 ▸ Templates, Revision
/// 300), so a later change to `g` shows nothing new.
#[test]
fn rv127_a_matched_payloads_text_is_copied() {
    let src = "union U { A(s: text), B }
var g: u8 = 1
var t: text = \"\"
scene S {
  var u: U = U.A(s: \"{g}\")
  match u {
    .A(s) => { t = \"<{s}>\" }
    .B => {}
  }
  g = 7
  text t at (0, 0)
  wait 100
}
start S
test T \"payload\" in S {
  tick 2
  expect shown(\"<1>\")
}
";
    assert_eq!(errors(src), Vec::<String>::new());
    passes(src);
}
