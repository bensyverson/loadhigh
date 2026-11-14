//! Shadow mode (plan project/2026-11-12-core-language-plan.md ▸ stage 3):
//! with the cargo feature `core-typing`, a diagnostic whose code one of
//! design part 12's three judges owns comes from the elaborator alone, and
//! today's checker drops its own emissions at the judges' sites, by site,
//! not by code (project/2026-11-12-judge-emission-inventory.md: the same
//! codes are emitted by checks no judge owns, which keep them). The suites
//! run under it are the oracle; what fails is the difference to classify.
//!
//! `cargo test --workspace --features ldh-check/core-typing`

use ldh_diag::{Code, Diagnostic};

/// Whether shadow mode is on.
pub(crate) const ON: bool = cfg!(feature = "core-typing");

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

/// Whether `code` is emitted by the elaborator and by no check of today's
/// checker, which gets it at the cut-over: shadow mode reports it from the
/// elaborator, as it does a judge's, with no site of today's to drop.
/// D-INOUT-UNMARKED (08 Revision 102) sits at an argument position, not in
/// a judge, so it is no judge's code.
pub(crate) fn elaborator_only(code: Code) -> bool {
    matches!(code, Code::InoutUnmarked)
}

/// Whether shadow mode takes `code` from the elaborator. Public through
/// `core_lang::debug` for ldh-fuzz, which compares the two checkers on
/// these codes in the default build.
pub fn from_elaborator(code: Code) -> bool {
    judge_owned(code) || elaborator_only(code)
}

/// Pushes `d`, emitted at a judge's site in today's checker, unless shadow
/// mode gives that site to the elaborator.
pub(crate) fn judge_site(out: &mut Vec<Diagnostic>, d: Diagnostic) {
    if !ON {
        out.push(d);
    }
}
