//! An `sfx` declared inline as one tone, `sfx blip: tone E6 to A6 for 4`
//! (rulings ▸ Ninety-fourth round 5, question 608; 03 ▸ An `sfx` declared
//! inline): its notes and length into the typed AST (`AssetData::Tone`),
//! and its refusals: a word that is no note from C2 to C8 (D-TONE-NOTE, at
//! the word) and a length outside 1 to 255 ticks (D-COUNT-RANGE, at the
//! count). A refused tone has no data.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{AssetData, Tone};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Item, Name};

use super::Elab;

/// The lowest and highest notes a tone takes, in semitones above C1: C2
/// and C8, the pulse voices' range and std.sound's `PERIODS` table.
const LOWEST: u8 = 12;
const HIGHEST: u8 = 84;

/// The longest tone, in ticks: its counter is a byte.
const LONGEST: i64 = 255;

/// Note `word` in semitones above C1: a letter A to G, an `s` for a sharp
/// on C, D, F, G or A, and an octave digit, from C2 to C8; None for any
/// other word.
pub(super) fn note(word: &str) -> Option<u8> {
    let b = word.as_bytes();
    let (letter, rest) = b.split_first()?;
    let step: i32 = match letter {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let (sharp, octave) = match rest {
        [b's', o] if !matches!(letter, b'E' | b'B') => (1, o),
        [o] => (0, o),
        _ => return None,
    };
    if !octave.is_ascii_digit() {
        return None;
    }
    let n = (i32::from(octave - b'0') - 1) * 12 + step + sharp;
    u8::try_from(n)
        .ok()
        .filter(|n| (LOWEST..=HIGHEST).contains(n))
}

/// A length as written, when it counts 1 to 255 ticks.
fn length(text: &str) -> Option<u8> {
    let v = crate::expr::parse_int(text)?;
    (1..=LONGEST)
        .contains(&v)
        .then(|| u8::try_from(v).ok())
        .flatten()
}

/// The tone of `item`, an inline `sfx`; None for the file form. A refused
/// note or length gives no data, as the refusal is reported.
pub(super) fn data(item: &Item<'_>) -> Option<AssetData> {
    let t = item.sfx_tone()?;
    let from = note(t.from()?.text)?;
    let to = match t.to() {
        Some(n) => note(n.text)?,
        None => from,
    };
    let ticks = length(t.length()?)?;
    Some(AssetData::Tone(Tone { from, to, ticks }))
}

impl Elab<'_, '_> {
    /// D-TONE-NOTE at each word of `item`'s tone that is no note, and
    /// D-COUNT-RANGE at a length outside 1 to 255.
    pub(super) fn tone_refusals(&mut self, parse: &Parse, item: &Item<'_>, name: &str) {
        let Some(t) = item.sfx_tone() else {
            return;
        };
        let mut out = Vec::new();
        let notes = [t.from(), t.to()].into_iter().flatten();
        for n in notes.filter(|n: &Name<'_>| note(n.text).is_none()) {
            out.push(diagnostic(
                parse,
                Code::ToneNote,
                (n.token.start, n.token.end()),
                &[("name", name), ("note", n.text)],
            ));
        }
        if let (Some(text), Some(at)) = (t.length(), t.length_token())
            && length(text).is_none()
        {
            let d = diagnostic(
                parse,
                Code::CountRange,
                (at.start, at.end()),
                &[
                    ("form", "for"),
                    ("value", text),
                    ("min", "1"),
                    ("max", "255"),
                ],
            );
            let span = parse.span(at.start, at.end());
            out.push(crate::counts::clamped(d, span, text, 1, 255));
        }
        if out.is_empty() {
            return;
        }
        self.label = format!("sfx {name}");
        self.report_moved(out);
    }
}

fn diagnostic(parse: &Parse, code: Code, at: (usize, usize), args: &[(&str, &str)]) -> Diagnostic {
    Diagnostic::from_catalog(code, parse.span(at.0, at.1), args)
        .expect("08's template, filled with its holes")
}
