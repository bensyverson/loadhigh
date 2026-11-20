//! Review rv98: probes of d3f149bd (voices through std callables, the
//! set-of-actors remedy, W-INEXACT-LITERAL at a type's end, the iterative
//! Tarjan pass, D-EXCLUSIVITY's third wording, D-MATCH-NOT-EXHAUSTIVE's fix).

use ldh_diag::Diagnostic;

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    p
}

fn diags(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&[parse(src)]).diagnostics
}

fn all(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// `src` with every fix of every diagnostic applied, last first.
fn apply_all(src: &str) -> String {
    let mut edits: Vec<(usize, usize, String)> = diags(src)
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    edits.dedup();
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

/// `src` fixed, then parsed and checked: every diagnostic after the fix.
fn after_fix(src: &str) -> (String, Vec<String>) {
    let fixed = apply_all(src);
    let p = ldh_syntax::check("t.ldh", &fixed);
    if !p.errors().is_empty() {
        return (fixed, vec![format!("syntax: {:?}", p.errors())]);
    }
    let got = all(&fixed);
    (fixed, got)
}

// ---- voices through std callables ----------------------------------------

const SEQ: &str = "use std.sequencer\nvar clock: sequencer.Clock\nvar part: sequencer.Part\nvar voice: sequencer.Track\n";

#[test]
fn v_step_alone_is_silent() {
    let src = format!("{SEQ}scene Band {{\n  sequencer.step(&clock)\n  loop {{ yield }}\n}}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// Whether a test's call counts: no rule exempts it (08 D-VOICES-UNDECLARED
/// names "the program's first call"), so it is reported, as a direct
/// `sound.*` call in a test was before d3f149bd.
#[test]
fn v_a_call_in_a_test_is_reported_like_any_other() {
    let src = format!(
        "{SEQ}scene Band {{\n  loop {{ yield }}\n}}\ntest T \"hush\" {{\n  sequencer.hush(&voice, .wave)\n}}\n"
    );
    let got = codes(&src);
    assert_eq!(got, ["D-VOICES-UNDECLARED"], "{:#?}", all(&src));
}

#[test]
fn v_a_proc_through_a_program_fn_chain_reports_at_the_std_call() {
    let src = format!(
        "{SEQ}proc a() {{\n  b()\n}}\nproc b() {{\n  sequencer.preview(&voice, sequencer.Key(), sequencer.Inst(), part, .pulse1, 0)\n}}\nscene Band {{\n  a()\n  loop {{ yield }}\n}}\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("sequencer.preview"), "{got:#?}");
}

fn plays_chain(n: usize, voice: bool) -> String {
    // A chain of program procs ending in a voice call, declared in reverse
    // so the fixpoint over the callers' HashMap needs many passes. Without
    // the voice call, the same program: the fixpoint ends in one pass.
    let mut s = String::from("use std.sound\nvar g: u8 = 0\n");
    // `master` is a std.sound proc that acts on no voice: the same call
    // for every other pass.
    let end = if voice {
        "sound.stop(.wave)"
    } else {
        "sound.master(7, 7)"
    };
    s.push_str(&format!("proc p{n}() {{\n  {end}\n}}\n"));
    for i in (0..n).rev() {
        s.push_str(&format!("proc p{i}() {{\n  p{}()\n}}\n", i + 1));
    }
    s.push_str("scene S {\n  voices all\n  p0()\n  loop { yield }\n}\n");
    s
}

fn time(src: &str) -> u128 {
    let p = ldh_syntax::check("t.ldh", src);
    let t = std::time::Instant::now();
    let _ = ldh_check::check(&[p]).diagnostics.len();
    t.elapsed().as_millis()
}

/// call_facts.rs ▸ plays was a fixpoint that re-scanned every caller until
/// nothing changed, so a chain of n callables took up to n passes (rv98
/// F2: 1000 procs 320 ms, 4000 procs 3650 ms).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv98_plays_linearity() {
    let small = time(&plays_chain(1000, true)).max(20);
    let big = time(&plays_chain(4000, true));
    eprintln!("plays chain 1000: {small} ms, 4000: {big} ms");
    eprintln!(
        "base 1000: {} ms, 4000: {} ms",
        time(&plays_chain(1000, false)),
        time(&plays_chain(4000, false))
    );
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}

// ---- the iterative Tarjan pass --------------------------------------------

fn cycle(n: usize, fields: bool) -> String {
    chain_of(n, fields, true)
}

/// n procs each calling the next, `closed` the last calling the first.
fn chain_of(n: usize, fields: bool, closed: bool) -> String {
    let mut s = String::from("scene Level {\n");
    for i in 0..n {
        if fields || i == 0 {
            s.push_str(&format!("  f{i}: bool = false\n"));
        }
    }
    s.push_str("  wait 1\n}\n");
    for i in 0..n {
        let f = if fields { i } else { 0 };
        s.push_str(&format!(
            "proc p{i}() {{\n  {}\n  Level.f{f} = true\n}}\n",
            if closed || i + 1 < n {
                format!("p{}()", (i + 1) % n)
            } else {
                String::new()
            }
        ));
    }
    s.push_str("scene Bonus {\n  p0()\n  wait 1\n}\n");
    s
}

#[test]
fn t_a_cycle_reports_the_same_on_every_run() {
    let src = cycle(7, true);
    let first = all(&src);
    assert!(
        first.iter().any(|d| d.contains("D-SCENE-NOT-CURRENT")),
        "{first:#?}"
    );
    for _ in 0..20 {
        assert_eq!(all(&src), first);
    }
}

/// One mutual recursion of n callables (beside D-RECURSION): each member
/// tests `comp.contains` per call (O(n)) and takes the cycle's whole list.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv98_cycle_linearity() {
    let small = time(&cycle(1000, false)).max(20);
    let big = time(&cycle(4000, false));
    eprintln!("cycle 1000: {small} ms, 4000: {big} ms");
    let small_f = time(&cycle(200, true)).max(20);
    let big_f = time(&cycle(800, true));
    eprintln!("cycle with fields 200: {small_f} ms, 800: {big_f} ms");
    eprintln!(
        "open chain with fields (the path before d3f149bd too) 200: {} ms, 800: {} ms",
        time(&chain_of(200, true, false)),
        time(&chain_of(800, true, false))
    );
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
    // The cycle with a field per member grows about as the open chain does
    // (each member's list holds every field, so its total size is the
    // square of the cycle's), so only the one-field cycle, the Tarjan
    // pass's own cost, is asserted.
    let _ = (small_f, big_f);
}

/// A proc `p` naming n fields of a scene, and a proc `q` calling it 32
/// times: scene_current_calls.rs ▸ push scanned `q`'s list (n long) before
/// adding each of `p`'s n fields at each call (review rv98), so its cost
/// was 32 times the square of n, though each list is n long.
fn many_fields(n: usize) -> String {
    let mut s = String::from("scene Level {\n");
    for i in 0..n {
        s.push_str(&format!("  f{i}: bool = false\n"));
    }
    s.push_str("  wait 1\n}\nproc p() {\n");
    for i in 0..n {
        s.push_str(&format!("  Level.f{i} = true\n"));
    }
    s.push_str("}\nproc q() {\n");
    for _ in 0..32 {
        s.push_str("  p()\n");
    }
    s.push_str("}\nscene Bonus {\n  q()\n  wait 1\n}\n");
    s
}

#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv98_scene_fields_push_linearity() {
    let small = time(&many_fields(1000)).max(20);
    let big = time(&many_fields(4000));
    eprintln!("p naming 1000 fields, called 32 times: {small} ms, 4000: {big} ms");
    assert!(big <= small * 8, "1000: {small} ms, 4000: {big} ms");
}

/// An open chain of n procs, each naming its own field and calling the
/// next: proc i's list holds the n - i fields after it, so the lists'
/// total size, and the time, is the square of n (16 times at 4 times n);
/// push's scan of each list made it the cube (rv98: 200: 100 ms, 800:
/// 2940 ms).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv98_scene_fields_chain_is_no_worse_than_square() {
    let small = time(&chain_of(200, true, false)).max(20);
    let big = time(&chain_of(800, true, false));
    eprintln!("open chain with fields 200: {small} ms, 800: {big} ms");
    assert!(big <= small * 24, "200: {small} ms, 800: {big} ms");
}

// ---- D-EXCLUSIVITY's third wording ---------------------------------------

const STATS: &str =
    "record Stats { hp: u8, mp: u8 }\nvar stats: Stats = Stats(hp: 3, mp: 1)\nvar g: u8 = 0\n";

#[test]
fn e_inout_the_callee_only_writes_through_is_clean() {
    let src = format!("{STATS}proc p(inout r: u8) {{\n  r = 1\n}}\nproc q() {{\n  p(&g)\n}}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn e_inout_the_callee_reads_through_its_parameter_is_clean() {
    let src = format!(
        "{STATS}proc p(inout r: Stats) {{\n  r.hp = r.mp + 1\n}}\nproc q() {{\n  p(&stats)\n}}\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn e_inout_a_local_beside_a_global_read_is_clean() {
    let src = format!(
        "{STATS}proc p(inout r: u8) {{\n  r = g\n}}\nproc q() {{\n  var l: u8 = 0\n  p(&l)\n  g = l\n}}\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn e_third_wording_is_reported_once() {
    let src = format!("{STATS}proc p(inout r: u8) {{\n  r = g\n}}\nproc q() {{\n  p(&g)\n}}\n");
    let got = codes(&src);
    assert_eq!(got, ["D-EXCLUSIVITY"], "{:#?}", all(&src));
}

#[test]
fn e_an_actors_own_field_through_a_param_only_callee_is_clean() {
    let src = "proc bump(inout h: u8) {\n  h = h + 1\n}\nactor Hero 8x8 {\n  hp: u8 = 0\n  bump(&hp)\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

// ---- the set-of-actors remedy ----------------------------------------------

const HP: &str = "protocol Hp {\n  hp: u8\n}\nactor K: Hp 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\n";

fn never_none_remedy(src: &str) -> String {
    diags(src)
        .iter()
        .find(|d| d.code.name() == "D-NEVER-NONE")
        .and_then(|d| d.remedy.clone())
        .unwrap_or_else(|| panic!("no D-NEVER-NONE: {:#?}", all(src)))
}

/// The remedy for `if let S { … }`, `tpl` with `@open` for that clause and
/// `@s` for each use of `S` in its body, names the binder `b`; followed,
/// with `for b in S` and `b` for `S`, the program checks clean.
#[track_caller]
fn follows_clean(tpl: &str, set: &str, b: &str) {
    let src = tpl
        .replace("@open", &format!("if let {set}"))
        .replace("@s", set);
    let remedy = never_none_remedy(&src);
    assert_eq!(
        remedy,
        format!("write for {b} in {set} {{ … }}, and {b} for {set} in its body"),
        "{src}"
    );
    let applied = tpl
        .replace("@open", &format!("for {b} in {set}"))
        .replace("@s", b);
    let got = all(&applied);
    assert!(got.is_empty(), "the remedy applied: {got:#?}\n{applied}");
}

/// rv98 F1: the binder was the set's first letter whatever was in scope,
/// so with a local `k` bound, `for k in ks { … }` hid it and the body's
/// read of `k` read the actor (D-SHADOWS-LOCAL, D-TYPE-MISMATCH).
#[test]
fn s_the_for_binder_collides_with_a_local() {
    let tpl = format!("{HP}proc p() {{\n  let k: u8 = 1\n  @open {{\n    @s.hp = k\n  }}\n}}\n");
    follows_clean(&tpl, "ks", "k2");
}

/// Numbered on, past every taken number.
#[test]
fn s_the_for_binder_skips_each_taken_number() {
    let tpl = format!(
        "{HP}proc p() {{\n  let k: u8 = 1\n  let k2: u8 = 2\n  @open {{\n    @s.hp = k + k2\n  }}\n}}\n"
    );
    follows_clean(&tpl, "ks", "k3");
}

/// A pool whose name is its own first letter: `for k in k`.
#[test]
fn s_the_for_binder_is_the_pool_itself() {
    let head = "protocol Hp {\n  hp: u8\n}\nactor K: Hp 8x8 {\n  hp: u8 = 0\n}\npool k: K[2]\n";
    let tpl = format!("{head}proc p() {{\n  @open {{\n    @s.hp = 1\n  }}\n}}\n");
    follows_clean(&tpl, "k", "k2");
}

/// A global read in the body.
#[test]
fn s_the_for_binder_collides_with_a_global() {
    let tpl = format!("{HP}var h: u8 = 2\nproc p() {{\n  @open {{\n    @s.hp = h\n  }}\n}}\n");
    follows_clean(&tpl, "Hp", "h2");
}

/// A global the item never names: hiding it is legal, but the binder
/// would mean the actor where the program's `h` means the global.
#[test]
fn s_the_for_binder_hides_no_global_the_item_does_not_name() {
    let tpl = format!("{HP}var h: u8 = 2\nproc p() {{\n  @open {{\n    @s.hp = 1\n  }}\n}}\n");
    follows_clean(&tpl, "Hp", "h2");
}

/// A top-level constant.
#[test]
fn s_the_for_binder_hides_no_constant() {
    let tpl = format!("{HP}let k = 3\nproc p() {{\n  @open {{\n    @s.hp = 1\n  }}\n}}\n");
    follows_clean(&tpl, "ks", "k2");
}

/// A field of the scene a test runs in, which the test's text never
/// names: `for k in ks` there is D-SHADOWS-FIELD.
#[test]
fn s_the_for_binder_shadows_no_field_of_a_tests_scene() {
    let tpl = format!(
        "scene S {{\n  k: u8 = 0\n  wait 1\n}}\n{HP}test T \"x\" in S {{\n  @open {{\n    @s.hp = 1\n  }}\n}}\n"
    );
    follows_clean(&tpl, "ks", "k2");
}

/// An actor's own field, in its script.
#[test]
fn s_the_for_binder_shadows_no_field_of_its_actor() {
    let tpl = format!("{HP}actor A 8x8 {{\n  k: u8 = 0\n  @open {{\n    @s.hp = 1\n  }}\n}}\n");
    follows_clean(&tpl, "ks", "k2");
}

/// Nothing taken: the first letter, as before.
#[test]
fn s_the_for_binder_is_the_first_letter_when_free() {
    let tpl = format!("{HP}proc p() {{\n  @open {{\n    @s.hp = 1\n  }}\n}}\n");
    follows_clean(&tpl, "ks", "k");
    follows_clean(&tpl, "Hp", "h");
}

// ---- W-INEXACT-LITERAL at a type's end -------------------------------------

#[test]
fn w_the_smallest_fx_fix_checks_clean() {
    let src = "proc t() {\n  let a: fx = -128.001\n  let b: fx = 127.998\n}\n";
    let (fixed, got) = after_fix(src);
    assert!(got.is_empty(), "{got:#?}\n{fixed}");
}

// ---- D-MATCH-NOT-EXHAUSTIVE's fix ------------------------------------------

const MOOD: &str = "enum Mood { calm, angry, sad }\nvar m: Mood = .calm\nvar g: u8 = 0\n";

#[track_caller]
fn fix_checks(src: &str) {
    assert!(
        codes(src).contains(&"D-MATCH-NOT-EXHAUSTIVE".to_owned()),
        "{:#?}",
        all(src)
    );
    let (fixed, got) = after_fix(src);
    assert!(got.is_empty(), "{got:#?}\n---\n{fixed}");
}

#[test]
fn m_crlf() {
    let src = format!("{MOOD}proc p() {{\n  match m {{\n    .calm => {{ g = 1 }}\n  }}\n}}\n")
        .replace('\n', "\r\n");
    fix_checks(&src);
}

#[test]
fn m_crlf_one_line() {
    let src = format!("{MOOD}proc p() {{\n  match m {{ .calm => {{ g = 1 }} }}\n}}\n")
        .replace('\n', "\r\n");
    fix_checks(&src);
}

#[test]
fn m_tabs() {
    fix_checks(&format!(
        "{MOOD}proc p() {{\n\tmatch m {{\n\t\t.calm => {{ g = 1 }}\n\t}}\n}}\n"
    ));
    fix_checks(&format!(
        "{MOOD}proc p() {{\n\tmatch m {{ .calm => {{ g = 1 }} }}\n}}\n"
    ));
}

#[test]
fn m_comment_before_the_brace() {
    fix_checks(&format!(
        "{MOOD}proc p() {{\n  match m {{\n    .calm => {{ g = 1 }}  // one\n    // the rest later\n  }}\n}}\n"
    ));
}

#[test]
fn m_trailing_comma_and_comment() {
    fix_checks(&format!(
        "{MOOD}proc p() {{\n  match m {{ .calm => {{ g = 1 }}, }}  // tail\n}}\n"
    ));
}

#[test]
fn m_nested_matches_both_missing_on_one_line() {
    fix_checks(&format!(
        "{MOOD}var n: Mood = .calm\nproc p() {{\n  match m {{ .calm => {{ match n {{ .sad => {{ }} }} }} }}\n}}\n"
    ));
}

#[test]
fn m_nested_matches_both_missing_multiline() {
    fix_checks(&format!(
        "{MOOD}var n: Mood = .calm\nproc p() {{\n  match m {{\n    .calm => {{\n      match n {{\n        .sad => {{ }}\n      }}\n    }}\n  }}\n}}\n"
    ));
}

#[test]
fn m_after_a_guarded_wildcard() {
    fix_checks(&format!(
        "{MOOD}proc p() {{\n  match m {{\n    .calm => {{ }}\n    _ if g == 0 => {{ }}\n  }}\n}}\n"
    ));
}

#[test]
fn m_union_named_and_positional_and_refutable() {
    let head = "union Act { Move(dx: i8, dy: i8), Heal(n: u8), Wait }\nvar a: Act = .Wait\n";
    fix_checks(&format!(
        "{head}proc p() {{\n  match a {{\n    .Move(1, _) => {{ }}\n  }}\n}}\n"
    ));
}

#[test]
fn m_in_a_fn_whose_arms_return() {
    fix_checks(&format!(
        "{MOOD}fn f() -> u8 {{\n  match m {{\n    .calm => {{ return 1 }}\n  }}\n  return 0\n}}\n"
    ));
}

#[test]
fn m_in_a_scene_script_one_line() {
    fix_checks(&format!(
        "{MOOD}scene S {{\n  match m {{ .calm => {{ g = 1 }} }}\n  wait 1\n}}\n"
    ));
}

#[test]
fn m_std_enum() {
    fix_checks(
        "use std.sound\nvar v: sound.Voice = .pulse1\nvar g: u8 = 0\nproc p() {\n  match v {\n    .pulse1 => { g = 1 }\n  }\n}\n",
    );
}
