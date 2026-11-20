//! L-SFX-VOICE-OWNED for an inline tone (leaf `mFQhJO`; 08's row, 04 §7a
//! ▸ 1): an `sfx` declared inline strikes pulse two (04 §7a ▸ An inline
//! tone), so a scene's own `play` of one, in its script or a handler, in
//! a scene that declares pulse2 in `voices` (or `voices all`) has every
//! strike dropped. The lint is the elaborator's, where the played name is
//! resolved: a `play` of the top-level tone by name. An actor's or a
//! callable's `play` is not judged (an actor may be live in several
//! scenes, a callable called from several), nor a `play` of an `sfx` of
//! the file form, whose voices are not known yet.

use ldh_diag::{Code, Diagnostic, Severity};

fn check(src: &str) -> ldh_check::Checked<'static> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files: &'static [ldh_syntax::Parse] = Box::leak(Box::new([parse]));
    ldh_check::check(files)
}

const HEAD: &str = "game G { target: dmg, edition: 1 }\nsfx blip: tone E6 to A6 for 4\n";

/// Each L-SFX-VOICE-OWNED of `body` after [`HEAD`], as `line:col
/// message | remedy | item`.
fn owned(body: &str) -> Vec<String> {
    check(&format!("{HEAD}{body}"))
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::SfxVoiceOwned)
        .map(|d| {
            format!(
                "{}:{} {} | {} | {}",
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.item.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn others(body: &str) -> Vec<Diagnostic> {
    check(&format!("{HEAD}{body}"))
        .diagnostics
        .into_iter()
        .filter(|d| d.code != Code::SfxVoiceOwned)
        .collect()
}

#[test]
fn a_scenes_own_play_of_a_tone_where_it_owns_pulse2_is_linted() {
    let body = "scene S {\n  voices pulse2\n  play blip\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        owned(body),
        [
            "5:3 play blip in scene S strikes pulse2, which S declares in voices: the strike is dropped | play an effect on a voice the scene leaves to the music, or drop pulse2 from voices | scene S"
        ]
    );
    assert!(others(body).is_empty(), "{:?}", others(body));
}

/// A lint: the program still checks with no error and runs.
#[test]
fn the_lint_leaves_the_program_runnable() {
    let src = format!(
        "{HEAD}scene S {{\n  voices pulse2\n  play blip\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let checked = check(&src);
    let d: Vec<_> = checked.diagnostics.iter().collect();
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].severity, Severity::Lint, "{d:?}");
    assert!(checked.runnable().is_some());
}

#[test]
fn voices_all_owns_pulse2() {
    let body = "scene S {\n  voices all\n  play blip\n  loop { yield }\n}\nstart S\n";
    assert_eq!(owned(body).len(), 1, "{:?}", others(body));
}

#[test]
fn a_handler_and_a_nested_block_of_the_scene_are_its_own() {
    let body = "scene S {\n  voices pulse1, pulse2\n  var n: u8 = 0\n  on press a {\n    play blip\n  }\n  loop {\n    if n == 0 {\n      play blip\n    }\n    yield\n  }\n}\nstart S\n";
    let d = owned(body);
    assert_eq!(d.len(), 2, "{d:#?}\n{:?}", others(body));
    assert!(d[0].starts_with("7:5 play blip in scene S"), "{d:#?}");
    assert!(d[0].ends_with("| scene S, handler on press a"), "{d:#?}");
    assert!(d[1].starts_with("11:7 play blip in scene S"), "{d:#?}");
    assert!(d[1].ends_with("| scene S"), "{d:#?}");
}

#[test]
fn a_scene_that_does_not_own_pulse2_is_not_linted() {
    for voices in ["  voices pulse1, wave, noise\n", ""] {
        let body = format!("scene S {{\n{voices}  play blip\n  loop {{ yield }}\n}}\nstart S\n");
        assert_eq!(owned(&body), Vec::<String>::new(), "{voices}");
    }
}

/// Only the scene's own `play`: an actor live there, or a proc the scene
/// calls, is not judged (the reach this leaf chose).
#[test]
fn an_actors_or_a_procs_play_is_not_judged() {
    let body = "actor Bell 8x8 {\n  play blip\n  loop { yield }\n}\nproc ring() {\n  play blip\n}\nscene S {\n  voices pulse2\n  spawn Bell(pos: (8, 8))\n  ring()\n  loop { yield }\n}\nstart S\n";
    assert_eq!(owned(body), Vec::<String>::new(), "{:?}", others(body));
}

/// An `sfx` of the file form names voices no checker reads yet.
#[test]
fn an_sfx_of_the_file_form_is_not_judged() {
    let src = "game G { target: dmg, edition: 1 }\nsfx coin\nscene S {\n  voices pulse2\n  play coin\n  loop { yield }\n}\nstart S\n";
    let d: Vec<_> = check(src)
        .diagnostics
        .into_iter()
        .filter(|d| d.code == Code::SfxVoiceOwned)
        .collect();
    assert!(d.is_empty(), "{d:?}");
}

/// A scene field of the tone's name, holding another sound, is the field:
/// the name is judged as it resolves.
#[test]
fn a_field_of_the_tones_name_is_not_the_tone() {
    let src = "game G { target: dmg, edition: 1 }\nsfx blip: tone E6 to A6 for 4\nsfx coin\nscene S {\n  voices pulse2\n  var blip: sfx = coin\n  play blip\n  loop { yield }\n}\nstart S\n";
    let d = check(src).diagnostics;
    assert!(d.is_empty(), "{d:?}");
}

/// The lint stands beside an unrelated error of a CST pass (owners.rs:
/// the elaborator's own code).
#[test]
fn the_lint_stands_beside_an_unrelated_error() {
    let body =
        "var z: u8[9000]\nscene S {\n  voices pulse2\n  play blip\n  loop { yield }\n}\nstart S\n";
    assert_eq!(owned(body).len(), 1, "{:?}", others(body));
    assert!(
        others(body).iter().any(|d| d.severity == Severity::Error),
        "{:?}",
        others(body)
    );
}
