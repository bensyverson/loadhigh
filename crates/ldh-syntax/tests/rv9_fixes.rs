//! A dot with a space before it in a path (review rv9, F4): refused as
//! scripts/ldh.lark refuses it, at the dot, since its postlexer retags a
//! dot that does not touch the word before as LDOT, which no path takes.
//! Each position here is the one ldh_grammar_check reports; a dot that
//! touches the word before with a space after it (`std. platformer`) is a
//! path in both.

use ldh_syntax::check;

/// The first error as `line:col CODE`, or None when accepted.
fn first(src: &str) -> Option<String> {
    check("t.ldh", src)
        .errors()
        .first()
        .map(|e| format!("{}:{} {}", e.primary.line, e.primary.col, e.code.name()))
}

#[track_caller]
fn refused_at(src: &str, want: &str) {
    assert_eq!(first(src).as_deref(), Some(want), "{src}");
}

#[track_caller]
fn accepted(src: &str) {
    assert_eq!(first(src), None, "{src}");
}

#[test]
fn a_type_path_with_a_spaced_dot_is_refused_at_the_dot() {
    refused_at("var x: Dir .up\n", "1:12 D-SYNTAX");
    refused_at(
        "sprite lead 16x16 (rest)\n  part hat (bare, wide)\nvar kept: lead .Hat = .bare\n",
        "3:16 D-SYNTAX",
    );
    refused_at("proc p() {\n  let n = 1 as lead .Hat\n}\n", "2:21 D-SYNTAX");
}

#[test]
fn a_pattern_path_with_a_spaced_dot_is_refused_at_the_dot() {
    refused_at(
        "proc p(d: Dir) {\n  match d {\n    Dir .up => {}\n    _ => {}\n  }\n}\n",
        "3:9 D-SYNTAX",
    );
    refused_at(
        "proc p() {\n  if let Dir .up = d {\n  }\n}\n",
        "2:14 D-SYNTAX",
    );
}

#[test]
fn a_use_path_with_a_spaced_dot_is_refused_at_the_dot() {
    refused_at("use std .platformer\n", "1:9 D-SYNTAX");
    refused_at("use std .platformer { Rival }\n", "1:9 D-SYNTAX");
}

#[test]
fn a_place_with_a_spaced_dot_is_refused_at_the_dot() {
    refused_at("proc p() {\n  x .y = 1\n}\n", "2:5 D-SYNTAX");
    refused_at("proc p() {\n  x[1] .y = 1\n}\n", "2:8 D-SYNTAX");
}

#[test]
fn a_dot_touching_the_word_before_is_a_path_with_or_without_a_space_after() {
    for src in [
        "var x: Dir.up\n",
        "var x: Dir. up\n",
        "use std.platformer\n",
        "use std. platformer\n",
        "use std.platformer { Rival }\n",
        "proc p() {\n  let n = 1 as lead.Hat\n}\n",
        "proc p() {\n  x.y = 1\n  x. y = 1\n  x[1].y = 1\n}\n",
        "proc p(d: Dir) {\n  match d {\n    Dir.up => {}\n    Dir. down => {}\n    .left => {}\n    _ => {}\n  }\n}\n",
        "proc p() {\n  if let Dir.up = d {\n  }\n}\n",
        "sprite lead 16x16 (rest)\n  part hat (bare, wide)\nvar kept: lead.Hat = .bare\n",
    ] {
        accepted(src);
    }
}
