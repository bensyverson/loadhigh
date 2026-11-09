//! Rulings ▸ Twenty-third round (2026-11-09; leaf SILAmL), as
//! scripts/test_ldh_grammar_check.py ▸ TwentyThirdRound pins them for the
//! Python checker, at the same positions: keywords are whole words; a
//! contextual keyword where what it begins could start is the keyword, and
//! written as a name there it is D-KEYWORD-AS-NAME; after a button set,
//! `start` is the Start button; and every syntax error is a coded
//! diagnostic, D-SYNTAX when no other code names it.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::check;

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

fn describe(errors: &[Diagnostic]) -> Vec<String> {
    errors
        .iter()
        .map(|d| {
            format!(
                "{}:{}: {}: {}; {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The first error has `code` at `line`:`col`; returns it.
fn first(src: &str, code: Code, line: u32, col: u32) -> Diagnostic {
    let errs = errors(src);
    let d = errs
        .first()
        .unwrap_or_else(|| panic!("{src:?} was accepted"));
    assert_eq!(
        (d.code, d.primary.line, d.primary.col),
        (code, line, col),
        "{src:?}: {:?}",
        describe(&errs)
    );
    d.clone()
}

fn assert_parses(src: &str) {
    let errs = errors(src);
    assert!(errs.is_empty(), "{src:?}: {:?}", describe(&errs));
}

// ---- 1. Keywords are whole words ---------------------------------------

/// Green on its first run: the lexer already read whole words.
#[test]
fn a_word_that_begins_with_a_keyword_is_not_split() {
    for src in [
        "variable: u8 = 0\n",
        "gameboy { target: dmg }\n",
        "letx = 1\n",
        "fnf() { }\n",
    ] {
        first(src, Code::Syntax, 1, 1);
    }
}

/// Guard.
#[test]
fn names_that_begin_with_keywords_still_parse() {
    assert_parses(
        "var variable: u8 = 0\nvar gameboy: u8 = 0\nproc f() {\n  anim walking\n  letter = variable + gameboy\n  wait pressed_count\n}\n",
    );
}

// ---- 2. A contextual keyword where its statement could begin -----------

#[test]
fn a_contextual_keyword_as_a_variable_at_a_statement_start_is_named() {
    let d = first("proc f() {\n  anim = 3\n}\n", Code::KeywordAsName, 2, 3);
    assert_eq!(d.message, "anim starts an anim statement here");
    let d = first("scene S {\n  allow += 1\n}\n", Code::KeywordAsName, 2, 3);
    assert_eq!(d.remedy.as_deref(), Some("rename the variable"));
}

#[test]
fn assigning_anim_points_at_the_anim_statement() {
    let d = first(
        "actor A 8x8 {\n  every frame { anim = hero.run }\n}\n",
        Code::KeywordAsName,
        2,
        17,
    );
    assert!(
        d.remedy
            .as_deref()
            .is_some_and(|r| r.contains("write anim NAME, without =")),
        "{:?}",
        d.remedy
    );
}

#[test]
fn a_contextual_keyword_called_after_await_is_named() {
    let d = first(
        "proc f() {\n  await fade(x)\n}\n",
        Code::KeywordAsName,
        2,
        9,
    );
    assert_eq!(d.remedy.as_deref(), Some("rename the task"));
    first(
        "proc f() {\n  let r = await dialog.show()\n}\n",
        Code::KeywordAsName,
        2,
        17,
    );
    // The keyword reading wins even where the rest parses: a dialog showing (1).
    assert_parses("proc f() {\n  await dialog(1)\n}\n");
}

#[test]
fn a_contextual_keyword_as_a_field_or_a_call_is_named() {
    let d = first(
        "actor A 8x8 {\n  anim: u8 = 0\n}\n",
        Code::KeywordAsName,
        2,
        3,
    );
    assert_eq!(d.remedy.as_deref(), Some("rename the field"));
    let d = first("scene S {\n  anim(2)\n}\n", Code::KeywordAsName, 2, 3);
    assert_eq!(d.remedy.as_deref(), Some("rename the proc"));
}

#[test]
fn a_test_statement_word_as_a_name_in_a_test_is_named() {
    for word in ["hold", "tick", "set", "expect", "screen", "power_cycle"] {
        first(
            &format!("test T \"t\" {{\n  {word} = 2\n}}\n"),
            Code::KeywordAsName,
            2,
            3,
        );
    }
}

#[test]
fn a_button_wait_word_as_a_name_is_named() {
    first(
        "proc f() {\n  wait press + 1\n}\n",
        Code::KeywordAsName,
        2,
        8,
    );
}

/// Guard: a word or number after the keyword means the statement went wrong.
#[test]
fn a_malformed_statement_is_not_called_a_name() {
    for src in [
        "proc f() {\n  anim 3\n}\n",
        "proc f() {\n  allow tears { }\n}\n",
        "proc f() {\n  await fade sideways 8\n}\n",
        "proc f() {\n  wait press x\n}\n",
    ] {
        let errs = errors(src);
        assert!(!errs.is_empty(), "{src:?} was accepted");
        assert!(
            errs.iter().all(|d| d.code == Code::Syntax),
            "{src:?}: {:?}",
            describe(&errs)
        );
    }
}

/// Guard: only where the statement could begin is the word the keyword.
#[test]
fn contextual_keywords_stay_names_elsewhere() {
    assert_parses(
        "proc f() {\n  let anim = 3\n  x = anim + allow\n  hold = fade(dialog)\n  await step(anim)\n}\n",
    );
    assert_parses(
        "proc f() {\n  anim walk\n  anim none\n  allow tear { }\n  await fade in 8\n  wait press a\n}\ntest T \"t\" {\n  tick (3)\n  power_cycle\n}\n",
    );
}

// ---- 3. After a button set, `start` is the Start button ----------------

#[test]
fn a_button_set_takes_start() {
    assert_parses(
        "proc f() {\n  if held.start { x = 1 }\n  let p = pressed.start || released.start\n  let a = held.a && pressed.select\n}\n",
    );
}

/// Guard: every `.start` was refused before the change.
#[test]
fn start_after_anything_else_is_still_a_reserved_name() {
    for (src, col) in [
        ("proc f() {\n  let y = x.start\n}\n", 13),
        ("proc f() {\n  let y = self.held.start\n}\n", 21),
        ("proc f() {\n  held.start = true\n}\n", 8),
        ("proc f() {\n  let y = (held).start\n}\n", 18),
    ] {
        first(src, Code::ReservedName, 2, col);
    }
}

/// Guard: a field named `start` would read as `start = 3` inside an actor.
#[test]
fn a_field_named_start_is_still_a_reserved_name() {
    first(
        "actor A 8x8 {\n  start: u8 = 0\n}\n",
        Code::ReservedName,
        2,
        3,
    );
}

// ---- 4. Every syntax error is a diagnostic ------------------------------

#[test]
fn a_plain_parse_error_is_d_syntax() {
    let d = first("proc f() {\n  x = = 1\n}\n", Code::Syntax, 2, 7);
    assert!(
        d.message.starts_with("unexpected `=`; expected "),
        "{}",
        d.message
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("rewrite the code here as the grammar allows (02-grammar)")
    );
}

#[test]
fn text_that_does_not_lex_is_d_syntax() {
    let d = first("let x = 1 $ 2\n", Code::Syntax, 1, 11);
    assert!(
        d.message.starts_with("unexpected `$`; expected "),
        "{}",
        d.message
    );
}

#[test]
fn input_that_ends_too_soon_is_d_syntax() {
    let errs = errors("proc f() {\n");
    assert!(
        errs.iter().any(|d| d.code == Code::Syntax),
        "{:?}",
        describe(&errs)
    );
}
