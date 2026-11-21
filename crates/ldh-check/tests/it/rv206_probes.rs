//! Review rv206's probes of the font rules (D-VARIABLE-FONT-FIXED-ONLY,
//! D-SPEED-FIXED-FONT), D-FONT-MISSING-GLYPH's walk and the checker's
//! D-ORDER (commits d7056d71 and 6e8993ca).

use ldh_ir::lir::{FontArt, FontArtGlyph};

const FONTS: &str = "font talk variable from \"assets/fonts/talk.yaff\"\nfont digits fixed from \"assets/fonts/digits.yaff\"\n";
const FIXED_ONLY: &str = "D-VARIABLE-FONT-FIXED-ONLY";
const SPEED: &str = "D-SPEED-FIXED-FONT";

fn diags_of(files: &[(&str, &str)]) -> Vec<ldh_diag::Diagnostic> {
    let parses: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &parses {
        assert!(p.errors().is_empty(), "{:?}", p.errors());
    }
    ldh_check::check(&parses).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    let src = format!("{FONTS}{src}");
    diags_of(&[("t.ldh", &src)])
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

fn count(got: &[String], code: &str) -> usize {
    got.iter()
        .filter(|c| c.starts_with(&format!("{code} ")))
        .count()
}

fn scene(settings: &str, body: &str) -> String {
    format!("var score: u16 = 0\nscene S {{\n{settings}{body}  loop {{ yield }}\n}}\nstart S\n")
}

// ---- the font rules in obvious variants -----------------------------------

#[test]
fn a_template_with_a_hole_in_a_variable_font_in_a_task_is_refused() {
    let src = format!(
        "task t() {{\n  text \"SCORE {{score}}\" at (1, 0) on bg font talk\n}}\n{}",
        scene("", "  await t()\n")
    );
    let got = codes(&src);
    assert_eq!(count(&got, FIXED_ONLY), 1, "{got:?}");
}

#[test]
fn a_speed_on_fixed_text_in_an_actors_handler_is_refused() {
    let src = format!(
        "actor A 8x8 {{\n  on press a {{\n    text \"PAUSE\" at (7, 8) on bg font digits speed 2\n  }}\n}}\n{}",
        scene("", "")
    );
    let got = codes(&src);
    assert_eq!(count(&got, SPEED), 1, "{got:?}");
}

#[test]
fn a_hud_row_text_nested_in_an_if_of_the_scene_script_is_judged() {
    let src = scene(
        "  hud bottom 2\n",
        "  if score == 0 {\n    text \"LIVES\" at (1, 16) font talk\n  }\n",
    );
    let got = codes(&src);
    assert_eq!(count(&got, FIXED_ONLY), 1, "{got:?}");
}

/// A variable game font is refused once at the manifest; a `text` with no
/// font clause and a speed draws in that variable font, so no
/// D-SPEED-FIXED-FONT.
#[test]
fn a_speed_on_text_in_a_variable_game_font_is_no_speed_refusal() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{}",
        scene("", "  text \"PAUSE\" at (7, 8) on bg speed 2\n")
    );
    let got = codes(&src);
    assert_eq!(count(&got, SPEED), 0, "{got:?}");
    assert_eq!(count(&got, FIXED_ONLY), 1, "{got:?}");
}

/// The cascade: under a variable game font, each clause-less template
/// with a hole is a second D-VARIABLE-FONT-FIXED-ONLY beside the
/// manifest's, for one mistake.
#[test]
fn a_variable_game_font_and_a_clauseless_template_report_how_many() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{}",
        scene("", "  text \"SCORE {score}\" at (1, 0) on bg\n")
    );
    let got = codes(&src);
    assert_eq!(count(&got, FIXED_ONLY), 1, "{got:?}");
}

/// Under a variable game font a clause-less HUD-row text adds no second
/// refusal; a text naming the variable font is still judged on its own.
#[test]
fn a_variable_game_font_judges_only_texts_that_name_a_font() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{}",
        scene(
            "  hud bottom 2\n",
            "  text \"LIVES\" at (1, 16)\n  text \"N {score}\" at (1, 0) on bg font talk\n"
        )
    );
    let got = codes(&src);
    assert_eq!(count(&got, FIXED_ONLY), 2, "{got:?}");
    assert!(
        got.iter().any(|g| g.contains("the hole {score}")),
        "{got:?}"
    );
    assert!(!got.iter().any(|g| g.contains("LIVES")), "{got:?}");
}

/// The font and the game manifest declared in another file of the game.
#[test]
fn fonts_and_the_manifest_in_another_file_are_seen() {
    let a = "var score: u16 = 0\nscene S {\n  text \"PAUSE\" at (7, 8) on bg speed 2\n  text \"P\" at (7, 9) on bg font talk speed 2\n  loop { yield }\n}\nstart S\n";
    let b = format!("game G {{ target: dmg, edition: 1, font: digits }}\n{FONTS}");
    let got: Vec<String> = diags_of(&[("a.ldh", a), ("b.ldh", &b)])
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert_eq!(count(&got, SPEED), 1, "{got:?}");
    assert!(got[0].contains("fixed font digits"), "{got:?}");
}

// ---- D-FONT-MISSING-GLYPH's walk -----------------------------------------

fn font(name: &str, keys: &[&str]) -> FontArt {
    FontArt {
        name: name.to_owned(),
        glyphs: keys
            .iter()
            .map(|k| FontArtGlyph {
                key: (*k).to_owned(),
                width: 8,
                rows: [0; 8],
            })
            .collect(),
    }
}

fn missing(src: &str, fonts: &[FontArt]) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}");
    ldh_check::missing_glyphs(&checked, fonts)
        .iter()
        .map(|d| format!("{}:{}", d.primary.line, d.message))
        .collect()
}

const TALK: &str = "font talk fixed from \"assets/fonts/talk.yaff\"\n";

fn talk() -> FontArt {
    font("talk", &["H", "I", "é"])
}

#[test]
fn a_say_nested_in_a_handlers_if_in_the_box_font_is_judged() {
    let src = format!(
        "{TALK}var n: u8 = 0\nscene S {{\n  messages rows 2 at row 16 font talk\n  on press a {{\n    if n == 0 {{\n      await say \"HI!\"\n    }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(
        missing(&src, &[talk()]),
        ["7:'!' (U+0021) is not in font talk"]
    );
}

#[test]
fn a_say_in_a_box_with_no_font_takes_the_declared_game_font() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{TALK}scene S {{\n  messages rows 2 at row 16\n  await say \"HI!\"\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(
        missing(&src, &[talk()]),
        ["5:'!' (U+0021) is not in font talk"]
    );
}

#[test]
fn a_center_in_a_proc_is_judged_in_the_game_font() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{TALK}proc p() {{\n  center(\"HI!\", 4)\n}}\nscene S {{\n  p()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(
        missing(&src, &[talk()]),
        ["4:'!' (U+0021) is not in font talk"]
    );
}

/// A base and a combining mark are one glyph after NFC (02 ▸ NFC).
#[test]
fn a_decomposed_letter_is_the_fonts_composed_glyph() {
    let src = format!(
        "{TALK}scene S {{\n  text \"He\\u{{301}}\" at (0, 0) on bg font talk\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert!(missing(&src, &[talk()]).is_empty());
}

/// A glyph that only a hole shows is not judged; a hole's text literal is
/// no literal of the statement.
#[test]
fn a_glyph_only_a_hole_shows_is_not_reported() {
    let src = format!(
        "{TALK}let L: text = \"!\"\nscene S {{\n  text \"H{{L}}\" at (0, 0) on bg font talk\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert!(missing(&src, &[talk()]).is_empty());
}

#[test]
fn a_menu_in_a_handler_is_judged_once_per_glyph() {
    let src = format!(
        "game G {{ target: dmg, edition: 1, font: talk }}\n{TALK}scene S {{\n  on press a {{\n    let c = await menu [\"HI!\", \"I!\"]\n  }}\n  center(\"!\", 4)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(
        missing(&src, &[talk()]),
        ["5:'!' (U+0021) is not in font talk"]
    );
}

// ---- D-ORDER --------------------------------------------------------------

fn order_of(src: &str) -> Vec<String> {
    diags_of(&[("t.ldh", src)])
        .iter()
        .filter(|d| d.code.name() == "D-ORDER")
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn a_local_var_after_the_script_is_no_field() {
    let src = "actor A 8x8 {\n  hp: u8 = 1\n  on press a { hp = 2 }\n  var t: u8 = 0\n  t = hp\n}\nscene S {\n  loop { yield }\n}\nstart S\n";
    assert!(order_of(src).is_empty(), "{:?}", order_of(src));
}

#[test]
fn a_scene_setting_after_a_handler_is_not_judged() {
    let src = "scene S {\n  n: u8 = 0\n  on press a { n = 1 }\n  hud top 1\n  loop { yield }\n}\nstart S\n";
    assert!(order_of(src).is_empty(), "{:?}", order_of(src));
}

/// Reported once, though a D-ORDER and a second diagnostic start at the
/// same place (gotcha 2026-11-11: dedup removes only adjacent twins).
#[test]
fn a_late_field_is_reported_once_beside_another_error_there() {
    let src = "scene S {\n  on press a { }\n  n: u8 = 300\n  loop { yield }\n}\nstart S\n";
    let all = diags_of(&[("t.ldh", src)]);
    let order: Vec<_> = all.iter().filter(|d| d.code.name() == "D-ORDER").collect();
    assert_eq!(order.len(), 1, "{all:?}");
}

// ---- the corpus -------------------------------------------------------------

fn ldh_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries {
        let p = e.unwrap().path();
        if p.is_dir() {
            ldh_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "ldh") {
            out.push(p);
        }
    }
}

/// No corpus program meets one of the four new codes in ldh check: the
/// example games, fixtures/programs and fixtures/parse (printed, since a
/// parse fixture need not check).
#[test]
fn no_corpus_program_meets_the_new_codes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let new = [
        "D-VARIABLE-FONT-FIXED-ONLY",
        "D-SPEED-FIXED-FONT",
        "D-FONT-MISSING-GLYPH",
        "D-ORDER",
    ];
    let mut games = Vec::new();
    ldh_files(&root.join("examples"), &mut games);
    ldh_files(&root.join("fixtures/programs"), &mut games);
    let mut parse = Vec::new();
    ldh_files(&root.join("fixtures/parse"), &mut parse);
    let mut found = Vec::new();
    let mut parse_found = Vec::new();
    for (list, out) in [(&games, &mut found), (&parse, &mut parse_found)] {
        for p in list.iter() {
            let text = std::fs::read_to_string(p).unwrap();
            let parses = [ldh_syntax::check(&p.display().to_string(), &text)];
            if !parses[0].errors().is_empty() {
                continue;
            }
            for d in ldh_check::check(&parses).diagnostics {
                if new.contains(&d.code.name()) {
                    out.push(format!(
                        "{}:{} {} {}",
                        p.display(),
                        d.primary.line,
                        d.code.name(),
                        d.message
                    ));
                }
            }
        }
    }
    eprintln!("fixtures/parse:\n{}", parse_found.join("\n"));
    assert!(games.len() > 15, "{}", games.len());
    assert!(found.is_empty(), "{}", found.join("\n"));
}
