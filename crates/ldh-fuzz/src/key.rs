//! A failure's key: what groups failures as one defect. It must keep one
//! class one key across seeds and programs, and give two rules two keys.
//!
//! A diagnostic's key is its code and its message as 08's catalog writes
//! it, the template's own words kept and each hole filled by what it
//! holds, abstracted:
//!
//! - a hole of program text (an expression, a fix, a literal, the nearest
//!   names: [`PROGRAM_TEXT`]) is `…`;
//! - a type ([`TYPE_HOLES`]) is kept whole, its width and an array's
//!   length with it (`u16`, `u8[4]`), so a narrowing and a widening key
//!   apart; a type the program declares is `<what it is>` (`<actor>`);
//! - any other hole (a place, a name, a reason) keeps its words, except
//!   that a name is `<what it is>` ([`Names`]), digits are `N`, and a
//!   parenthesized group is `(…)`. What a name is comes from the message:
//!   the word before it (`argument w` is `<param>`, `var k` `<var>`) or
//!   the hole's name (`{param}`); else a top-level declaration's kind
//!   (`<fn>`, `<pool>`), and any other declared name `<name>`. Never from
//!   what else the program declares with that spelling.
//!
//! So `expected px in component x of ((72 as i8), 112), found i8 (72 as
//! i8)` is `expected px in component x of (…), found i8 (…)`, whatever the
//! program's names. A name the program does not declare keeps its text: a
//! built-in (`Actor`, `push`), or a misspelling, which the mutator never
//! makes (it moves names between places, never invents one), so it comes
//! from a seed and is stable. A message no template of its code matches
//! (a hand-written one) is abstracted whole, as a hole of no kind is.

mod names;

use ldh_diag::Code;

use names::{Hole, Shaper};
pub use names::{Names, digits_out};

/// The template holes that hold the program's own text, left out of a
/// key: an expression or a part of one, a fix or an example, a literal
/// and its bound, the names a misspelling is near.
pub const PROGRAM_TEXT: &[&str] = &[
    "expr", "a", "b", "fix", "clamp", "call", "example", "nearest", "test", "subject", "action",
    "written", "ignored", "binds", "operand", "arg", "line", "max", "value", "via",
];

/// The template holes that hold a type.
pub const TYPE_HOLES: &[&str] = &["ty", "want", "got", "from", "to", "a_ty", "b_ty"];

/// The template holes that hold a name, and the kind the hole's name
/// says, if it says one.
const NAME_HOLES: &[(&str, Option<&str>)] = &[
    ("name", None),
    ("param", Some("param")),
    ("local", Some("local")),
    ("field", None),
    ("member", None),
    ("variant", None),
];

fn hole_of(name: &str) -> Hole {
    if TYPE_HOLES.contains(&name) {
        return Hole::Type;
    }
    match NAME_HOLES.iter().find(|(n, _)| *n == name) {
        Some((_, kind)) => Hole::Name(*kind),
        None => Hole::Other,
    }
}

/// One piece of a template: its own text, or a `{name}` hole.
enum Piece<'t> {
    Text(&'t str),
    Hole(&'t str),
}

fn pieces(template: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        if open > 0 {
            out.push(Piece::Text(&rest[..open]));
        }
        out.push(Piece::Hole(&rest[open + 1..open + close]));
        rest = &rest[open + close + 1..];
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest));
    }
    out
}

/// The holes' values when `text` is `pieces` filled, each hole non-empty
/// and as short as lets the rest match; None when it is not.
fn bind<'s>(pieces: &[Piece<'_>], text: &'s str) -> Option<Vec<&'s str>> {
    match pieces.split_first() {
        None => text.is_empty().then(Vec::new),
        Some((Piece::Text(t), rest)) => bind(rest, text.strip_prefix(t)?),
        Some((Piece::Hole(_), [])) => (!text.is_empty()).then(|| vec![text]),
        Some((Piece::Hole(_), rest)) => {
            let ends: Vec<usize> = match rest.first() {
                Some(Piece::Text(t)) => text.match_indices(t).map(|(i, _)| i).collect(),
                _ => text.char_indices().map(|(i, _)| i).collect(),
            };
            ends.into_iter().filter(|e| *e > 0).find_map(|e| {
                let mut values = bind(rest, &text[e..])?;
                values.insert(0, &text[..e]);
                Some(values)
            })
        }
    }
}

/// `message` keyed by `template`, if it is that template filled.
fn templated(template: &str, message: &str, names: &Names) -> Option<String> {
    let ps = pieces(template);
    let values = bind(&ps, message)?;
    let mut values = values.into_iter();
    let mut s = Shaper::new(names);
    for p in &ps {
        match p {
            Piece::Text(t) => s.text(t),
            Piece::Hole(h) => {
                let v = values.next().unwrap_or("");
                if PROGRAM_TEXT.contains(h) {
                    s.elided();
                } else {
                    s.hole(hole_of(h), v);
                }
            }
        }
    }
    Some(s.out)
}

fn templates(code: Code) -> impl Iterator<Item = &'static str> {
    std::iter::once(code.message_template()).chain(code.also_templates().iter().copied())
}

/// A diagnostic's class: its code and its message keyed by the first of
/// its code's templates it fills, or abstracted whole.
pub fn message_class(code: Code, message: &str, names: &Names) -> String {
    let body = templates(code)
        .find_map(|t| templated(t, message, names))
        .unwrap_or_else(|| names.shape(message));
    format!("{} {body}", code.name())
}

/// The class of one line of the elaborator's probe: a diagnostic
/// (`CODE [subject] message | remedy`, or a desugarer's `CODE message`),
/// or a defect (`[subject] what: particulars`) by its words before the
/// particulars.
pub fn line_class(line: &str, names: &Names) -> String {
    let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
    let Some(code) = Code::from_name(head) else {
        return defect_class(line, names);
    };
    let Some(after) = rest.strip_prefix('[') else {
        return message_class(code, rest, names);
    };
    // The subject may hold `] ` and the message ` | `: the message is
    // where one of the code's templates matches.
    let starts = after.match_indices("] ").map(|(i, _)| i + 2);
    for s in starts.clone() {
        let region = &after[s..];
        let ends = region
            .match_indices(" | ")
            .map(|(i, _)| i)
            .chain([region.len()]);
        for e in ends {
            let message = &region[..e];
            if let Some(body) = templates(code).find_map(|t| templated(t, message, names)) {
                return format!("{} {body}", code.name());
            }
        }
    }
    let region = starts.map(|s| &after[s..]).next().unwrap_or(after);
    let message = region.split(" | ").next().unwrap_or(region);
    message_class(code, message, names)
}

/// A defect's or other line's words before its particulars (`a cast with
/// no conversion`), its subject in brackets left out.
fn defect_class(line: &str, names: &Names) -> String {
    let what = match line.strip_prefix('[') {
        Some(after) => after.split_once("] ").map_or(after, |(_, w)| w),
        None => line,
    };
    names.shape(what.split(':').next().unwrap_or(what).trim())
}
