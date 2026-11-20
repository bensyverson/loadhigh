//! Review rv201's probes of commit 32071937 (the diagnostics audit's wrong
//! rows, D-LET-REASSIGNED's fix, D-WAIT-WITHOUT-AWAIT, the slips).

use ldh_diag::Diagnostic;

fn reported_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    let errs: Vec<Diagnostic> = parses.iter().flat_map(|p| p.errors().to_vec()).collect();
    if !errs.is_empty() {
        return errs;
    }
    ldh_check::check(&parses).diagnostics
}

fn reported(src: &str) -> Vec<Diagnostic> {
    reported_files(&[("t.ldh", src)])
}

fn codes(src: &str) -> Vec<String> {
    reported(src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn one(src: &str, code: &str) -> Diagnostic {
    let ds = reported(src);
    let of: Vec<&Diagnostic> = ds.iter().filter(|d| d.code.name() == code).collect();
    assert_eq!(of.len(), 1, "want one {code}:\n{ds:#?}\n{src}");
    of[0].clone()
}

fn applied(src: &str, edits: &[ldh_diag::Edit]) -> String {
    let mut edits = edits.to_vec();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

#[test]
fn rv201_fixed_fade_and_dialog_check_clean() {
    for stmt in ["fade out 8", "fade in 8", "dialog \"hi\"", "say \"hi\""] {
        let src = format!("scene Main {{\n  {stmt}\n}}\n");
        let ds = reported(&src);
        assert_eq!(ds.len(), 1, "{stmt}: {ds:#?}");
        let fixed = applied(&src, &ds[0].fixes);
        assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
    }
}

#[test]
fn rv201_contextual_wait_words_as_names_stay_legal() {
    let cases = [
        "var fade: u8 = 0\nscene Main {\n  fade = 3\n  let x = fade\n  fade += x\n}\n",
        "var dialog: u8 = 0\nscene Main {\n  dialog = 3\n  let y = dialog\n}\n",
        "proc dialog(n: u8) { }\nscene Main {\n  dialog(3)\n}\n",
        "proc fade(n: u8) { }\nscene Main {\n  fade(3)\n}\n",
        "record R { fade: u8, dialog: u8 }\nscene Main {\n  var r = R(fade: 1, dialog: 2)\n  r.fade = 3\n  r.dialog = r.fade\n}\n",
        "enum E { fade, dialog }\nscene Main {\n  var e: E = .fade\n  e = E.dialog\n}\n",
        "scene Main {\n  let s = \"say menu fade in dialog x\"\n}\n",
        "scene Main {\n  var fade: u8 = 0\n  fade = fade + 1\n}\n",
        "scene Main {\n  var dialog: u8 = 0\n  dialog = 2\n}\n",
    ];
    for src in cases {
        assert_eq!(codes(src), Vec::<String>::new(), "{src}");
    }
}

#[test]
fn rv201_let_fix_is_not_offered_through_a_doc_comment() {
    // A top-level let with a doc comment: the fix is at its `let`.
    let src = "/// the top\nlet TOP: u8 = 3\nscene Main {\n  TOP = 4\n}\n";
    let d = one(src, "D-LET-REASSIGNED");
    assert_eq!(d.fixes.len(), 1, "{d:#?}");
    let fixed = applied(src, &d.fixes);
    assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
}

#[test]
#[ignore = "red probe: the remedy's :line names no file, so it points into the wrong one"]
fn rv201_let_fix_in_another_file() {
    let a = "let TOP: u8 = 3\n";
    let b = "scene Main {\n  TOP = 4\n}\n";
    let ds = reported_files(&[("a.ldh", a), ("b.ldh", b)]);
    let d: Vec<_> = ds
        .iter()
        .filter(|d| d.code.name() == "D-LET-REASSIGNED")
        .collect();
    assert_eq!(d.len(), 1, "{ds:#?}");
    let d = d[0];
    eprintln!("{d:#?}");
    assert_eq!(d.fixes.len(), 1);
    assert_eq!(d.fixes[0].span.file, "a.ldh");
    assert_eq!(d.primary.file, "b.ldh");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(remedy.contains("a.ldh"), "{remedy}");
}

#[test]
fn rv201_slips_in_type_positions_of_declarations() {
    for src in [
        "record R { name: string }\nscene Main { }\n",
        "var x: string = \"a\"\nscene Main { }\n",
        "proc f(n: string) { }\nscene Main { f(\"a\") }\n",
        "scene Main {\n  let x: string = \"a\"\n}\n",
    ] {
        let d = one(src, "D-UNKNOWN-NAME");
        assert_eq!(d.suggestions.len(), 1, "{src}\n{d:#?}");
    }
    for src in [
        "record R { n: int }\nscene Main { }\n",
        "var x: int = 0\nscene Main { }\n",
        "proc f(n: int) { }\nscene Main { f(1) }\n",
        "scene Main {\n  let x: int = 0\n}\n",
    ] {
        let d = one(src, "D-UNKNOWN-NAME");
        assert!(d.message.contains("no int"), "{src}\n{d:#?}");
    }
}

#[test]
fn rv201_value_slips_at_top_level_and_args() {
    for (src, want) in [
        ("var b: bool = True\nscene Main { }\n", "true"),
        ("proc f(b: bool) { }\nscene Main { f(False) }\n", "false"),
        (
            "actor Ball 8x8 { }\nvar q: Ball? = nil\nscene Main { }\n",
            "none",
        ),
        ("record R { b: bool = True }\nscene Main { }\n", "true"),
    ] {
        let d = one(src, "D-UNKNOWN-NAME");
        assert_eq!(d.fixes.len(), 1, "{src}\n{d:#?}");
        let fixed = applied(src, &d.fixes);
        assert!(fixed.contains(want));
        assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
    }
}

#[test]
#[ignore = "red probe: Takes::Type's built-ins lack Actor (symbols/resolve.rs named_type has it)"]
fn rv201_actor_is_offered_in_a_type_position() {
    let src = "scene Main {\n  var a: Actr? = none\n}\n";
    let d = one(src, "D-UNKNOWN-NAME");
    assert_eq!(d.message, "Actr is not declared; nearest: Actor", "{d:#?}");
}

#[test]
fn rv201_slip_word_used_as_member_or_qualifier() {
    // `None` as a std or enum member, `True` as a field: no slip fix.
    let src = "record R { b: bool }\nscene Main {\n  let r = R(b: true)\n  let c = r.True\n}\n";
    let ds = reported(src);
    for d in &ds {
        assert!(d.fixes.is_empty(), "{d:#?}");
    }
}

#[test]
fn rv201_let_fix_never_names_another_binding() {
    // A binding no `let` declares, after a `let` in an earlier block:
    // its slot may be reused; the fix must not rewrite the earlier `let`.
    let cases = [
        "proc f() {\n  if true { let x: u8 = 1 }\n  for i in 0..3 { i = 1 }\n}\nscene Main { f() }\n",
        "proc f() {\n  if true { let x: u8 = 1 }\n  let (a, b) = (1, 2)\n  a = 3\n}\nscene Main { f() }\n",
        "actor Ball 8x8 { }\nscene Main {\n  if true { let x: u8 = 1 }\n  var q: Ball? = none\n  if let q { q = none }\n}\n",
        "proc f() {\n  if true { let x: u8 = 1 }\n  match 3 { n => { n = 2 } }\n}\nscene Main { f() }\n",
    ];
    for src in cases {
        let d = one(src, "D-LET-REASSIGNED");
        assert!(d.fixes.is_empty(), "{src}\n{d:#?}");
    }
}

#[test]
fn rv201_let_fix_of_a_shadowing_local_names_its_own_let() {
    let src = "proc f() {\n  let x: u8 = 1\n  if true {\n    let y: u8 = x\n    y = 2\n  }\n}\nscene Main { f() }\n";
    let d = one(src, "D-LET-REASSIGNED");
    let fixed = applied(src, &d.fixes);
    assert_eq!(fixed, src.replacen("let y", "var y", 1));
}

#[test]
fn rv201_value_slips_in_more_positions_are_fixed_once() {
    for src in [
        "proc f(b: bool = True) { }\nscene Main { f() }\n",
        "record R { b: bool }\ntable t: R (b) {\n  ONE: True\n}\nscene Main { }\n",
        "scene Main {\n  var b: bool = false\n  if b == True { b = false }\n}\n",
        "scene Main {\n  var b: bool = false\n  b = !False\n}\n",
        "let K: bool = True\nscene Main { }\n",
        "scene Main {\n  b: bool = false\n  on tick when True { b = true }\n  wait 1\n}\n",
    ] {
        let ds = reported(src);
        let of: Vec<_> = ds
            .iter()
            .filter(|d| d.code.name() == "D-UNKNOWN-NAME")
            .collect();
        assert_eq!(of.len(), 1, "{src}\n{ds:#?}");
        assert_eq!(of[0].fixes.len(), 1, "{src}\n{ds:#?}");
        let fixed = applied(src, &of[0].fixes);
        assert_eq!(codes(&fixed), Vec::<String>::new(), "{fixed}");
    }
}

#[test]
fn rv201_say_inside_a_larger_expression_stays_reserved_name() {
    for src in [
        "proc f(n: u8) { }\nscene Main {\n  f(say \"x\")\n}\n",
        "scene Main {\n  let x = 1 + say \"x\"\n}\n",
        "scene Main {\n  say\n}\n",
    ] {
        let ds = reported(src);
        assert!(
            ds.iter().all(|d| d.code.name() != "D-WAIT-WITHOUT-AWAIT"),
            "{src}\n{ds:#?}"
        );
        assert!(!ds.is_empty(), "{src}");
    }
}

#[test]
#[ignore = "survey: prints D-ARG-COUNT remedies of std and payload calls"]
fn rv201_survey_arg_count() {
    for src in [
        "use std.grid\nactor A 8x8 {\n  grid.face(self, Dir.left, 3)\n}\nscene Main { }\n",
        "use std.grid\nactor A 8x8 {\n  grid.face(self)\n}\nscene Main { }\n",
        "union U { Hit(n: u8) }\nscene Main {\n  let u: U = .Hit(1, 2)\n}\n",
        "record R { a: u8 }\ntable t: R (a) {\n  X: 1\n}\nscene Main {\n  let r = R(a: 1, b: 2)\n}\n",
    ] {
        eprintln!("== {src}");
        for d in reported(src) {
            eprintln!("   {} {} | {:?}", d.code.name(), d.message, d.remedy);
        }
    }
}

#[test]
#[ignore = "survey: prints recursion, proc-waits and loop remedies"]
fn rv201_survey_waiting() {
    let cases = [
        "proc walk() {\n  walk()\n}\nscene Main { walk() }\n",
        "actor A 8x8 {\n  proc go() {\n    go()\n  }\n}\nactor B 8x8 {\n  proc go() { }\n  proc stay() {\n    go()\n  }\n}\nscene Main { }\n",
        "proc hurt(n: u8) {\n  wait 3\n}\nscene Main { hurt(1) }\n",
        "task t() { wait 1 }\nproc hurt() {\n  await t()\n}\nscene Main { hurt() }\n",
        "proc f() {\n  var a: bool = true\n  while a && // keep going\n    a {\n    a = false\n  }\n}\nscene Main { f() }\n",
    ];
    for src in cases {
        eprintln!("== {src}");
        for d in reported(src) {
            eprintln!(
                "   {} {} | {:?} @{}:{}",
                d.code.name(),
                d.message,
                d.remedy,
                d.primary.line,
                d.primary.col
            );
        }
    }
}

#[test]
#[ignore = "survey: prints D-UNKNOWN-NAME across positions"]
fn rv201_survey_nearest_positions() {
    let pre = "sfx jump\npicture title 160x144 from \"a.png\"\nevent Scored(n: u8)\nactor Ball 8x8 { }\npool balls: Ball[4]\nrecord Stats { hp: u8 }\nenum Mood { calm }\nproc step(n: u8) { }\ntask walk() { wait 1 }\nvar count: u8 = 0\nlet LIMIT: u8 = 3\nscene Play { wait 1 }\n";
    let cases = [
        "play jmp",
        "blit(titel, 0, 0)",
        "emit Scord(1)",
        "goto Ply",
        "let b = spawn Bll()",
        "stp(1)",
        "await wlk()",
        "cont = 1",
        "count = LIMT",
        "let s = Stat(hp: 1)",
        "let m: Mod = .calm",
        "let m = Moo.calm",
        "let k = ballz",
        "for b in bals { }",
        "var local_x: u8 = 0\n  local_y = 1",
        "var a: u9 = 0",
        "let t = Tru",
        "let q: Ball? = Nil",
        "let q = spawn Ball() into bals",
    ];
    for c in cases {
        let src = format!("{pre}scene Main {{\n  {c}\n}}\n");
        let ds = reported(&src);
        eprintln!("== {c}");
        for d in &ds {
            eprintln!(
                "   {} {} | {:?} fixes={}",
                d.code.name(),
                d.message,
                d.remedy,
                d.fixes.len()
            );
        }
    }
}

#[test]
#[ignore = "red probe: D-PROC-WAITS's remedy shows the call with no arguments"]
fn rv201_proc_waits_remedy_call_checks_when_followed() {
    let src = "proc hurt(n: u8) {\n  wait 3\n}\nscene Main { hurt(1) }\n";
    let d = one(src, "D-PROC-WAITS");
    let remedy = d.remedy.unwrap_or_default();
    assert!(!remedy.ends_with("await hurt()"), "{remedy}");
}

#[test]
#[ignore = "red probe: D-LOOP-UNBOUNDED's head keeps a line comment from inside the condition"]
fn rv201_loop_head_drops_comments() {
    let src = "proc f() {\n  var a: bool = true\n  while a && // keep going\n    a {\n    a = false\n  }\n}\nscene Main { f() }\n";
    let d = one(src, "D-LOOP-UNBOUNDED");
    let remedy = d.remedy.unwrap_or_default();
    assert!(!remedy.contains("//"), "{remedy}");
}
