//! Who owns a voice (04 §7a; rulings ▸ Thirty-fifth round 1, question 75).
//!
//! D-VOICE-UNKNOWN: a scene's `voices` names something that is not one of
//! the target's voices. D-VOICES-UNDECLARED: the program plays a voice
//! through `std.sound` and no scene declares `voices`, so every such call
//! would stop the interpreter. Only the program's own calls count, never a
//! call made inside another std module (`std.sequencer`'s), nor a
//! `std.sound` item that acts on no voice (open question 107, option (a)).
//! A file with no scene is not a whole game (a std module, one file of a
//! program checked alone), so it is never told to declare one. A call
//! through a selective import, `use std.sound { pulse }`, counts as
//! `sound.pulse` (std_members.rs ▸ imported_callee).
//!
//! Also the scene's settings named twice (rulings ▸ Fortieth round 10,
//! question 110): a voice twice in one line is D-MEMBER-TWICE, and a second
//! `voices` or `sprites cycle` line D-SETTING-TWICE, at the later one.

use ldh_diag::{Code, Diagnostic};
use ldh_std::Module;
use ldh_syntax::Parse;
use ldh_syntax::ast::{ItemKind, Node};
use ldh_target::Profile;

use crate::check::Checker;
use crate::check_sources::DEFAULT_TARGET;
use crate::program::CheckedProgram;

/// The `std.sound` procs that act on a voice: a strike, a tune, a stop, a
/// setting of one voice (`sweep` is pulse one's, `shape` the wave
/// voice's). `master` acts on no voice, so it is not here.
pub(crate) const VOICE_PROCS: [&str; 8] = [
    "pulse", "sweep", "wave", "shape", "noise", "tune", "stop", "pan",
];

impl<'a> Checker<'a, '_> {
    /// Keeps D-VOICES-UNDECLARED for the program's first call of a
    /// [`VOICE_PROCS`] proc of `std.sound`; `callee` is the call's
    /// qualified std callee, written over `start..end`.
    pub fn note_voice_call(&mut self, callee: &str, start: usize, end: usize) {
        if self.out.first_voice_call.is_some() {
            return;
        }
        let Some(member) = callee.strip_prefix(Module::Sound.name()) else {
            return;
        };
        let Some(proc_name) = member.strip_prefix('.') else {
            return;
        };
        if !VOICE_PROCS.contains(&proc_name) {
            return;
        }
        let call = format!("{}.{proc_name}", Module::Sound.name());
        let d = self.diagnostic(Code::VoicesUndeclared, start, end, &[("call", &call)]);
        self.out.first_voice_call = Some(d);
    }
}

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
                        span,
                        &[
                            ("name", name.text),
                            ("scene", scene_name),
                            ("target", profile.target.name()),
                            ("voices", &listed),
                        ],
                    )
                    .expect("08's template, filled with its holes")
                    .with_item(format!("scene {scene_name}"));
                    out.push(d);
                }
            }
        }
    }
    if scenes && !declared {
        out.extend(first_call);
    }
    out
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
    lines[1..]
        .iter()
        .filter_map(|n| n.words().next())
        .map(|w| {
            Diagnostic::from_catalog(
                Code::SettingTwice,
                parse.span(w.token.start, w.token.end()),
                &[
                    ("scene", scene),
                    ("setting", setting),
                    ("line", &first_line),
                ],
            )
            .expect("08's template, filled with its holes")
            .with_item(format!("scene {scene}"))
        })
        .collect()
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
