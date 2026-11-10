//! The line breaker `say` and `dialog` wrap by (05 ▸ Text and font ▸ Line
//! breaking, Revision 13): where a text may break, from the classes and
//! [`break_allowed`], and where each line of a box ends. The interpreter and
//! the compiler call [`next_line`]; the ROM's wrapper runs the same rules
//! over [`crate::PAIR_TABLE`], and the oracle compares the three.
//!
//! Positions are indexes into the text's characters.

use crate::linebreak::{BreakClass, Gap, break_allowed, break_class};

/// A place a line may end: the line keeps `text[..end]` and the next starts
/// at `text[resume]`. `resume` is past `end` by the run of spaces the break
/// drops, or equal to it where two characters touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opportunity {
    pub end: usize,
    pub resume: usize,
}

/// One line of a wrapped text: `text[start..end]`, drawn as is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    /// No opportunity fitted, so the line ended after the last glyph that
    /// fits: a word wider than the box (L-WORD-WIDER-THAN-BOX).
    pub forced: bool,
}

/// Where the line starting at `start` ends, and where the next begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineEnd {
    pub line: Line,
    pub resume: usize,
}

/// Every break opportunity in `text`, in order. A run of spaces with
/// nothing before it (the text's start) is none; a run that reaches the
/// text's end is one, so trailing spaces never force a line of their own.
pub fn opportunities(text: &[char]) -> Vec<Opportunity> {
    let class = |i: usize| break_class(text[i]);
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if class(i) == BreakClass::Space {
            let run_end = (i..text.len())
                .find(|&j| class(j) != BreakClass::Space)
                .unwrap_or(text.len());
            let breaks = i > 0
                && (run_end == text.len()
                    || break_allowed(class(i - 1), Gap::Spaces, class(run_end)));
            if breaks {
                out.push(Opportunity {
                    end: i,
                    resume: run_end,
                });
            }
            i = run_end;
            continue;
        }
        let next = i + 1;
        if next < text.len()
            && class(next) != BreakClass::Space
            && break_allowed(class(i), Gap::Adjacent, class(next))
        {
            out.push(Opportunity {
                end: next,
                resume: next,
            });
        }
        i = next;
    }
    out
}

/// The line of a `box_px`-wide box that starts at `start`: the rest of the
/// text if it fits, else up to the last opportunity whose text fits, else
/// (a word wider than the box) after the last glyph that fits, and at least
/// one glyph so that wrapping always ends. `width` is each glyph's advance.
/// This is the one function that decides a break.
pub fn next_line(
    text: &[char],
    opportunities: &[Opportunity],
    start: usize,
    width: impl Fn(char) -> u32,
    box_px: u32,
) -> LineEnd {
    let mut used = 0u32;
    let mut fit = start;
    while fit < text.len() {
        let w = used.saturating_add(width(text[fit]));
        if w > box_px {
            break;
        }
        used = w;
        fit += 1;
    }
    let line = |end, forced| Line { start, end, forced };
    if fit == text.len() {
        return LineEnd {
            line: line(fit, false),
            resume: fit,
        };
    }
    let taken = opportunities
        .iter()
        .rev()
        .find(|o| start < o.end && o.end <= fit);
    match taken {
        Some(o) => LineEnd {
            line: line(o.end, false),
            resume: o.resume,
        },
        None => {
            let end = fit.max(start + 1);
            LineEnd {
                line: line(end, true),
                resume: end,
            }
        }
    }
}

/// Every line of `text` in a `box_px`-wide box, by [`next_line`].
pub fn wrap(text: &[char], width: impl Fn(char) -> u32, box_px: u32) -> Vec<Line> {
    let ops = opportunities(text);
    let mut out = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let next = next_line(text, &ops, start, &width, box_px);
        out.push(next.line);
        start = next.resume;
    }
    out
}
