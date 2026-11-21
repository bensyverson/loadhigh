//! Review rv216's probes of 6e19c1d6 and fb4bd107: D-FONT-MISSING-GLYPH
//! and D-FIXED-ROW-UNDECLARED carried into the code each scene runs, over
//! a walk shared by scenes of one box font or one fixed layer.

use ldh_ir::lir::{FontArt, FontArtGlyph};

use super::rv101_probes::all;

fn font(name: &str, keys: &str) -> FontArt {
    FontArt {
        name: name.to_owned(),
        glyphs: keys
            .chars()
            .map(|k| FontArtGlyph {
                key: k.to_string(),
                width: 8,
                rows: [0; 8],
            })
            .collect(),
    }
}

/// `talk` lacks Q and Z, `big` lacks Q and W (glyph_reach.rs's fonts).
fn fonts() -> Vec<FontArt> {
    vec![
        font("talk", "ABCDEFGHIJKLMNOPRSTUVWXY\u{25BC}"),
        font("big", "ABCDEFGHIJKLMNOPRSTUVXYZ\u{25B6}"),
    ]
}

const HEAD: &str = "game G { target: dmg, edition: 1, font: big }\nfont talk fixed from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\nvar lang: u8 = 0\n";

/// Each D-FONT-MISSING-GLYPH of `src` (after HEAD, 4 lines), as
/// `line:col message`; `src` must check.
fn missing(src: &str) -> Vec<String> {
    let src = format!("{HEAD}{src}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}\n{src}");
    ldh_check::missing_glyphs(&checked, &fonts())
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn boxed(body: &str) -> String {
    format!(
        "scene S {{\n  messages rows 4 at row 14 font talk\n{body}  loop {{ yield }}\n}}\nstart S\n"
    )
}

fn box_scene(name: &str, body: &str) -> String {
    format!(
        "scene {name} {{\n  messages rows 4 at row 14\n  wait 1\n{body}  loop {{ yield }}\n}}\n"
    )
}

// ---- glyphs: values the walk follows ---------------------------------------

#[test]
fn rv216_a_default_a_task_call_leaves_out_is_judged_in_the_box() {
    let src = format!(
        "task speak(s: text = \"QI\") {{\n  await say s\n}}\n{}",
        boxed("  await speak()\n")
    );
    assert_eq!(missing(&src), ["5:22 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn rv216_a_say_in_a_kind_a_kind_spawns_takes_the_box() {
    let src = format!(
        "actor B 8x8 {{\n  await say \"QI\"\n}}\nactor A 8x8 {{\n  spawn B(pos: (0, 0))\n  loop {{ yield }}\n}}\n{}",
        boxed("  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(missing(&src), ["6:13 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn rv216_a_say_in_a_par_and_a_race_arm_of_a_task_is_judged() {
    let src = format!(
        "task t() {{\n  par {{\n    await say \"QI\"\n  }} with {{\n    wait 1\n  }}\n  race {{\n    await say \"ZA\"\n  }} with {{\n    wait 9\n  }}\n}}\n{}",
        boxed("  await t()\n")
    );
    assert_eq!(
        missing(&src),
        [
            "7:15 'Q' (U+0051) is not in font talk",
            "12:15 'Z' (U+005A) is not in font talk",
        ]
    );
}

#[test]
fn rv216_a_scene_sharing_a_box_font_still_judges_its_own_kinds() {
    // S and T share the talk box; only T holds A. The shared walk must
    // still walk A's code for T.
    let src = "actor A 8x8 {\n  await say \"QI\"\n}\nscene S {\n  messages rows 4 at row 14 font talk\n  wait 1\n  goto T\n}\nscene T {\n  messages rows 4 at row 14 font talk\n  spawn A(pos: (0, 0))\n  loop { yield }\n}\nstart S\n";
    assert_eq!(missing(src), ["6:13 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn rv216_a_task_a_second_same_box_scene_alone_awaits_is_judged() {
    // S runs u; T (same box font) runs t: the shared Reach must not skip
    // t because S entered u.
    let src = "task t() {\n  await say \"QI\"\n}\ntask u() {\n  wait 1\n}\nscene S {\n  messages rows 4 at row 14 font talk\n  await u()\n  goto T\n}\nscene T {\n  messages rows 4 at row 14 font talk\n  await t()\n  loop { yield }\n}\nstart S\n";
    assert_eq!(missing(src), ["6:13 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn rv216_a_scene_with_messages_and_no_font_clause_takes_the_game_font() {
    // A box without `font` is the game font (big lacks W), the same key as
    // a scene with no box (Some(game)); a say in the plain scene's task
    // is judged in big too, as the interpreter draws it.
    let src = "task t() {\n  await say \"WI\"\n}\nscene S {\n  messages rows 4 at row 14\n  await t()\n  loop { yield }\n}\nstart S\n";
    assert_eq!(missing(src), ["6:13 'W' (U+0057) is not in font big"]);
}

/// A text a `fn` returns, said in a box: the doc (08 Revision 1221) lists
/// only a local, an owner's field and a hole as not followed.
#[test]
fn rv216_a_text_a_fn_returns_is_judged_where_it_is_said() {
    let src = format!(
        "fn name() -> text {{\n  return \"QI\"\n}}\n{}",
        boxed("  await say name()\n")
    );
    assert_eq!(missing(&src), ["6:10 'Q' (U+0051) is not in font talk"]);
}

/// A text a task picks from a let array through a parameter index is
/// judged (the array is a constant; only the index is the parameter).
#[test]
fn rv216_a_let_array_indexed_by_a_parameter_judges_every_element() {
    let src = format!(
        "let L = [\"HI\", \"QI\"]\ntask speak(i: u8) {{\n  await say L[i]\n}}\n{}",
        boxed("  await speak(0)\n")
    );
    assert_eq!(missing(&src), ["5:16 'Q' (U+0051) is not in font talk"]);
}

/// 08 Revision 1221 lists "both arms of an `if`" among what is judged.
#[test]
fn rv216_both_arms_of_an_if_a_let_holds_are_judged() {
    let src = format!(
        "let C: bool = true\nlet T = if C {{ \"OK\" }} else {{ \"QI\" }}\n{}",
        boxed("  await say T\n")
    );
    assert_eq!(missing(&src), ["6:30 'Q' (U+0051) is not in font talk"]);
}

/// The same, the `if` written in the say.
#[test]
fn rv216_both_arms_of_an_if_in_a_say_are_judged() {
    let src = boxed("  await say if lang == 0 { \"OK\" } else { \"QI\" }\n");
    assert_eq!(missing(&src), ["7:42 'Q' (U+0051) is not in font talk"]);
}

/// A chain of 40 `let`s each naming the one before: glyph_values.rs's
/// DEPTH (32) stops `shapes` before the literal, though the checker
/// accepts the chain, so the say's missing glyph is not reported.
#[test]
fn rv216_a_long_chain_of_let_aliases_is_followed_to_its_literal() {
    let mut src = String::from("let T0 = \"QI\"\n");
    for i in 1..=40 {
        src.push_str(&format!("let T{i} = T{}\n", i - 1));
    }
    src.push_str(&boxed("  await say T40\n"));
    assert_eq!(missing(&src), ["5:10 'Q' (U+0051) is not in font talk"]);
}

/// Fifteen links, inside DEPTH, are followed (the control for F3).
#[test]
fn rv216_a_short_chain_of_let_aliases_is_followed_to_its_literal() {
    let mut src = String::from("let T0 = \"QI\"\n");
    for i in 1..=15 {
        src.push_str(&format!("let T{i} = T{}\n", i - 1));
    }
    src.push_str(&boxed("  await say T15\n"));
    assert_eq!(missing(&src), ["5:10 'Q' (U+0051) is not in font talk"]);
}

/// A text picked by a `fn` from its two text parameters: the arguments
/// are returned, not drawn, so neither is judged.
#[test]
fn rv216_a_text_a_fn_picks_from_its_parameters_is_judged() {
    let src = format!(
        "fn pick(en: text, jp: text) -> text {{\n  if lang == 0 {{\n    return en\n  }}\n  return jp\n}}\n{}",
        boxed("  await say pick(\"HI\", \"QI\")\n")
    );
    assert_eq!(missing(&src), ["13:24 'Q' (U+0051) is not in font talk"]);
}

// ---- fixed rows ------------------------------------------------------------

/// A proc whose text is at row 3, run from an actor field's default: the
/// default runs at the spawn (ldh-lower field_defaults.rs), drawing on the
/// scene's fixed layer, which shows only rows 14 to 17.
#[test]
fn rv216_a_text_in_a_proc_an_actor_field_default_calls_is_refused() {
    let src = format!(
        "proc mark() -> u8 {{\n  text \"X\" at (0, 3)\n  return 1\n}}\nactor A 8x8 {{\n  n: u8 = mark()\n  loop {{ yield }}\n}}\n{}start S\n",
        box_scene("S", "  spawn A(pos: (0, 0))\n")
    );
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.contains("D-FIXED-ROW-UNDECLARED")),
        "{got:?}"
    );
}

/// The same proc run from a default the scene's own call leaves out: the
/// walk follows the default (reach.rs ▸ Calls), so this is refused.
#[test]
fn rv216_a_text_in_a_proc_a_left_out_record_default_calls_is_refused() {
    let src = format!(
        "proc mark() -> u8 {{\n  text \"X\" at (0, 3)\n  return 1\n}}\nrecord R {{ n: u8 = mark() }}\nvar g: u8 = 0\n{}start S\n",
        box_scene("S", "  g = R().n\n")
    );
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.contains("D-FIXED-ROW-UNDECLARED")),
        "{got:?}"
    );
}

#[test]
fn rv216_two_scenes_of_one_layer_each_reach_their_own_procs() {
    // S and T share rows; T alone calls b. b is refused naming T.
    let src = format!(
        "var g: u8 = 0\nproc a() {{\n  g = 1\n}}\nproc b() {{\n  text \"X\" at (0, 3)\n}}\n{}{}start S\n",
        box_scene("S", "  a()\n  on press a {\n    goto T\n  }\n"),
        box_scene("T", "  b()\n")
    );
    let got = all(&src);
    assert_eq!(
        got,
        [
            "t.ldh:6:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene T declares (rows 14 to 17), so it never shows"
        ]
    );
}

/// The same proc run from a scene field's default, computed at the
/// scene's start (ldh-lower field_defaults.rs).
#[test]
fn rv216_a_text_in_a_proc_a_scene_field_default_calls_is_refused() {
    let src = "proc mark() -> u8 {\n  text \"X\" at (0, 3)\n  return 1\n}\nscene S {\n  n: u8 = mark()\n  messages rows 4 at row 14\n  wait 1\n  loop { yield }\n}\nstart S\n";
    let got = all(src);
    assert!(
        got.iter().any(|d| d.contains("D-FIXED-ROW-UNDECLARED")),
        "{got:?}"
    );
}

// ---- the walk's cost -------------------------------------------------------

/// A diamond lattice of procs: each layer's two procs both call both of
/// the next layer's, 2^LAYERS paths to the last; a walk without a memo
/// takes them all.
#[test]
fn rv216_a_diamond_of_calls_is_walked_once_per_proc() {
    const LAYERS: usize = 30;
    let mut src = String::new();
    for i in 0..LAYERS {
        for side in ["l", "r"] {
            src.push_str(&format!(
                "proc {side}{i}() {{\n  l{n}()\n  r{n}()\n}}\n",
                n = i + 1
            ));
        }
    }
    for side in ["l", "r"] {
        src.push_str(&format!(
            "proc {side}{LAYERS}() {{\n  text \"X\" at (0, 3)\n}}\n"
        ));
    }
    src.push_str(&box_scene("S", "  l0()\n"));
    src.push_str("start S\n");
    let t = std::time::Instant::now();
    let got = all(&src);
    let took = t.elapsed();
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(took.as_secs() < 5, "took {took:?}");
}

// ---- gly73: what following a fn's result reaches ---------------------------

/// A chain of 6000 fns each returning the one before's text: settled
/// callees first, with no recursion (a stack overflow would abort).
#[test]
fn rv216_a_chain_of_6000_fns_returning_a_text_is_followed() {
    let mut src = String::from("fn f0() -> text {\n  return \"QI\"\n}\n");
    for i in 1..6000 {
        src.push_str(&format!(
            "fn f{i}() -> text {{\n  return f{}()\n}}\n",
            i - 1
        ));
    }
    src.push_str(&boxed("  await say f5999()\n"));
    let got = missing(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].ends_with("'Q' (U+0051) is not in font talk"),
        "{got:?}"
    );
}

/// A fn that returns its parameter, through a second fn, called with a
/// name that is a `let` alias.
#[test]
fn rv216_a_fn_returning_its_parameter_follows_the_argument_through_aliases() {
    let src = format!(
        "let A = \"QI\"\nlet B = A\nfn same(t: text) -> text {{\n  return t\n}}\nfn twice(t: text) -> text {{\n  return same(t)\n}}\n{}",
        boxed("  await say twice(B)\n")
    );
    assert_eq!(missing(&src), ["5:9 'Q' (U+0051) is not in font talk"]);
}

/// A fn that returns a text the font has reports nothing.
#[test]
fn rv216_a_fn_returning_a_text_the_font_has_reports_nothing() {
    let src = format!(
        "fn name() -> text {{\n  return \"HI\"\n}}\n{}",
        boxed("  await say name()\n")
    );
    assert_eq!(missing(&src), Vec::<String>::new());
}
