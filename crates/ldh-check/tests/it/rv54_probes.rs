//! Review rv54's probes of aed11ce: event relay detection through locals
//! (core_lang/elab/infer_event_flow.rs, infer_event_writes.rs), the
//! rotation backstop (infer_events.rs, infer_event_types.rs) and the
//! classes it joins (infer_event_classes.rs). Each probe asserted what
//! 04:30, part 12 ▸ Inference that stays ▸ Event payloads (Revisions 14
//! to 25) or the rulings say; rulings ▸ Sixty-seventh round 1 replaced the
//! fixed point the backstop chased (payloads typed once along the relays,
//! then every relay checked), so the probes whose verdict the ruling
//! changed now assert its verdict, each saying why (leaf `omQZhc`).
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).
// file-length: exempt (one review's probes, each red one a finding's reproduction)

use super::core_elab_stmts::probe;

/// A typed `let` whose value is refused keeps its written type (it is
/// known: no Unknown to silence anything), so a later fault at a use of
/// the local is its own error, as today's checker reports it; the
/// elaborator poisons the binder on any error in the value
/// (stmts.rs ▸ `let_stmt`, `.inspect_err(|_| self.poison_binders(pattern))`)
/// and hides it (F3).
#[test]
fn a_typed_let_refused_keeps_its_type() {
    for (src, second) in [
        (
            "proc p() {\n  let t: u8 = w\n  let s: bool = t\n}",
            "expected bool in local s",
        ),
        (
            "proc p() {\n  var t: u8 = w\n  t = f\n}",
            "expected u8 in local t",
        ),
    ] {
        let p = probe(src);
        assert!(
            p.defects.is_empty()
                && p.diags.iter().any(|d| d.starts_with("D-NARROWING"))
                && p.diags.iter().any(|d| d.contains(second)),
            "{src}: {:?} {:?}",
            p.diags,
            p.defects
        );
    }
}
