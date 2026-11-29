//! Which part of the checker reports a diagnostic: the elaborator (design
//! part 12 ▸ Typing) owns every code one of its three judges owns and
//! every code the walk over the CST gave before its typing was deleted
//! (question 428 (c)); the CST passes after it (the effect pass, the flow
//! walk, the declaration checks) report their own, never merged away
//! (project/2026-11-12-judge-emission-inventory.md). A refusal of the
//! elaborator's under any other code is kept where those leave no error,
//! so a program is never left with no typed AST and no error.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};

/// Whether a judge owns `code` (part 12 ▸ Typing: `fit`, `operands`,
/// `place`).
pub(crate) fn judge_owned(code: Code) -> bool {
    matches!(
        code,
        Code::TypeMismatch
            | Code::Narrowing
            | Code::LiteralRange
            | Code::InexactLiteral
            | Code::OptionalResult
            | Code::EmitMismatch
            | Code::MixedTypes
            | Code::DivideByZero
            | Code::NegateUnsigned
            | Code::LetReassigned
            | Code::RomWrite
            | Code::BuiltinReadonly
            | Code::ProtocolFieldReadonly
            | Code::ParamReadonly
    )
}

/// Whether `code` is emitted by the elaborator, the desugarer or the Core
/// resolver, and by no check of the walk. D-INOUT-UNMARKED (08 Revision
/// 102) sits at an argument position, not in a judge, so it is no judge's
/// code; the rest are the walk's checks whose every report the elaborator
/// or the resolver already gave word for word, moved by deleting the
/// walk's (question 428; design part 12 Revision 70), or moved into the
/// elaborator with the walk's wording (Revision 79: D-TARGETS-SHAPE,
/// D-WAIT-ZERO, W-UNREACHABLE for a recycling spawn's `else`, a payload's
/// D-ARG-ORDER and D-ARG-TWICE, whose call half is the desugarer's;
/// Revision 83: D-AMBIGUOUS-NAME and L-SHADOWS-FRAME, the resolver's,
/// and D-HOLE-FORMAT; Revision 86: D-BARE-MEMBER and D-UNION-EQUALITY; Revision 87:
/// D-NESTING-TOO-DEEP, the desugarer's depth limit; Revisions 93 and 94:
/// D-UNKNOWN-EDITION and D-TEXT-OUTSIDE-MAP, new; Revision 104:
/// D-BLIT-OUTSIDE-MAP, new; 08 Revision 240: D-TEXT-EQUALITY, new; 08 Revision 430:
/// D-TEXT-TOO-LONG, new; 08 Revision 632: L-SFX-VOICE-OWNED, new, judged
/// where the played name resolves; 08 Revision 851: D-HOLE-ROW-UNNAMED,
/// new; 08 Revision 1140: D-VARIABLE-FONT-FIXED-ONLY and
/// D-SPEED-FIXED-FONT, new; 08 Revision 1331: D-PALETTE-WRITE-ONLY,
/// new; 08 Revision 1955: D-CHOICE-TOO-WIDE, new). The rest are the
/// walk's last codes, whose typing was deleted (part 12 Revision 90): its
/// reports of them are the elaborator's, the desugarer's and the
/// resolver's now, each kept whatever else is reported. A CST post-pass
/// may give one too (every_zero.rs, effects/cfg.rs, the flow walk): its
/// report is never merged away.
pub(crate) fn elaborator_only(code: Code) -> bool {
    matches!(
        code,
        Code::InoutUnmarked
            | Code::ShadowsField
            | Code::OptionalValue
            | Code::NotSingleKind
            | Code::UnwrapNotLocal
            | Code::TestOnly
            | Code::RegisterWriteOnly
            | Code::PaletteWriteOnly
            | Code::TargetsShape
            | Code::ArgOrder
            | Code::ArgTwice
            | Code::WaitZero
            | Code::Unreachable
            | Code::AmbiguousName
            | Code::HoleFormat
            | Code::HoleRowUnnamed
            | Code::ShadowsFrame
            | Code::BareMember
            | Code::UnionEquality
            | Code::TextEquality
            | Code::NestingTooDeep
            | Code::UnknownName
            | Code::AnnotationNeeded
            | Code::NeverNone
            | Code::OptionalUnchecked
            | Code::ArgCount
            | Code::ShadowsLocal
            | Code::ShadowsBuiltin
            | Code::MemberTwice
            | Code::TypeAsValue
            | Code::PoolTypePlace
            | Code::UnknownFrame
            | Code::UnknownEdition
            | Code::TextOutsideMap
            | Code::TextTooLong
            | Code::ChoiceTooWide
            | Code::BlitOutsideMap
            | Code::BlitCanvasHandle
            | Code::StampSpriteHandle
            | Code::FixedRowUndeclared
            | Code::HudOverlay
            | Code::SfxVoiceOwned
            | Code::VariableFontFixedOnly
            | Code::SpeedFixedFont
    )
}

/// Whether the checker takes every diagnostic of `code` from the
/// elaborator. Public through `core_lang::debug` for ldh-fuzz.
pub fn from_elaborator(code: Code) -> bool {
    judge_owned(code) || elaborator_only(code)
}

/// The CST passes' diagnostics `walk` with the elaborator's `elab` and the
/// desugarer's and Core resolver's `earlier`: each of a code the
/// elaborator owns, and, where those leave no error, every other refusal
/// of theirs too, so a program is refused when the elaborator refuses it;
/// an error elsewhere already refuses it, and their others there are most
/// often the same fault seen again (one fault, one error: rulings ▸
/// Fifty-eighth round).
///
/// `sole` are the elaborator's diagnostics that are the only report of
/// their fault (a pool parameter's kind that names nothing): kept beside
/// the passes' errors too (review rv70 F2).
pub(crate) fn merge(
    mut walk: Vec<Diagnostic>,
    elab: Vec<Diagnostic>,
    earlier: Vec<Diagnostic>,
    sole: Vec<Diagnostic>,
    kept: Vec<Diagnostic>,
) -> Vec<Diagnostic> {
    let error = |d: &Diagnostic| d.severity == ldh_diag::Severity::Error;
    if walk.iter().any(error) {
        walk.extend(sole);
    }
    let kept_set = Bag::of(&kept);
    let elab = elab.into_iter().filter(|d| !kept_set.holds(d));
    let (owned, mut others): (Vec<Diagnostic>, Vec<Diagnostic>) =
        elab.partition(|d| from_elaborator(d.code));
    // The resolver's kept diagnostics are in `earlier` too: once is enough
    // (a copy sorted apart from its twin by another report at its start
    // escapes the final dedup).
    let earlier = earlier.into_iter().filter(|d| !kept_set.holds(d));
    // The desugarer's D-TYPE-MISMATCH (a destructuring's count) is a
    // judge's code, so the elaborator's own: kept as its are.
    let (earlier_owned, earlier_others): (Vec<Diagnostic>, Vec<Diagnostic>) =
        earlier.partition(|d| from_elaborator(d.code));
    drop(kept_set);
    // A member written bare (elab/bare_members.rs) is its name's one
    // report: the walk's D-UNKNOWN-NAME there goes, as the resolver's does
    // (review rv85 F3).
    let bare: HashSet<(String, usize)> = kept
        .iter()
        .filter(|d| d.code == Code::BareMember)
        .map(|d| (d.primary.file.clone(), d.primary.start))
        .collect();
    if !bare.is_empty() {
        walk.retain(|d| {
            d.code != Code::UnknownName
                || !bare.contains(&(d.primary.file.clone(), d.primary.start))
        });
    }
    // A read through a narrowed name the flow walk finds stale is its one
    // report there, at the name: the elaborator's of a field through it,
    // which starts at the same byte, is that read seen again (review
    // rv66b F1).
    let stale: HashSet<(String, usize)> = walk
        .iter()
        .filter(|d| d.code == Code::OptionalUnchecked)
        .map(|d| (d.primary.file.clone(), d.primary.start))
        .collect();
    let fresh = |d: &Diagnostic| {
        d.code != Code::OptionalUnchecked
            || !stale.contains(&(d.primary.file.clone(), d.primary.start))
    };
    walk.extend(kept.into_iter().filter(fresh));
    others.extend(earlier_others);
    walk.extend(owned.into_iter().filter(fresh));
    walk.extend(earlier_owned);
    if !walk.iter().any(error) {
        // A warning both give is the walk's.
        let given: HashSet<(Code, &str, usize, usize)> = walk.iter().map(place).collect();
        let others: Vec<Diagnostic> = others
            .into_iter()
            .filter(|d| !given.contains(&place(d)))
            .collect();
        walk.extend(others);
    }
    walk
}

/// A diagnostic's code and where it points.
fn place(d: &Diagnostic) -> (Code, &str, usize, usize) {
    (d.code, &d.primary.file, d.primary.start, d.primary.end)
}

/// Diagnostics found by equality in about constant time, by their code
/// and place first (a `Vec::contains` per diagnostic was quadratic in the
/// moved refusals: review rv84a F4).
struct Bag<'d>(HashMap<(Code, &'d str, usize, usize), Vec<&'d Diagnostic>>);

impl<'d> Bag<'d> {
    fn of(ds: &'d [Diagnostic]) -> Self {
        let mut map: HashMap<_, Vec<&Diagnostic>> = HashMap::new();
        for d in ds {
            map.entry(place(d)).or_default().push(d);
        }
        Self(map)
    }

    fn holds(&self, d: &Diagnostic) -> bool {
        self.0.get(&place(d)).is_some_and(|ds| ds.contains(&d))
    }
}
