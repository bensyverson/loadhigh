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

/// Lower109: a real limit of the machine (a canvas past the background's
/// 256 tiles) is a failed build with the lowering's own remedy, not a
/// construct the backend lacks, so it never says the backend is catching
/// up.
#[test]
fn a_limit_is_a_failed_build_with_its_own_remedy() {
    let e = ldh::ir::lower_error(
        "g.ldh",
        ldh_lower::LowerError::Limit {
            what: "canvas `b`'s 128 tiles, from tile 129, past the 256".into(),
            remedy: "make a canvas smaller".into(),
        },
    );
    assert_eq!(e.code, ErrorCode::BuildFailed);
    assert_eq!(
        e.message,
        "canvas `b`'s 128 tiles, from tile 129, past the 256"
    );
    assert!(
        e.remedy.starts_with("make a canvas smaller"),
        "{}",
        e.remedy
    );
    assert!(!e.remedy.contains("catching up"), "{}", e.remedy);
    assert!(!e.message.contains("does not lower"), "{}", e.message);
}
