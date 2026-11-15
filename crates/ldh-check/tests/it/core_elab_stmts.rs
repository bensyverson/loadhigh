//! The elaborator's statements and declarations (design part 12 ▸ The core
//! language, Statements and Declarations), one test or more per row of part
//! 12 ▸ Positions, over whole programs (core_lang/elab/debug_program.rs):
//! each clean program's typed AST, printed, holds the row's value with its
//! `want`'s type, and each refused one names the row's site.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

pub(crate) const DECLS: &str = "var x: u8 = 0
var w: u16 = 0
var f: fx = 0.0
var ok: bool = false
";

pub(crate) fn probe(src: &str) -> ProgramProbe {
    let src = format!("{DECLS}{src}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    elaborated(&parses)
}

/// The printed typed AST of a clean program.
#[track_caller]
pub(crate) fn typed(src: &str) -> String {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert!(p.diags.is_empty(), "diags: {:?}\n{src}", p.diags);
    p.program
        .unwrap_or_else(|| panic!("no typed AST: {:?}\n{src}", p.earlier))
}

/// The elaborator's one diagnostic, and no typed AST.
#[track_caller]
pub(crate) fn refused(src: &str) -> String {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}\n{src}", p.diags);
    assert!(p.program.is_none(), "{src}");
    p.diags[0].clone()
}

#[test]
fn say_and_text_on_a_layer_are_typed() {
    let t = typed("scene S {\n  await say \"Hello\"\n  text \"Hi\" at (1, 2) on bg\n}");
    assert!(t.contains("say"), "{t}");
}

/// `speed max` is a word of the `Speed` node, not of its statement's, so
/// it was dropped and the say typed at the default speed (leaf OJJ2C7).
#[test]
fn speed_max_reaches_the_typed_ast() {
    let t = typed("scene S {\n  messages rows 4 at row 14\n  await say \"Hello\" speed max\n}");
    assert!(t.contains("speed max"), "{t}");
}

#[test]
fn check_gives_the_typed_ast_only_for_a_program_with_no_error() {
    let clean = [ldh_syntax::check(
        "t.ldh",
        "var x: u8 = 1\nproc go() {\n  x = 2\n}\n",
    )];
    let typed = ldh_check::check(&clean)
        .runnable()
        .cloned()
        .expect("a typed AST");
    assert_eq!(typed.globals[0].name, "x");
    assert_eq!(typed.callables[0].body.block.len(), 1);
    let refused = [ldh_syntax::check("t.ldh", "var x: u8 = 300\n")];
    assert!(ldh_check::check(&refused).runnable().is_none());
}

#[test]
fn a_match_arm_written_as_a_pure_value_drops_it() {
    // From fixtures/parse/checker/TemplateHoles.a_string_that_is_no_expression_has_no_holes.3.ldh,
    // whose text pattern is D-TEXT-EQUALITY since leaf o3jjsG: an integer
    // pattern keeps the arm's shape.
    let t = typed("fn g(s: u8) -> u8 {\n  match s {\n    7 => 1,\n    _ => 0\n  }\n  return 0\n}");
    assert!(t.contains("7u8 => {\n        }"), "{t}");
}

/// `every frame` fires in its owner's first tick and `every 1` one tick
/// later (04 ▸ 3), so the tree keeps them apart (part 12 Revision 36).
#[test]
fn every_frame_is_its_own_trigger() {
    let t = typed("scene S {\n  every frame {\n    x = 1\n  }\n  every 1 {\n    x = 2\n  }\n}");
    assert!(t.contains("every frame {"), "{t}");
    assert!(t.contains("every 1 {"), "{t}");
}
