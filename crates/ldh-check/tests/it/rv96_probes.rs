//! Review rv96: probes of the Forty-eighth round's stored templates, scene
//! fields through callables and the bare task's D-NO-RESULT (f35b3547).

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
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
    all(src)
        .iter()
        .map(|s| {
            s.split_whitespace()
                .nth(1)
                .unwrap_or("")
                .trim_end_matches(':')
                .to_owned()
        })
        .collect()
}

const DECLS: &str = "var atk: u8 = 3
var flag: bool = false
var said: text = \"\"
var xs: u8[4]
record Line { t: text, n: u8 = 0 }
proc set(t: text) { said = t }
fn same(t: text) -> text { return t }
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn refused_once(src: &str) {
    let got = codes(src);
    assert_eq!(
        got,
        ["D-TEMPLATE-HOLE-NOT-ADDRESSABLE"],
        "{src}\n{:#?}",
        all(src)
    );
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

// ---- stored templates: positions --------------------------------------

/// F3 (LOW): a record field default is named "a value", not its field,
/// while an actor's or scene's field default names its field (the module
/// doc promises "a field default's" place).
#[test]
fn t_record_field_default_names_its_field() {
    let got = all(&with("record R { t: text = \"{atk + 1}\" }\n"));
    assert!(
        got.len() == 1 && got[0].contains("template stored in t has"),
        "{got:#?}"
    );
}

/// A callable's parameter default is stored in that parameter when a call
/// leaves it out: named as its own place, not "a value" (chk5's finding on
/// F3).
#[test]
fn t_parameter_default_names_its_parameter() {
    for (item, word) in [
        ("proc p(t: text = \"{atk + 1}\") {\n}\n", "proc"),
        (
            "fn p(t: text = \"{atk + 1}\") -> u8 {\n  return 0\n}\n",
            "fn",
        ),
    ] {
        let got = all(&with(item));
        assert!(
            got.len() == 1
                && got[0].contains(&format!(
                    "template stored in the default of parameter t of {word} p has"
                )),
            "{got:#?}"
        );
    }
}

#[test]
fn t_record_field_default() {
    refused_once(&with("record R { t: text = \"{atk + 1}\" }\n"));
}

#[test]
fn t_actor_field_initializer() {
    refused_once(&with("actor A 8x8 { msg: text = \"{atk + 1}\" }\n"));
}

#[test]
fn t_scene_field_initializer() {
    refused_once(&with(
        "scene S {\n  msg: text = \"{atk + 1}\"\n  said = msg\n}\n",
    ));
}

#[test]
fn t_event_payload() {
    refused_once(&with(
        "event told(t: text)\nscene S {\n  on told(t) { said = t }\n  emit told(\"{atk + 1}\")\n  wait 1\n}\n",
    ));
}

#[test]
fn t_return_from_proc() {
    refused_once(&with(
        "proc mk() -> text {\n  return \"{atk + 1}\"\n}\nscene S {\n  said = mk()\n}\n",
    ));
}

#[test]
fn t_assignment_to_field_path() {
    refused_once(&with(
        "actor A 8x8 { msg: text = \"\" }\nscene S {\n  let a = spawn A(pos: (1, 1))\n  if let a { a.msg = \"{atk + 1}\" }\n}\n",
    ));
}

#[test]
fn t_nested_array_in_record_arg() {
    refused_once(&with(
        "record Ls { ts: text[2] }\nscene S {\n  let l = Ls(ts: [\"{atk + 1}\", \"b\"])\n  said = l.ts[0]\n}\n",
    ));
}

// ---- holes ----------------------------------------------------------------

#[test]
fn h_std_module_fn_qualified_has_no_address() {
    refused_once(&with(
        "use std.racer\nscene S {\n  let a = \"{racer.size(1)}\"\n  said = a\n}\n",
    ));
}

#[test]
fn h_std_module_fn_imported_has_no_address() {
    refused_once(&with(
        "use std.racer { size }\nscene S {\n  let a = \"{size(1)}\"\n  said = a\n}\n",
    ));
}

#[test]
fn h_builtin_fn_has_no_address() {
    refused_once(&with(
        "scene S {\n  let a = \"{abs(atk)}\"\n  said = a\n}\n",
    ));
}

/// Two causes, two diagnostics: negating an unsigned is refused anywhere,
/// and `-(atk as i16)` still has no address.
#[test]
fn h_negated_unsigned_name_is_two_causes() {
    assert_eq!(
        codes(&with("scene S {\n  let a = \"{-atk}\"\n  said = a\n}\n")),
        ["D-TEMPLATE-HOLE-NOT-ADDRESSABLE", "D-NEGATE-UNSIGNED"]
    );
}

#[test]
fn h_computed_index_has_no_address() {
    refused_once(&with(
        "scene S {\n  let a = \"{xs[atk + 1]}\"\n  said = a\n}\n",
    ));
}

#[test]
fn h_field_of_a_call_has_no_address() {
    refused_once(&with(
        "fn mk() -> Line { return Line(t: \"x\") }\nscene S {\n  let a = \"{mk().n}\"\n  said = a\n}\n",
    ));
}

#[test]
fn h_record_built_in_hole_has_no_address() {
    refused_once(&with(
        "scene S {\n  let a = \"{Line(t: said).n}\"\n  said = a\n}\n",
    ));
}

// ---- shown: no false refusal ----------------------------------------------

#[test]
fn s_paren_say_and_text_at() {
    clean(&with(
        "scene S {\n  await say (\"{atk + 1}\")\n  text (\"{atk + 2}\") at (1, 1)\n  let c = await menu [(\"A {atk + 3}\"), \"B\"]\n}\n",
    ));
}

#[test]
fn s_say_with_speed() {
    clean(&with("scene S {\n  await say \"{atk + 1}\" speed 2\n}\n"));
}

#[test]
fn s_menu_with_options() {
    clean(&with(
        "scene S {\n  let c = await menu [\"A {atk + 3}\", \"B\"] at (1, 1) wrap\n}\n",
    ));
}

#[test]
fn s_addressable_holes_in_actor_and_record_defaults() {
    clean(&with(
        "record R { t: text = \"{atk} {xs[1]}\" }\nactor A 8x8 { msg: text = \"{said}\" }\n",
    ));
}

// ---- scene fields ---------------------------------------------------------

const SCENES: &str = "scene Level {
  won: bool = false
  wait 1
}
";

#[test]
fn f_scene_awaits_task_naming_another_scenes_field() {
    let src = format!(
        "{SCENES}task tick() {{\n  Level.won = true\n  wait 1\n}}\nscene Bonus {{\n  await tick()\n}}\n"
    );
    assert_eq!(codes(&src), ["D-SCENE-NOT-CURRENT"], "{:#?}", all(&src));
}

#[test]
fn f_scene_field_default_calls_fn() {
    let src = format!(
        "{SCENES}fn seen() -> bool {{\n  return Level.won\n}}\nscene Bonus {{\n  b: bool = seen()\n  wait 1\n}}\n"
    );
    assert_eq!(codes(&src), ["D-SCENE-NOT-CURRENT"], "{:#?}", all(&src));
}

#[test]
fn f_scene_names_another_scenes_map_through_fn() {
    let src = "scene Level {\n  map lv\n  wait 1\n}\nfn m() -> map {\n  return Level.map\n}\nscene Bonus {\n  let k = m()\n  wait 1\n}\n";
    let got = all(src);
    assert!(
        got.iter().any(|d| d.contains("D-SCENE-NOT-CURRENT")),
        "{got:#?}"
    );
}

#[test]
fn f_actor_field_default_calls_fn() {
    let src = format!(
        "{SCENES}fn seen() -> bool {{\n  return Level.won\n}}\nactor Coin 8x8 {{\n  b: bool = seen()\n}}\nscene Bonus {{\n  spawn Coin(pos: (8, 8))\n  wait 1\n}}\n"
    );
    assert_eq!(codes(&src), ["D-SCENE-NOT-CURRENT"], "{:#?}", all(&src));
}

#[test]
fn f_three_levels_deep_in_a_hole() {
    let src = format!(
        "{SCENES}fn a() -> bool {{\n  return b()\n}}\nfn b() -> bool {{\n  return c()\n}}\nfn c() -> bool {{\n  return Level.won\n}}\nscene Bonus {{\n  await say \"{{a()}}\"\n}}\n"
    );
    assert_eq!(codes(&src), ["D-SCENE-NOT-CURRENT"], "{:#?}", all(&src));
}

#[test]
fn f_recursion_terminates() {
    let src = format!(
        "{SCENES}proc a() {{\n  b()\n}}\nproc b() {{\n  a()\n  Level.won = true\n}}\nproc c() {{\n  c()\n}}\nscene Bonus {{\n  a()\n  c()\n}}\n"
    );
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.contains("D-SCENE-NOT-CURRENT")),
        "{got:#?}"
    );
}

/// F2 (LOW): with mutual recursion, whether D-SCENE-NOT-CURRENT is given
/// beside D-RECURSION depends on the order `callable_names` walks a
/// HashMap's keys (scene_current_calls.rs): the cycle is cut at whichever
/// callable is opened first, and the cut callee's partial set is cached.
/// The same program checked repeatedly gives different diagnostics.
#[test]
fn f_mutual_recursion_is_deterministic() {
    let src = format!(
        "{SCENES}proc a() {{\n  b()\n  Level.won = true\n}}\nproc b() {{\n  a()\n}}\nscene Bonus {{\n  b()\n}}\n"
    );
    let first = all(&src);
    // And right: `b` calls `a`, which names Level.won, wherever the cycle
    // is entered.
    assert!(
        first.iter().any(|d| d.contains("D-SCENE-NOT-CURRENT")),
        "{first:#?}"
    );
    for _ in 0..40 {
        assert_eq!(all(&src), first);
    }
}

#[test]
fn f_scene_names_own_field_qualified() {
    clean("scene Level {\n  won: bool = false\n  Level.won = true\n  wait 1\n}\n");
}

// ---- bare task ------------------------------------------------------------

const TASKS: &str = "var g: u8 = 0
task t() {
  wait 1
}
task u(n: u8) {
  wait 1
}
";

fn one(src: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
}

#[test]
fn b_condition() {
    one(&format!("{TASKS}scene S {{\n  if t() {{ g = 1 }}\n}}\n"));
}

#[test]
fn b_argument_of_awaited_task() {
    one(&format!("{TASKS}scene S {{\n  await u(t())\n}}\n"));
}

#[test]
fn b_stored_hole() {
    one(&format!(
        "{TASKS}scene S {{\n  let a = \"{{t()}}\"\n  wait 1\n}}\n"
    ));
}

#[test]
fn b_text_at_hole() {
    one(&format!(
        "{TASKS}scene S {{\n  text \"{{t()}}\" at (1, 1)\n  wait 1\n}}\n"
    ));
}

#[test]
fn b_in_fn() {
    let src = format!(
        "{TASKS}fn f() -> u8 {{\n  let x = t()\n  return 1\n}}\nscene S {{\n  g = f()\n}}\n"
    );
    eprintln!("{:#?}", all(&src));
}

#[test]
fn b_in_proc_value() {
    one(&format!(
        "{TASKS}proc p() {{\n  g = t()\n}}\nscene S {{\n  p()\n}}\n"
    ));
}

#[test]
fn b_return_value() {
    let src =
        format!("{TASKS}task w() {{\n  wait 1\n  return t()\n}}\nscene S {{\n  await w()\n}}\n");
    eprintln!("{:#?}", all(&src));
}

#[test]
fn b_while_condition() {
    one(&format!(
        "{TASKS}scene S {{\n  while t() {{ wait 1 }}\n}}\n"
    ));
}

// ---- second round -----------------------------------------------------

#[test]
fn h_negated_signed_name_has_no_address() {
    refused_once(&with(
        "var s: i8 = 1\nscene S {\n  let a = \"{-s}\"\n  said = a\n}\n",
    ));
}

/// SUSPECTED S1 (pre-existing): a table cell's string is never parsed as
/// a template (assets.rs ▸ cell bumps its tokens), so its holes are
/// neither resolved nor judged: `{nosuch + 1}` checks clean.
#[test]
#[ignore = "rv96 S1, question 522: whether a table cell may hold a template is unstated; its holes are unchecked"]
fn t_table_cell_hole_is_never_checked() {
    let src = with(
        "table lines: Line (t, n) {\n  A: \"{nosuch + 1}\" 1\n}\nscene S {\n  said = lines.A.t\n}\n",
    );
    assert!(!all(&src).is_empty(), "{:#?}", all(&src));
}

/// SUSPECTED S2: a top-level var's initializer runs when no scene is
/// current, yet naming a scene's field there, directly or through a fn,
/// checks clean (03 ▸ Naming a scene's field does not name this place).
#[test]
#[ignore = "rv96 S2, question 523: whether a top-level var initializer may name a scene field is unstated"]
fn f_global_initializer_names_a_scene_field() {
    let direct = format!("{SCENES}var g: bool = Level.won\n");
    let via =
        format!("{SCENES}fn seen() -> bool {{\n  return Level.won\n}}\nvar g: bool = seen()\n");
    assert_eq!(
        codes(&direct),
        ["D-SCENE-NOT-CURRENT"],
        "{:#?}",
        all(&direct)
    );
    assert_eq!(codes(&via), ["D-SCENE-NOT-CURRENT"], "{:#?}", all(&via));
}

#[test]
fn f_proc_called_only_from_test_and_from_owner_scene() {
    clean(
        "scene Level {\n  won: bool = false\n  win()\n}\nproc win() {\n  Level.won = true\n}\nscene Bonus {\n  wait 1\n}\ntest T \"x\" in Bonus {\n  win()\n}\n",
    );
}

#[test]
fn f_scene_reaches_task_through_race() {
    let src = format!(
        "{SCENES}task tick() {{\n  Level.won = true\n  wait 1\n}}\nscene Bonus {{\n  race {{\n    await tick()\n  }} with {{\n    wait 3\n  }}\n}}\n"
    );
    eprintln!("RACE {:#?}", all(&src));
}

#[test]
fn n_none_arm_on_shadowing_optional_after_wait() {
    let src = "actor Ball 8x8 { }\nvar b: Ball? = none\nvar c: Ball? = none\nscene S {\n  if let b {\n    wait 1\n    let b = c\n    match b {\n      none => { wait 1 }\n      _ => { wait 1 }\n    }\n  }\n}\n";
    eprintln!("SHADOW {:#?}", all(src));
}

#[test]
fn n_none_arm_on_rewaited_unwrapped_once() {
    let src = "actor Ball 8x8 { }\nvar b: Ball? = none\nscene S {\n  if let b {\n    wait 1\n    match b {\n      none => { wait 1 }\n      _ => { wait 1 }\n    }\n  }\n}\n";
    eprintln!("REWAIT {:#?}", all(src));
}

// ---- linearity (timing printed, not asserted) -------------------------

fn chain(n: usize) -> String {
    let mut s = String::from("scene Level {\n  won: bool = false\n  wait 1\n}\n");
    for i in 0..n {
        s.push_str(&format!("proc p{i}() {{\n  p{}()\n}}\n", i + 1));
    }
    s.push_str(&format!("proc p{n}() {{\n  Level.won = true\n}}\n"));
    s.push_str("scene Bonus {\n");
    for i in 0..n {
        s.push_str(&format!("  p{i}()\n"));
    }
    s.push_str("}\n");
    s
}

fn templates(n: usize) -> String {
    let mut s = String::from("var atk: u8 = 0\nproc set(t: text) { atk = 0 }\nscene S {\n");
    for i in 0..n {
        s.push_str(&format!(
            "  set(\"{{atk}} {i}\")\n  let a{i} = [\"{{atk}}\", \"x\"]\n"
        ));
    }
    s.push_str("}\n");
    s
}

fn time(src: &str) -> (u128, usize) {
    let t = std::time::Instant::now();
    let parse = ldh_syntax::check("t.ldh", src);
    let d = ldh_check::check(&[parse]).diagnostics.len();
    (t.elapsed().as_millis(), d)
}

/// The scene-field pass over a chain of calls and the stored-template pass
/// grow linearly: four times the input takes at most eight times as long
/// (a quadratic pass would take sixteen).
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_rv96_linearity() {
    let mut first = None;
    for n in [1000, 2000, 4000] {
        let c = chain(n);
        let (chain_ms, _) = time(&c);
        eprintln!("chain {n}: {chain_ms}");
        eprintln!(
            "chain base {n}: {:?}",
            time(&c.replace("Level.won = true", "wait 0"))
        );
        let t = templates(n);
        let (templates_ms, _) = time(&t);
        eprintln!("templates {n}: {templates_ms}");
        eprintln!("templates base {n}: {:?}", time(&t.replace("{atk}", "a")));
        match first {
            None => first = Some((chain_ms.max(20), templates_ms.max(20))),
            Some((c0, t0)) if n == 4000 => {
                assert!(
                    chain_ms <= c0 * 8,
                    "chain: {c0} ms at 1000, {chain_ms} at 4000"
                );
                assert!(
                    templates_ms <= t0 * 8,
                    "templates: {t0} ms at 1000, {templates_ms} at 4000"
                );
            }
            Some(_) => {}
        }
    }
}
