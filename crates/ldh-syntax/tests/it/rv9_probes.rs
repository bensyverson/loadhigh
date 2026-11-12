//! Review rv9 of 55ad4f1, syntax side. The probe was red until leaf ufD4N6
//! fixed it; it asserts what the Lark grammar checker (retired 2026-11-12)
//! decided.

use ldh_syntax::check;

fn rejects(src: &str) -> bool {
    !check("t.ldh", src).errors().is_empty()
}

/// Pre-existing drift, found by a drift run over own-line-part sources
/// (`worn: lead.Hat .wide`, a field whose `=` was deleted): forms.rs `path`
/// eats any `.` (`while p.eat(T::Dot)`), so a type path, a pattern path and
/// a `use` path accept a dot with a space before it. A `path: IDENT ("."
/// IDENT)*` takes DOT, and a dot that does not touch the word before is an
/// LDOT (02 ▸ Lexical rules), so all four are refused. Expressions agree (`Dir .up` there
/// is refused by both).
#[test]
fn a_path_with_a_dot_after_a_space_is_refused_as_the_grammar_does() {
    for src in [
        "var x: Dir .up\n",
        "sprite lead 16x16 (rest)\n  part hat (bare, wide)\nvar kept: lead .Hat = .bare\n",
        "proc p(d: Dir) {\n  match d {\n    Dir .up => {}\n    _ => {}\n  }\n}\n",
        "use std .platformer\n",
    ] {
        assert!(rejects(src), "accepted: {src:?}");
    }
}
