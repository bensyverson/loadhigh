//! A font named where no font is declared (rulings ▸ Sixty-fourth round 2:
//! "a `text` statement naming an undeclared font is refused as an unknown
//! name"): the elaborator gives D-UNKNOWN-NAME at the name in a `text`
//! statement, a scene's `messages` and the `game` manifest, rather than a
//! checker defect. Today's checker accepts each, a difference recorded for
//! the convergence leaf (core_elab_corpus.rs ▸ KNOWN_DIAGNOSTICS).

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn probe(src: &str) -> ProgramProbe {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    elaborated(&parses)
}

fn scene(body: &str) -> String {
    format!(
        "sprite hero 8x8 (a)\nfont talk fixed\nscene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

fn refused_at(p: &ProgramProbe, want: &str) {
    assert!(
        p.diags.iter().any(|d| d.starts_with(want)),
        "want {want:?}, got diags {:?}, defects {:?}",
        p.diags,
        p.defects
    );
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert!(p.program.is_none());
}

#[test]
fn a_text_statements_undeclared_font_is_an_unknown_name() {
    let p = probe(&scene("  text \"Hi\" at (1, 2) font tolk"));
    refused_at(&p, "D-UNKNOWN-NAME [tolk] tolk is not declared");
}

#[test]
fn a_text_statement_on_a_layer_with_an_undeclared_font_is_an_unknown_name() {
    let p = probe(&scene("  text \"Hi\" at (1, 2) on fixed font tolk speed 2"));
    refused_at(&p, "D-UNKNOWN-NAME [tolk] tolk is not declared");
}

#[test]
fn a_messages_settings_undeclared_font_is_an_unknown_name() {
    let p = probe(&scene("  messages rows 4 at row 14 font tolk"));
    refused_at(&p, "D-UNKNOWN-NAME [tolk] tolk is not declared");
}

#[test]
fn the_manifests_undeclared_font_is_an_unknown_name() {
    let src = format!(
        "game T {{ target: dmg, edition: 1, font: tolk }}\n{}",
        scene("")
    );
    let p = probe(&src);
    refused_at(&p, "D-UNKNOWN-NAME [tolk] tolk is not declared");
}

#[test]
fn a_declared_font_types_in_each_place() {
    let src = format!(
        "game T {{ target: dmg, edition: 1, font: talk }}\n{}",
        // In a box row: the fixed layer shows only its declared rows.
        scene("  messages rows 4 at row 14 font talk\n  text \"Hi\" at (1, 15) font talk")
    );
    let p = probe(&src);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.program.is_some());
}

#[test]
fn a_text_statement_naming_a_sprite_as_its_font_is_no_typed_ast() {
    // A declared name that is no font: not ruled (the ruling names an
    // undeclared font), so a defect, as `messages` and the manifest give.
    let p = probe(&scene("  text \"Hi\" at (1, 2) font hero"));
    assert!(p.program.is_none(), "a sprite typed as a font");
    assert!(
        p.defects
            .iter()
            .any(|d| d.contains("a font that is no font")),
        "{:?} {:?}",
        p.defects,
        p.diags
    );
}
