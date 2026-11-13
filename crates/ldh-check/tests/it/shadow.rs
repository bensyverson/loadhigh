//! Shadow mode (`--features ldh-check/core-typing`; crates/ldh-check/src/
//! shadow.rs): `ldh_check::check` takes every diagnostic a judge owns from
//! the elaborator. A test whose expectation a ruling changed states the
//! ruled one, and until the cut-over (plan
//! project/2026-11-12-core-language-plan.md) today's checker still gives
//! the old one without the feature; [`until_cut_over`] names both, and the
//! call site cites the ruling the second follows.

/// Whether the elaborator judges (shadow mode is on).
pub(crate) const CORE_TYPING: bool = cfg!(feature = "core-typing");

/// `today` from today's checker, `ruled` from the elaborator in shadow
/// mode. At the cut-over each call becomes its `ruled`.
pub(crate) fn until_cut_over<T>(today: T, ruled: T) -> T {
    if CORE_TYPING { ruled } else { today }
}
