//! Review rv228's probes of D-CUT-BODY-WAITS (commit 31d00c5c, leaf
//! `LbGp2x`; 08 Revision 1363). The author's tests pin the four forms the
//! rv221 probes found and a handler; these walk every item kind and every
//! nesting position a waiting statement can be written in, and pin the
//! bodies the rule must leave clean.

const HEAD: &str = "game T { target: dmg, edition: 1 }\nvar m: u8 = 0\nvar n: u8 = 0\n";

/// Every diagnostic of `src` as `CODE :line message`.
fn report(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let files = vec![parse];
    let checked = ldh_check::check(&files);
    checked
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

/// Only the D-CUT-BODY-WAITS diagnostics, as `:line message`.
fn cut_waits(src: &str) -> Vec<String> {
    report(src)
        .into_iter()
        .filter_map(|d| d.strip_prefix("D-CUT-BODY-WAITS ").map(str::to_owned))
        .collect()
}

/// The 1-based line of the first line of `src` holding `needle`.
fn line_of(src: &str, needle: &str) -> u32 {
    src.lines()
        .position(|l| l.contains(needle))
        .map(|i| i as u32 + 1)
        .unwrap_or_else(|| panic!("{needle:?} is not in:\n{src}"))
}

/// A scene whose cut body holds `body`, so the body is line 6 and up.
fn scene(body: &str) -> String {
    format!("{HEAD}scene S {{\n  cut {{\n    {body}\n  }}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// The same cut body, but this program must check with no error at all.
#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

/// The one D-CUT-BODY-WAITS of `src`, its line and message.
#[track_caller]
fn only(src: &str, line: u32, message: &str) {
    assert_eq!(
        cut_waits(src),
        [format!(":{line} {message}")],
        "{src}\n{:?}",
        report(src)
    );
}

const WAITS: &str = "waits, and a cut body is a proc body, which never waits";
/// 08's second wording for a race or par that holds no wait (review rv228
/// F1; review rv231 F2): it runs on the tick's walk, and a cut body runs
/// between ticks.
const NO_TICKS: &str = "cannot run between ticks: a race or par runs on the tick's walk, and a cut body runs between ticks";

// ---- every waiting form, in a scene's own trail ---------------------------

#[test]
fn rv228_every_form_in_a_scene_cut_body_is_refused_at_the_statement() {
    for (body, head, tail) in [
        ("wait 1", "wait 1", WAITS),
        ("wait until m > 0", "wait until m > 0", WAITS),
        ("wait press a", "wait press a", WAITS),
        ("yield", "yield", WAITS),
        ("await t()", "await t()", WAITS),
        ("cut { m = 1 }", "cut", WAITS),
        ("cut fade 2 { m = 1 }", "cut fade 2", WAITS),
        ("race { wait 2 } with { wait 3 }", "race", WAITS),
        ("par { wait 2 } with { wait 3 }", "par", WAITS),
        ("race { m = 1 } with { m = 2 }", "race", NO_TICKS),
        ("par { m = 1 } with { m = 2 }", "par", NO_TICKS),
    ] {
        let src = format!(
            "{HEAD}task t() {{\n  wait 1\n}}\nscene S {{\n  cut {{\n    {body}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        let line = line_of(&src, &format!("    {body}"));
        let got = cut_waits(&src);
        assert_eq!(
            got[0],
            format!(":{line} {head} in the cut body in scene S {tail}"),
            "{body}:\n{:?}",
            report(&src)
        );
    }
}

// ---- every item kind -------------------------------------------------------

#[test]
fn rv228_a_cut_that_waits_in_an_actors_script_is_refused() {
    let src = format!(
        "{HEAD}actor A 8x8 {{\n  cut {{\n    wait 1\n  }}\n  loop {{ yield }}\n}}\nscene S {{\n  spawn A\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let line = line_of(&src, "wait 1");
    only(
        &src,
        line,
        &format!("wait 1 in the cut body in actor A {WAITS}"),
    );
}

#[test]
fn rv228_a_cut_that_waits_in_a_handler_is_refused() {
    let src = format!(
        "{HEAD}actor A 8x8 {{\n  on press a {{\n    cut {{\n      wait 1\n    }}\n  }}\n}}\nscene S {{\n  spawn A\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let line = line_of(&src, "wait 1");
    only(
        &src,
        line,
        &format!("wait 1 in the cut body in actor A {WAITS}"),
    );
}

#[test]
fn rv228_a_cut_that_waits_in_a_task_is_refused() {
    let src = format!(
        "{HEAD}task t() {{\n  cut {{\n    wait 1\n  }}\n}}\nscene S {{\n  await t()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let line = line_of(&src, "wait 1");
    only(
        &src,
        line,
        &format!("wait 1 in the cut body in task t {WAITS}"),
    );
}

/// A `proc` may not hold a `cut` at all (D-PROC-WAITS), but the new rule
/// must still name the wait written in one, so no position is silent.
#[test]
fn rv228_a_cut_that_waits_in_a_proc_is_refused_by_the_wait_too() {
    let src = format!(
        "{HEAD}proc p() {{\n  cut {{\n    wait 1\n  }}\n}}\nscene S {{\n  p()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let got = cut_waits(&src);
    assert_eq!(got.len(), 1, "{:?}", report(&src));
    assert!(
        got[0].contains("wait 1 in the cut body in proc p"),
        "{got:?}"
    );
}

/// A test body is an item too, and its parser takes any statement.
#[test]
fn rv228_a_cut_that_waits_in_a_test_body_is_refused() {
    let src = format!(
        "{HEAD}scene S {{\n  loop {{ yield }}\n}}\nstart S\ntest T1 \"a cut in a test\" {{\n  cut {{\n    wait 1\n  }}\n}}\n"
    );
    let got = cut_waits(&src);
    assert_eq!(got.len(), 1, "{:?}", report(&src));
    assert!(
        got[0].contains("wait 1 in the cut body in test T1"),
        "{got:?}"
    );
}

// ---- every nesting position inside a cut body -----------------------------

#[test]
fn rv228_a_wait_in_every_nested_position_is_refused() {
    for body in [
        "if m > 0 { wait 1 }",
        "if m > 0 { m = 1 } else { wait 1 }",
        "while m < 1 max 2 { wait 1 }",
        "loop { wait 1 }",
        "repeat 2 { wait 1 }",
        "for i in 0..2 { wait 1 }",
        "match m {\n      1 => { wait 1 }\n      _ => { m = 1 }\n    }",
        "guard m > 0 else { wait 1 }",
        "suspend others { wait 1 }",
        "allow tear { wait 1 }",
    ] {
        let src = scene(body);
        // The wait itself, wherever in `body` it stands: a multi-line body's
        // first line is not the wait's.
        let line = line_of(&src, "wait 1");
        let got = cut_waits(&src);
        assert_eq!(got.len(), 1, "{body}:\n{:?}", report(&src));
        assert!(
            got[0].starts_with(&format!(":{line} wait 1 in the cut body in scene S")),
            "{body}: {got:?}"
        );
    }
}

#[test]
fn rv228_an_await_bound_in_the_body_is_refused_in_var_and_assignment_too() {
    for body in [
        "var v = await t()",
        "n = await t()",
        "let v: u8 = await t()",
    ] {
        let src = format!(
            "{HEAD}task t() -> u8 {{\n  wait 1\n  return 2\n}}\nscene S {{\n  cut {{\n    {body}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        let line = line_of(&src, body);
        let got = cut_waits(&src);
        assert_eq!(got.len(), 1, "{body}:\n{:?}", report(&src));
        assert!(
            got[0].starts_with(&format!(":{line} await t() in the cut body")),
            "{got:?}"
        );
    }
}

/// A `spawn`'s `else` body is a block inside the cut body.
#[test]
fn rv228_a_wait_in_a_spawns_else_is_refused() {
    let src = format!(
        "{HEAD}actor A 8x8 {{\n  loop {{ yield }}\n}}\nscene S {{\n  cut {{\n    let a = spawn A else {{ wait 1 }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let line = line_of(&src, "let a = spawn");
    let got = cut_waits(&src);
    assert_eq!(got.len(), 1, "{:?}", report(&src));
    assert!(
        got[0].starts_with(&format!(":{line} wait 1 in the cut body")),
        "{got:?}"
    );
}

/// The finally of a race in a body: the race is refused, and its waits are
/// each named too.
#[test]
fn rv228_a_race_finallys_wait_is_named() {
    let body = "race { wait 2 } with { m = 1 } finally { wait 1 }";
    let src = scene(body);
    let line = line_of(&src, body);
    let got = cut_waits(&src);
    assert_eq!(got.len(), 3, "{:?}", report(&src));
    assert!(
        got.iter()
            .any(|d| d.starts_with(&format!(":{line} wait 1 in the cut body"))),
        "{got:?}"
    );
}

/// A nested cut's own body keeps the flag: the inner `wait` is in a cut
/// body too, and the inner `cut` is refused.
#[test]
fn rv228_a_nested_cuts_wait_is_named_as_well() {
    let src = scene("cut {\n      wait 1\n    }");
    let got = cut_waits(&src);
    let cut_line = line_of(&src, "    cut {");
    let wait_line = line_of(&src, "wait 1");
    assert_eq!(got.len(), 2, "{:?}", report(&src));
    assert!(
        got[0].starts_with(&format!(":{cut_line} cut in the cut body")),
        "{got:?}"
    );
    assert!(
        got[1].starts_with(&format!(":{wait_line} wait 1 in the cut body")),
        "{got:?}"
    );
}

// ---- over-broad refusals: bodies the rule must leave alone -----------------

const FONT: &str = "font big fixed from \"assets/fonts/big.yaff\"\n";
const VFONT: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\n";

#[test]
fn rv228_a_fixed_font_text_in_a_cut_body_is_clean() {
    let src = format!(
        "{FONT}{HEAD}scene S {{\n  cut {{\n    text \"a\" at (0, 0) font big\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    clean(&src);
}

#[test]
fn rv228_a_suspend_with_no_wait_in_it_is_clean() {
    let src = scene("suspend others { m = 1 }");
    clean(&src);
}

#[test]
fn rv228_control_flow_with_no_wait_is_clean() {
    for body in [
        "if m > 0 { m = 1 } else { m = 2 }",
        "while m < 1 max 2 { m += 1 }",
        "repeat 2 { m += 1 }",
        "for i in 0..2 { m += i }",
        "match m {\n      1 => { m = 2 }\n      _ => { m = 1 }\n    }",
        "guard m > 0 else { return }",
        "return",
        "goto T",
    ] {
        let src = scene(body).replace("start S", "start S\nscene T {\n  loop { yield }\n}");
        clean(&src);
    }
}

#[test]
fn rv228_a_wait_beside_the_cut_or_outside_it_is_clean() {
    let src = format!(
        "{HEAD}scene S {{\n  wait 1\n  cut {{\n    m = 1\n  }}\n  wait 2\n  loop {{ yield }}\n}}\nstart S\n"
    );
    clean(&src);
}

/// The rule is not scoped to a task or a trail: an actor's script cut that
/// holds a wait gets the actor's label and one report.
#[test]
fn rv228_the_label_names_the_item_that_holds_the_cut() {
    for (item, want) in [
        (
            "scene S {\n  cut {\n    wait 1\n  }\n  loop { yield }\n}\nstart S\n",
            "scene S",
        ),
        (
            "task t() {\n  cut {\n    wait 1\n  }\n}\nscene S {\n  await t()\n  loop { yield }\n}\nstart S\n",
            "task t",
        ),
    ] {
        let src = format!("{HEAD}{item}");
        assert!(
            cut_waits(&src)[0].contains(&format!("in {want} ")),
            "{:?}",
            cut_waits(&src)
        );
    }
}

/// A variable-font `text` nested in a block is still D-VARIABLE-FONT-NO-WAIT's
/// alone: the new rule never names it, wherever it stands in the body.
#[test]
fn rv228_a_nested_variable_font_text_gets_no_cut_body_report() {
    let src = format!(
        "{VFONT}{HEAD}scene S {{\n  cut {{\n    if m > 0 {{\n      text \"a\" at (0, 0) font talk\n    }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let reports = report(&src);
    assert!(
        !reports.iter().any(|d| d.starts_with("D-CUT-BODY-WAITS")),
        "{reports:?}"
    );
    assert_eq!(
        reports
            .iter()
            .filter(|d| d.starts_with("D-VARIABLE-FONT-NO-WAIT"))
            .count(),
        1,
        "{reports:?}"
    );
}

/// A wait in a sibling of a cut is not in its body: the flag does not
/// leak past the block, whether the sibling is before it, after it, or a
/// handler of the same scene or actor.
#[test]
fn rv228_the_cut_body_flag_does_not_leak_to_a_sibling() {
    for src in [
        format!(
            "{HEAD}scene S {{\n  wait 1\n  cut {{\n    m = 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        format!(
            "{HEAD}scene S {{\n  cut {{\n    m = 1\n  }}\n  wait 1\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        format!(
            "{HEAD}scene S {{\n  cut {{\n    m = 1\n  }}\n  loop {{ yield }}\n}}\nstart S\ntest T1 \"a wait after the cut\" in S {{\n  tick 1\n}}\n"
        ),
        format!(
            "{HEAD}actor A 8x8 {{\n  cut {{\n    m = 1\n  }}\n  on press a {{\n    yield\n  }}\n}}\nscene S {{\n  spawn A\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    ] {
        assert_eq!(
            cut_waits(&src),
            Vec::<String>::new(),
            "{src}\n{:?}",
            report(&src)
        );
    }
}

/// The message names the statement, not its trailing comment.
#[test]
fn rv228_the_message_stops_at_a_trailing_comment() {
    let src = scene("wait 1   // one frame, then the rest");
    let got = cut_waits(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].ends_with("wait 1 in the cut body in scene S waits, and a cut body is a proc body, which never waits"),
        "{got:?}"
    );
}
