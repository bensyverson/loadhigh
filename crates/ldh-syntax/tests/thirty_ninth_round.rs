//! Rulings ▸ Thirty-ninth round 2 (open question 95, option b), syntax side,
//! as scripts/test_ldh_grammar_thirty_ninth.py pins them for the Python
//! checker: a line break is allowed before `part` after a sprite's frame list
//! and between its parts, the newline rule's one look ahead (02 ▸ Lexical
//! rules). A `;` there is still a terminator, and a line that starts with
//! `part` anywhere else is still refused.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;
use ldh_syntax::{check, parse};

const LEAD: &str = "sprite lead 32x32 from \"pulse.png\" (rest, sing)";

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

fn lead(rest: &str) -> String {
    format!("{LEAD}{rest}")
}

/// The number of parts the one sprite in `src` holds, and of items in the file.
fn parts_and_items(src: &str) -> (usize, usize) {
    let p = parse("t.ldh", src);
    let file = p.file();
    let items: Vec<_> = file.items().collect();
    let parts = items
        .iter()
        .find(|i| i.kind == ItemKind::Sprite)
        .map_or(0, |i| i.sprite_parts().len());
    (parts, items.len())
}

#[test]
fn a_part_may_start_the_line_after_the_frame_list() {
    let src = lead("\n  part hat (bare, wide)\n");
    assert_parses(&src);
    assert_eq!(parts_and_items(&src), (1, 1));
}

#[test]
fn each_part_may_sit_on_its_own_line() {
    let src = lead(
        "\n  part hat (bare, wide)\n  part who from \"who.png\" (froggy, kitty)\n  part trick from \"tricks.png\" (none_, spin)\n",
    );
    assert_parses(&src);
    assert_eq!(parts_and_items(&src), (3, 1));
}

#[test]
fn a_part_may_follow_another_on_its_line_and_the_next_on_its_own() {
    let src = lead(" part hat (bare, wide)\n  part who from \"who.png\" (froggy)\n");
    assert_parses(&src);
    assert_eq!(parts_and_items(&src), (2, 1));
}

#[test]
fn blank_lines_and_comments_may_stand_before_a_part() {
    // A run of line breaks is one break (02 ▸ Lexical rules), comments included.
    let src = lead("\n\n  // the hats\n  part hat (bare, wide)\n");
    assert_parses(&src);
    assert_eq!(parts_and_items(&src), (1, 1));
}

#[test]
fn animations_may_follow_the_last_part_on_its_line() {
    assert_parses(&lead(
        "\n  part hat (bare, wide) {\n  bop: [rest, sing]\n}\n",
    ));
}

#[test]
fn the_item_after_a_parted_sprite_is_its_own() {
    // Guard: the look ahead joins only `part`.
    let src = lead("\n  part hat (bare, wide)\nsprite other 8x8 (a)\n");
    assert_parses(&src);
    assert_eq!(parts_and_items(&src).1, 2);
}

#[test]
fn a_semicolon_before_a_part_still_ends_the_sprite() {
    assert_error_at(&lead("; part hat (bare, wide)\n"), Code::Syntax, (1, 50));
}

#[test]
fn the_first_part_on_its_own_line_still_takes_no_file() {
    assert_error_at(
        &lead("\n  part hat from \"hats.png\" (bare, wide)\n"),
        Code::Syntax,
        (2, 12),
    );
}

#[test]
fn a_later_part_on_its_own_line_still_needs_a_file() {
    assert_error_at(
        &lead("\n  part who (froggy)\n  part hat (bare, wide)\n"),
        Code::Syntax,
        (3, 12),
    );
}

#[test]
fn a_part_after_the_animations_is_refused() {
    assert_error_at(
        &lead(" {\n  bop: [rest, sing]\n}\npart hat (bare, wide)\n"),
        Code::Syntax,
        (4, 1),
    );
}

#[test]
fn a_part_after_another_item_is_refused() {
    let d = errors("let x = 1\npart hat (bare, wide)\n");
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(d[0].code, Code::Syntax);
    assert_eq!((d[0].primary.line, d[0].primary.col), (2, 1));
    assert_eq!(d[0].message, "unexpected `part`; expected a declaration");
}

#[test]
fn a_part_after_an_actor_naming_the_sprite_is_refused() {
    // Guard: `sprite NAME` in an actor's header is not a sprite's frame list.
    assert_error_at(
        "actor A 8x8 sprite lead {\n}\npart hat (bare, wide)\n",
        Code::Syntax,
        (3, 1),
    );
}

#[test]
fn a_break_inside_a_part_still_ends_the_line() {
    // Guard: the look ahead is before `part` only.
    // The next line is then read as an item of its own, a second error.
    let d = errors(&lead("\n  part\n  hat (bare, wide)\n"));
    assert_eq!(d[0].code, Code::Syntax, "{d:#?}");
    assert_eq!((d[0].primary.line, d[0].primary.col), (2, 7), "{d:#?}");
}

#[test]
fn a_sprite_named_part_then_a_part_line() {
    // Guard: the look ahead keys on the word after the break.
    assert_parses("sprite part 8x8 (a)\n  part hat (b, c)\n");
}

#[test]
fn part_still_starts_a_statement_as_a_name() {
    // Guard: `part` is contextual; a body's line may start with it.
    assert_parses("proc p() {\n  var part = 3\n  part = part + 1\n}\n");
}
