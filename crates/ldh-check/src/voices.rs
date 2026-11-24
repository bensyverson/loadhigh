//! Who owns a voice (04 §7a; rulings ▸ Thirty-fifth round 1, question 75).
//!
//! D-VOICE-UNKNOWN: a scene's `voices` names something that is not one of
//! the target's voices. D-VOICES-UNDECLARED: the program plays a voice
//! through `std.sound` and no scene declares `voices`, so every such call
//! would stop the interpreter. The program's own calls count: of a
//! `std.sound` proc that acts on a voice, and of another std module's
//! callable that reaches one at any depth (`sequencer.perform`; question
//! 107, option (b)), never a `std.sound` item that acts on no voice. A
//! file with no scene is not a whole game (a std module, one file of a
//! program checked alone), so it is never told to declare one. A call
//! through a selective import, `use std.sound { pulse }`, counts as
//! `sound.pulse` (call_facts.rs, the pass over calls, which keeps the
//! first in source order and finds which callables play).
//!
//! Also the scene's settings named twice (rulings ▸ Fortieth round 10,
//! question 110): a voice twice in one line is D-MEMBER-TWICE, and a second
//! `voices` or `sprites cycle` line D-SETTING-TWICE, at the later one.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{ItemKind, Node};
use ldh_target::Profile;

use crate::check_sources::DEFAULT_TARGET;
use crate::program::CheckedProgram;

/// The `std.sound` procs that act on a voice: a strike, a tune, a stop, a
/// setting of one voice (`sweep` and `glide` are pulse one's, `shape` and
/// `volume` the wave voice's; 05-kernel-sequencer Revision 36). `master`
/// acts on no voice, so it is not here.
pub(crate) const VOICE_PROCS: [&str; 10] = [
    "pulse", "sweep", "glide", "wave", "shape", "volume", "noise", "tune", "stop", "pan",
];

/// The program's voice diagnostics: D-VOICE-UNKNOWN at each name no voice
/// has, and `first_call` (D-VOICES-UNDECLARED) when the program has scenes
/// and none declares any `voices`.
pub(crate) fn check(
    program: &CheckedProgram<'_>,
    first_call: Option<Diagnostic>,
) -> Vec<Diagnostic> {
    let profile = DEFAULT_TARGET.profile();
    let listed = listed(profile);
    let mut out = Vec::new();
    let mut declared = false;
    let mut scenes = false;
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            scenes = true;
            let scene_name = scene.name().map_or("", |n| n.text);
            let voices: Vec<_> = scene.voices_settings().map(|d| d.0).collect();
            let sprites: Vec<_> = scene.sprites_settings().map(|d| d.0).collect();
            out.extend(second_lines(parse, scene_name, "voices", &voices));
            out.extend(second_lines(parse, scene_name, "sprites cycle", &sprites));
            for decl in scene.voices_settings() {
                declared = true;
                let names = decl.names();
                for (i, name) in names.iter().enumerate() {
                    if names[..i].iter().any(|m| m.text == name.text) {
                        let span = parse.span(name.token.start, name.token.end());
                        let owner = format!("voices of scene {scene_name}");
                        let d = Diagnostic::from_catalog(
                            Code::MemberTwice,
                            span,
                            &[("member", name.text), ("owner", &owner)],
                        )
                        .expect("08's template, filled with its holes")
                        .with_item(format!("scene {scene_name}"));
                        out.push(d);
                    }
                }
                for name in names {
                    if profile.voice(name.text).is_some() {
                        continue;
                    }
                    let span = parse.span(name.token.start, name.token.end());
                    let d = Diagnostic::from_catalog(
                        Code::VoiceUnknown,
                        span.clone(),
                        &[
                            ("name", name.text),
                            ("scene", scene_name),
                            ("target", profile.target.name()),
                            ("voices", &listed),
                        ],
                    )
                    .expect("08's template, filled with its holes")
                    .with_item(format!("scene {scene_name}"));
                    let voices = profile.voices.iter().map(|v| v.name);
                    out.push(crate::nearest::with_nearest(d, span, name.text, voices));
                }
            }
        }
    }
    if scenes && !declared {
        out.extend(first_call.map(|d| all_voices(program, d)));
    }
    out
}

/// D-VOICES-UNDECLARED's suggestion where the program has one scene, which
/// then plays every call: `voices all` as its first line, which takes the
/// voices from its music, so a suggestion (diagnostics audit ▸ Part 1).
/// With several scenes, which of them play is the author's to say.
fn all_voices(program: &CheckedProgram<'_>, d: Diagnostic) -> Diagnostic {
    let mut scenes = Vec::new();
    for parse in program.files {
        for scene in parse.file().items().filter(|i| i.kind == ItemKind::Scene) {
            scenes.push((parse, scene));
        }
    }
    let [(parse, scene)] = scenes.as_slice() else {
        return d;
    };
    let Some(name) = scene.name() else {
        return d;
    };
    crate::insertion::first_in_body(d, parse, scene, name.token.end(), "voices all")
}

/// D-SETTING-TWICE at each of a scene's `setting` lines after its first
/// (rulings ▸ Fortieth round 10, question 110), at the line's keyword.
fn second_lines(parse: &Parse, scene: &str, setting: &str, lines: &[Node<'_>]) -> Vec<Diagnostic> {
    let Some(first) = lines.first().and_then(|n| n.words().next()) else {
        return Vec::new();
    };
    let first_line = parse
        .span(first.token.start, first.token.end())
        .line
        .to_string();
    let unspaced = |n: &Node<'_>| n.text().split_whitespace().collect::<String>();
    let first_text = unspaced(&lines[0]);
    lines[1..]
        .iter()
        .filter_map(|n| Some((n, n.words().next()?)))
        .map(|(n, w)| {
            let d = Diagnostic::from_catalog(
                Code::SettingTwice,
                parse.span(w.token.start, w.token.end()),
                &[
                    ("scene", scene),
                    ("setting", setting),
                    ("line", &first_line),
                ],
            )
            .expect("08's template, filled with its holes")
            .with_item(format!("scene {scene}"));
            // A line the same as the first says nothing new, so deleting
            // it changes nothing (rulings ▸ Hundred-twenty-first round 2).
            if unspaced(n) == first_text {
                let (start, end) = n.range();
                crate::deletion::delete(d, parse, start, end)
            } else if setting == "voices" {
                merged(d, parse, lines[0], *n)
            } else {
                d
            }
        })
        .collect()
}

/// `d`, D-SETTING-TWICE at `voices` line `second`, with the suggestion
/// that adds its voices the `first` line lacks to that line and deletes
/// it (diagnostics audit ▸ Part 1 §6): a suggestion, since which voices a
/// scene owns is the author's. None where either line is `voices all`.
fn merged(d: Diagnostic, parse: &Parse, first: Node<'_>, second: Node<'_>) -> Diagnostic {
    let (Some(a), Some(b)) = (
        ldh_syntax::ast::VoicesDecl::cast(first),
        ldh_syntax::ast::VoicesDecl::cast(second),
    ) else {
        return d;
    };
    if a.all() || b.all() {
        return d;
    }
    let mut names: Vec<&str> = a.names().iter().map(|n| n.text).collect();
    for n in b.names() {
        if !names.contains(&n.text) {
            names.push(n.text);
        }
    }
    let (fs, fe) = first.range();
    let (ss, se) = second.range();
    let src = parse.source();
    let (ds, de) = crate::insertion::removal(src, ss, se);
    d.clone()
        .with_suggestion(
            parse.span(fs, fe),
            &src[fs..fe],
            format!("voices {}", names.join(", ")),
        )
        .and_then(|d| d.with_suggestion(parse.span(ds, de), &src[ds..de], ""))
        .unwrap_or(d)
}

/// The target's voices as a sentence lists them: `pulse1, pulse2, wave and
/// noise`.
fn listed(profile: &Profile) -> String {
    let names: Vec<&str> = profile.voices.iter().map(|v| v.name).collect();
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}
