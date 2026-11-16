//! Rulings ▸ Ninety-fourth round 5 (question 608; leaf `a640Bz`): an `sfx`
//! declared inline as one tone, `sfx blip: tone E6 to A6 for 4` (03 ▸ An
//! `sfx` declared inline, Revision 471). A note is a letter A to G, an
//! optional `s` for a sharp, and an octave, C2 to C8, else D-TONE-NOTE at
//! the word; the length counts ticks from 1 to 255, else D-COUNT-RANGE at
//! the count; `to` may go either way. The typed AST carries the tone as
//! `AssetData::Tone`, and a program that declares one reaches std.sound
//! without a `use`, its names staying out of scope.

use ldh_diag::{Code, Diagnostic, Severity};
use ldh_ir::ast::{AssetData, Tone};

fn check(src: &str) -> ldh_check::Checked<'static> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files: &'static [ldh_syntax::Parse] = Box::leak(Box::new([parse]));
    ldh_check::check(files)
}

fn errors(src: &str) -> Vec<Diagnostic> {
    check(src)
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect()
}

/// A game that declares `decls` and plays `blip` in its one scene.
fn game(decls: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{decls}\nscene S {{\n  play blip\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The tone of `blip` in the typed AST of a program that checks clean.
#[track_caller]
fn tone_of(src: &str) -> Tone {
    let checked = check(src);
    let errs: Vec<&Diagnostic> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let typed = checked.runnable().expect("a runnable program");
    let a = typed
        .assets
        .iter()
        .find(|a| a.name == "blip")
        .expect("blip");
    match &a.data {
        AssetData::Tone(t) => *t,
        other => panic!("not a tone: {other:?}"),
    }
}

/// The one error of `code`, after checking no D-CHECKER-GAP is given and
/// the program has no typed AST to run.
#[track_caller]
fn one(src: &str, code: Code) -> Diagnostic {
    let checked = check(src);
    assert!(checked.runnable().is_none(), "{:?}", checked.diagnostics);
    let all = &checked.diagnostics;
    assert!(
        all.iter().all(|d| d.code != Code::CheckerGap),
        "a gap: {all:?}"
    );
    let of: Vec<&Diagnostic> = all.iter().filter(|d| d.code == code).collect();
    assert_eq!(of.len(), 1, "{all:?}");
    of[0].clone()
}

#[track_caller]
fn at(src: &str, d: &Diagnostic, needle: &str) {
    let start = src.find(needle).expect("the needle");
    assert_eq!(d.primary.start, start, "{d:?}");
}

// ---- the tone's data ---------------------------------------------------

#[test]
fn a_slide_up_is_its_two_notes_in_semitones_above_c1_and_its_length() {
    // E6 is 5 octaves and 4 semitones above C1, A6 9.
    let t = tone_of(&game("sfx blip: tone E6 to A6 for 4"));
    assert_eq!(
        t,
        Tone {
            from: 64,
            to: 69,
            ticks: 4
        }
    );
}

#[test]
fn a_tone_without_to_holds_its_note() {
    let t = tone_of(&game("sfx blip: tone G5 for 3"));
    assert_eq!(
        t,
        Tone {
            from: 55,
            to: 55,
            ticks: 3
        }
    );
}

#[test]
fn a_slide_may_go_down() {
    let t = tone_of(&game("sfx blip: tone A6 to E6 for 4"));
    assert_eq!((t.from, t.to), (69, 64));
}

#[test]
fn a_sharp_is_written_s() {
    let t = tone_of(&game("sfx blip: tone Cs5 to Fs5 for 2"));
    assert_eq!((t.from, t.to), (49, 54));
    let t = tone_of(&game("sfx blip: tone Ds3 to As3 for 2"));
    assert_eq!((t.from, t.to), (27, 34));
    let t = tone_of(&game("sfx blip: tone Gs4 for 2"));
    assert_eq!(t.from, 44);
}

#[test]
fn c2_and_c8_are_the_ends_of_the_range() {
    let t = tone_of(&game("sfx blip: tone C2 to C8 for 1"));
    assert_eq!((t.from, t.to, t.ticks), (12, 84, 1));
}

#[test]
fn the_length_may_be_255() {
    assert_eq!(tone_of(&game("sfx blip: tone C4 for 255")).ticks, 255);
}

#[test]
fn a_test_reads_a_tone_with_played() {
    let src = game("sfx blip: tone C4 for 2")
        + "test T \"plays\" in S {\n  tick 1\n  expect played(blip)\n}\n";
    tone_of(&src);
}

// ---- D-TONE-NOTE ---------------------------------------------------------

#[test]
fn a_word_that_names_no_note_is_d_tone_note_at_it() {
    for bad in [
        "H5", "e6", "Es4", "Bs4", "Bb4", "C", "Cs", "C10", "Css5", "s5",
    ] {
        let src = game(&format!("sfx blip: tone {bad} to A6 for 4"));
        let d = one(&src, Code::ToneNote);
        assert_eq!(
            d.message,
            format!(
                "sfx blip: {bad} is no note from C2 to C8 (a letter A to G, s for a sharp, then the octave)"
            ),
            "{bad}"
        );
        assert_eq!(
            d.remedy.as_deref(),
            Some("write a note from C2 to C8, such as E6 or Fs5")
        );
        assert_eq!(d.item.as_deref(), Some("sfx blip"));
        at(&src, &d, &format!("{bad} to"));
    }
}

#[test]
fn a_note_past_either_end_of_the_range_is_d_tone_note() {
    for bad in ["B1", "C1", "Cs8", "B8", "C9", "A0"] {
        let src = game(&format!("sfx blip: tone E6 to {bad} for 4"));
        let d = one(&src, Code::ToneNote);
        at(&src, &d, &format!("{bad} for"));
    }
}

#[test]
fn each_bad_note_is_reported() {
    let src = game("sfx blip: tone H5 to B1 for 4");
    let errs = errors(&src);
    let notes: Vec<&Diagnostic> = errs.iter().filter(|d| d.code == Code::ToneNote).collect();
    assert_eq!(notes.len(), 2, "{errs:?}");
}

#[test]
fn d_tone_note_stands_beside_an_unrelated_error() {
    let src = game("sfx blip: tone H5 for 4\nvar x: u8 = true");
    let errs = errors(&src);
    assert!(errs.iter().any(|d| d.code == Code::ToneNote), "{errs:?}");
    assert!(errs.iter().any(|d| d.code != Code::ToneNote), "{errs:?}");
}

// ---- the length ----------------------------------------------------------

#[test]
fn a_length_of_0_is_d_count_range_at_the_count() {
    let src = game("sfx blip: tone E6 for 0");
    let d = one(&src, Code::CountRange);
    assert_eq!(
        d.message,
        "for 0 is out of range: it counts ticks from 1 to 255"
    );
    assert_eq!(d.remedy.as_deref(), Some("write a count from 1 to 255"));
    at(&src, &d, "0\n");
}

#[test]
fn a_length_past_255_is_d_count_range() {
    let src = game("sfx blip: tone E6 for 256");
    let d = one(&src, Code::CountRange);
    assert_eq!(
        d.message,
        "for 256 is out of range: it counts ticks from 1 to 255"
    );
    at(&src, &d, "256");
}

#[test]
fn a_huge_length_is_d_count_range_and_nothing_else() {
    let src = game("sfx blip: tone E6 for 99999999999999999999");
    let d = one(&src, Code::CountRange);
    at(&src, &d, "99999");
}

// ---- std.sound, reached without a use -------------------------------------

/// Whether the typed AST holds std.sound's image.
fn holds_the_image(src: &str) -> bool {
    let checked = check(src);
    checked
        .typed
        .globals
        .iter()
        .any(|g| g.name == "sound.image")
}

#[test]
fn a_program_with_a_tone_holds_std_sounds_image() {
    assert!(holds_the_image(&game("sfx blip: tone E6 for 4")));
}

#[test]
fn a_program_with_only_file_less_effects_does_not() {
    assert!(!holds_the_image(&game("sfx blip bloop")));
}

#[test]
fn std_sounds_names_stay_out_of_scope_without_a_use() {
    let src = "game G { target: dmg, edition: 1 }\nsfx blip: tone E6 for 4\nscene S {\n  voices all\n  sound.stop(.pulse1)\n  play blip\n  loop { yield }\n}\nstart S\n";
    let errs = errors(src);
    let at = src.find("sound.stop").unwrap();
    assert!(
        errs.iter()
            .any(|d| d.code == Code::UnknownName && d.primary.start == at),
        "{errs:?}"
    );
}

#[test]
fn a_use_of_std_sound_beside_a_tone_checks_clean() {
    let src = "game G { target: dmg, edition: 1 }\nuse std.sound\nsfx blip: tone E6 for 4\nscene S {\n  voices pulse1\n  sound.stop(.pulse1)\n  play blip\n  loop { yield }\n}\nstart S\n";
    tone_of(src);
}

#[test]
fn a_programs_own_sound_is_its_own() {
    let src = game("sfx blip: tone E6 for 4\nvar sound: u8 = 3\nproc louder() { sound += 1 }");
    tone_of(&src);
}

#[test]
fn the_typed_ast_prints_the_tone_under_its_declaration() {
    let checked = check(&game("sfx blip: tone E6 to A6 for 4"));
    let typed = checked.runnable().expect("a runnable program");
    let text = ldh_ir::ast::Printer::new(typed).program();
    assert!(text.contains("tone 64 to 69 for 4"), "{text}");
}
