//! The sound service (04 §7a; rulings ▸ Thirty-fifth round 1, questions 74,
//! 75 and 77): `use std.sound` and `use std.sequencer` reach ldh-std's
//! embedded modules, whose members resolve and are typed; a scene's
//! `voices` names the target's voices (D-VOICE-UNKNOWN); and a program
//! that plays a voice through `std.sound` declares `voices` in some scene
//! (D-VOICES-UNDECLARED).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

/// `(code, line, message)` of every diagnostic.
fn diags(src: &str) -> Vec<(String, u32, String)> {
    let parses = [parse_ok(src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect()
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, says: &str) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == code && *l == line && m.contains(says)),
        "want {code} at :{line} saying `{says}`, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn only(src: &str, code: &str, line: u32, message: &str) {
    let got = diags(src);
    assert_eq!(
        got,
        [(code.to_owned(), line, message.to_owned())],
        "\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want no diagnostics, got {got:#?}\n{src}");
}

#[track_caller]
fn without(src: &str, code: &str) {
    let got = diags(src);
    assert!(
        got.iter().all(|(c, _, _)| c != code),
        "want no {code}, got {got:#?}\n{src}"
    );
}

const SOUND: &str = "use std.sound\n";
const BAND: &str = "scene Band {\n  voices all\n  loop { yield }\n}\n";

// ---- std.sound and std.sequencer resolve ----------------------------------------

#[test]
fn a_member_std_sound_lacks_is_unknown_name() {
    let src = format!("{SOUND}{BAND}proc p() {{\n  sound.strum(.one)\n}}\n");
    expect(&src, "D-UNKNOWN-NAME", 7, "sound.strum");
}

#[test]
fn a_record_label_std_sound_lacks_is_unknown_name() {
    let src = format!("{SOUND}let E = sound.Env(lvl: 3)\n");
    expect(&src, "D-UNKNOWN-NAME", 2, "sound.Env.lvl");
}

#[test]
fn a_wrong_argument_count_to_std_sound_is_arg_count() {
    let src = format!("{SOUND}{BAND}proc p() {{\n  sound.stop(.wave, 1)\n}}\n");
    expect(&src, "D-ARG-COUNT", 7, "sound.stop takes 1 argument");
}

#[test]
fn a_std_sound_type_is_typed() {
    let src = format!("{SOUND}var t: sound.Tone = sound.Tone()\nvar n: u8 = t\n");
    expect(&src, "D-TYPE-MISMATCH", 3, "sound.Tone");
}

#[test]
fn a_member_std_sequencer_lacks_is_unknown_name() {
    let src =
        "use std.sequencer\nvar clock: sequencer.Clock\nproc p() {\n  sequencer.strum(&clock)\n}\n";
    expect(src, "D-UNKNOWN-NAME", 4, "sequencer.strum");
}

#[test]
fn a_std_sequencer_type_is_typed() {
    let src = "use std.sequencer\nvar t: sequencer.Trick = .plain\nvar n: u8 = t\n";
    expect(src, "D-TYPE-MISMATCH", 3, "sequencer.Trick");
}

#[test]
fn a_program_may_use_std_sequencer_without_std_sound() {
    clean(
        "use std.sequencer\nvar clock: sequencer.Clock\nvar part: sequencer.Part\nvar voice: sequencer.Track\nscene Band {\n  voices all\n  every frame {\n    sequencer.step(&clock)\n    sequencer.perform(&voice, clock, sequencer.Key(), sequencer.Inst(), part, .pulse1)\n  }\n  loop { yield }\n}\n",
    );
}

/// The music example of 05-kernel-sequencer.md ▸ What it looks like in a
/// program, as printed, its `use` lines included, beside the files it
/// draws its screens from (`draw.ldh`, `screens.ldh` and the generated `ui.ldh`,
/// `pick.ldh`, `flair.ldh` and `opts.ldh`: the blocks name their maps and procs,
/// and `ldh` takes the folder).
#[test]
fn the_parts_music_example_checks_clean() {
    const PART: &str = include_str!("../../../../project/design/05-kernel-sequencer.md");
    const DRAW: &str = include_str!("../../../ldh-interp/tests/it/music_app/draw.ldh");
    const UI: &str = include_str!("../../../ldh-interp/tests/it/music_app/ui.ldh");
    const SCREENS: &str = include_str!("../../../ldh-interp/tests/it/music_app/screens.ldh");
    const PICK: &str = include_str!("../../../ldh-interp/tests/it/music_app/pick.ldh");
    const FLAIR: &str = include_str!("../../../ldh-interp/tests/it/music_app/flair.ldh");
    const OPTS: &str = include_str!("../../../ldh-interp/tests/it/music_app/opts.ldh");
    let section = PART
        .split("\n## What it looks like in a program\n")
        .nth(1)
        .expect("the section")
        .split("\n## ")
        .next()
        .expect("the section's own text");
    let blocks: Vec<&str> = section
        .split("```ldh\n")
        .skip(1)
        .map(|b| b.split("\n```").next().expect("a closed block"))
        .collect();
    assert_eq!(blocks.len(), 2, "music.ldh's block and scenes.ldh's");
    assert!(
        blocks
            .iter()
            .all(|b| b.starts_with("use std.sound\nuse std.sequencer\n"))
    );
    let parses = [
        parse_ok(&format!("{}\n", blocks[0])),
        parse_ok(&format!("{}\n", blocks[1])),
        ldh_syntax::check("draw.ldh", DRAW),
        ldh_syntax::check("ui.ldh", UI),
        ldh_syntax::check("screens.ldh", SCREENS),
        ldh_syntax::check("pick.ldh", PICK),
        ldh_syntax::check("flair.ldh", FLAIR),
        ldh_syntax::check("opts.ldh", OPTS),
    ];
    for p in &parses {
        assert!(p.errors().is_empty(), "{:?}", p.errors());
    }
    let got: Vec<_> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(got.is_empty(), "want no diagnostics, got {got:#?}");
}

// ---- D-VOICE-UNKNOWN ------------------------------------------------------------

#[test]
fn each_of_the_four_voices_may_be_named() {
    clean("scene Play {\n  voices pulse1, pulse2, wave, noise\n  loop { yield }\n}\n");
}

#[test]
fn voices_all_names_no_voice_to_check() {
    clean(BAND);
}

#[test]
fn a_name_that_is_no_voice_is_voice_unknown() {
    only(
        "scene Stage {\n  voices pulse3\n  loop { yield }\n}\n",
        "D-VOICE-UNKNOWN",
        2,
        "voices pulse3 in scene Stage names no voice; dmg has pulse1, pulse2, wave and noise",
    );
}

#[test]
fn each_unknown_name_is_reported_at_itself() {
    let got = diags("scene Stage {\n  voices wave,\n    Noise, drums\n  loop { yield }\n}\n");
    let codes: Vec<(&str, u32)> = got.iter().map(|(c, l, _)| (c.as_str(), *l)).collect();
    assert_eq!(codes, [("D-VOICE-UNKNOWN", 3), ("D-VOICE-UNKNOWN", 3)]);
    assert!(got[0].2.starts_with("voices Noise in scene Stage"));
    assert!(got[1].2.starts_with("voices drums in scene Stage"));
}

#[test]
fn a_voices_setting_names_voices_not_program_names() {
    // A program's own name is no voice, even one spelled like a call.
    expect(
        "let lead = 1\nscene Stage {\n  voices lead\n  loop { yield }\n}\n",
        "D-VOICE-UNKNOWN",
        3,
        "voices lead",
    );
}

// ---- D-VOICES-UNDECLARED --------------------------------------------------------

#[test]
fn a_strike_with_no_voices_anywhere_is_voices_undeclared() {
    let src = format!(
        "{SOUND}scene Title {{\n  sound.pulse(.one, sound.Tone(), sound.pitch(36))\n  loop {{ yield }}\n}}\n"
    );
    only(
        &src,
        "D-VOICES-UNDECLARED",
        3,
        "the program calls sound.pulse, but no scene declares the voices it plays",
    );
}

#[test]
fn it_is_reported_once_at_the_first_call() {
    let src = format!(
        "{SOUND}proc quiet() {{\n  sound.stop(.wave)\n  sound.stop(.noise)\n}}\nscene Title {{\n  sound.tune(.pulse2, 0)\n  quiet()\n  loop {{ yield }}\n}}\n"
    );
    only(
        &src,
        "D-VOICES-UNDECLARED",
        3,
        "the program calls sound.stop, but no scene declares the voices it plays",
    );
}

#[test]
fn every_call_that_acts_on_a_voice_counts() {
    for call in [
        "sound.pulse(.two, sound.Tone(), 0)",
        "sound.sweep(sound.Sweep())",
        "sound.wave(.full, 0)",
        "sound.shape(SHAPE)",
        "sound.noise(.long, sound.Env(), 3)",
        "sound.tune(.wave, 0)",
        "sound.stop(.pulse1)",
        "sound.pan(.noise, .left)",
        // 05-kernel-sequencer Revision 36: pulse one's and the wave's.
        "sound.glide(sound.Tone(), 0, sound.Sweep(), 4)",
        "sound.volume(.full)",
    ] {
        let src = format!(
            "{SOUND}let SHAPE: u8[32] = [for i in 0..32: i & 15]\nproc p() {{\n  {call}\n}}\nscene Title {{\n  p()\n}}\n"
        );
        expect(&src, "D-VOICES-UNDECLARED", 4, "no scene declares");
    }
}

#[test]
fn a_call_in_a_nested_block_counts_too() {
    let src = format!(
        "{SOUND}proc p() {{\n  if true {{ sound.stop(.wave) }}\n}}\nscene Title {{\n  p()\n}}\n"
    );
    expect(&src, "D-VOICES-UNDECLARED", 3, "sound.stop");
}

#[test]
fn a_declaration_in_any_scene_silences_it() {
    let src = format!(
        "{SOUND}scene Title {{\n  sound.pulse(.one, sound.Tone(), 0)\n  goto Band\n}}\n{BAND}"
    );
    without(&src, "D-VOICES-UNDECLARED");
}

#[test]
fn a_file_with_no_scene_is_silent() {
    // A std module, or one file of a program checked alone: not a whole
    // game, so there is no scene to declare voices in.
    clean(&format!("{SOUND}proc p() {{\n  sound.stop(.wave)\n}}\n"));
}

#[test]
fn a_program_with_only_play_and_music_is_silent() {
    clean(
        "sfx blip\nsong theme\nscene Play {\n  music theme\n  loop {\n    wait press a\n    play blip\n  }\n}\n",
    );
}

#[test]
fn a_program_that_never_calls_std_sound_is_silent() {
    clean("scene Play {\n  loop { yield }\n}\n");
    clean(&format!("{SOUND}scene Play {{\n  loop {{ yield }}\n}}\n"));
}

#[test]
fn master_pitch_and_the_types_are_silent() {
    clean(&format!(
        "{SOUND}var t: sound.Tone = sound.Tone(duty: .quarter)\nvar p: u16 = 0\nscene Play {{\n  sound.master(7, 7)\n  p = sound.pitch(36, 128)\n  loop {{ yield }}\n}}\n"
    ));
}

const SEQ: &str = "use std.sequencer\nvar clock: sequencer.Clock\nvar part: sequencer.Part\nvar voice: sequencer.Track\n";

#[test]
fn a_std_callable_that_reaches_a_voice_counts() {
    // Question 107, option (b): `perform` strikes through `begin`,
    // `strike` and `sing`, each in std.sequencer, so the program's call of
    // it plays a voice. `step` plays none and is first, so is not named.
    let src = format!(
        "{SEQ}scene Band {{\n  every frame {{\n    sequencer.step(&clock)\n    sequencer.perform(&voice, clock, sequencer.Key(), sequencer.Inst(), part, .pulse1)\n  }}\n  loop {{ yield }}\n}}\n"
    );
    only(
        &src,
        "D-VOICES-UNDECLARED",
        8,
        "the program calls sequencer.perform, but no scene declares the voices it plays",
    );
}

#[test]
fn a_std_callable_that_reaches_no_voice_is_silent() {
    clean(&format!(
        "{SEQ}scene Band {{\n  every frame {{\n    sequencer.step(&clock)\n    sequencer.blank(&part)\n  }}\n  loop {{ yield }}\n}}\n"
    ));
}

#[test]
fn a_std_callable_that_calls_std_sound_directly_counts() {
    // `hush` calls `sound.stop` in its own body.
    let src =
        format!("{SEQ}scene Band {{\n  sequencer.hush(&voice, .wave)\n  loop {{ yield }}\n}}\n");
    expect(&src, "D-VOICES-UNDECLARED", 6, "sequencer.hush");
}

#[test]
fn a_selectively_imported_std_callable_counts_by_its_module() {
    let src = "use std.sequencer { hush, Track }\nvar voice: Track\nproc quiet() {\n  hush(&voice, .noise)\n}\nscene Band {\n  quiet()\n  loop { yield }\n}\n";
    only(
        src,
        "D-VOICES-UNDECLARED",
        4,
        "the program calls sequencer.hush, but no scene declares the voices it plays",
    );
}

#[test]
fn a_std_callable_that_plays_is_silent_beside_a_declaration() {
    without(
        &format!(
            "{SEQ}scene Band {{\n  voices pulse1\n  sequencer.hush(&voice, .pulse1)\n  loop {{ yield }}\n}}\n"
        ),
        "D-VOICES-UNDECLARED",
    );
}

#[test]
fn a_program_proc_that_reaches_a_voice_is_reported_at_its_own_std_call() {
    // The program's own callables are not followed: the report stays at
    // the call into std, the first in source order.
    let src = format!(
        "{SEQ}proc quiet() {{\n  sequencer.hush(&voice, .wave)\n}}\nscene Band {{\n  quiet()\n  loop {{ yield }}\n}}\n"
    );
    only(
        &src,
        "D-VOICES-UNDECLARED",
        6,
        "the program calls sequencer.hush, but no scene declares the voices it plays",
    );
}

#[test]
fn a_program_name_like_a_voice_proc_is_not_std_sound() {
    clean("proc pulse() {\n}\nscene Play {\n  pulse()\n  loop { yield }\n}\n");
}
