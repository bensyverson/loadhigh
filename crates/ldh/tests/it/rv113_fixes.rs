//! Review rv113 F8's second half (leaf 37VvNc): what `ldh build` says when
//! ldh-gb refuses a program.

use ldh::build::emit_error;
use ldh_gb::EmitError;
use ldh_help::ErrorCode;

/// Malformed LIR is a lowering defect, not a construct the backend is
/// catching up to: its remedy says to report it, as a lowering's internal
/// error does (`ldh ir`'s `lower_error`).
#[test]
fn malformed_lir_is_reported_as_a_compiler_defect() {
    let e = emit_error("g.ldh", EmitError::Lir("an empty slot group".into()));
    assert_eq!(e.code, ErrorCode::Unsupported);
    assert!(e.message.contains("malformed LIR"), "{}", e.message);
    assert!(e.remedy.contains("compiler defect"), "{}", e.remedy);
    assert!(!e.remedy.contains("catching up"), "{}", e.remedy);
}

/// A construct with no pattern-table row is one the backend has yet to
/// build: the interpreter runs it meanwhile.
#[test]
fn a_missing_row_points_at_the_interpreter() {
    let e = emit_error("g.ldh", EmitError::NoRow("a u16 comparison".into()));
    assert_eq!(e.code, ErrorCode::Unsupported);
    assert!(e.remedy.contains("ldh run g.ldh"), "{}", e.remedy);
}
