//! Review rv210's fixes beyond its probes (rv210_probes.rs; leaf `pidCUv`).

use ldh_interp::{RunError, Unsupported};

/// A checker defect's remedy says so, and not that the interpreter cannot
/// run it yet (F2); a construct not built yet keeps that remedy.
#[test]
fn a_checker_defect_stop_is_not_a_construct_not_built_yet() {
    for what in ldh_interp::CHECKER_DEFECTS {
        let e = ldh::game::run_error(&RunError::Unsupported(Unsupported::new(what, "f()")));
        assert!(!e.remedy.contains("yet"), "{}", e.remedy);
        assert!(e.remedy.contains("checker defect"), "{}", e.remedy);
        assert!(!e.message.contains("yet"), "{}", e.message);
    }
    let e = ldh::game::run_error(&RunError::Unsupported(Unsupported::new(
        "this statement",
        "x",
    )));
    assert!(e.remedy.contains("cannot run it yet"), "{}", e.remedy);
}
