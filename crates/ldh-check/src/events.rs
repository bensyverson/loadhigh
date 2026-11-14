//! Events in the walk (rulings ▸ Eighty-first round 1 and 4): an event's
//! payload is declared by a top-level `event` item, so a handler's binders
//! take the declared types. Every refusal of an `emit` or a handler
//! against the declaration, or of one that names no declaration, is the
//! elaborator's (core_lang/elab/events.rs); the walk only types what the
//! `emit` passes and checks the declaration's written types.

/// D-POOL-TYPE-PLACE's place word for a value of an event's payload,
/// named `{value} of event {event}` (`value p of event Hit`).
pub(crate) const EVENT_VALUE_PLACE: &str = "value";
