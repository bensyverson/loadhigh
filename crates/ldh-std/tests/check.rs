//! Every embedded module checks clean through ldh-syntax and ldh-check, as
//! `ldh check` would check it alone.
//!
//! These live here rather than in `crates/ldh`'s tests, as ldh-help's example
//! check does: the checker is a dev-dependency, so the library stays free of
//! it while the sources and their check sit side by side.

use ldh_std::Module;

/// What `ldh check` reports for one module: `(line, code, message)`, its
/// syntax errors if it has any, else the checker's diagnostics.
fn diagnostics(m: Module) -> Vec<(u32, String, String)> {
    let parse = ldh_syntax::check(m.file(), m.source());
    let found = if parse.errors().is_empty() {
        let parses = [parse];
        ldh_check::check(&parses).diagnostics
    } else {
        parse.errors().to_vec()
    };
    found
        .iter()
        .map(|d| (d.primary.line, d.code.name().to_owned(), d.message.clone()))
        .collect()
}

/// Every module checks clean. std.platformer's `pos` parameters are
/// allowed since rulings ▸ Twenty-ninth round 10 (open question 45): an
/// actor's own built-ins are guarded only inside an actor.
#[test]
fn every_module_checks_clean() {
    for m in Module::ALL {
        assert_eq!(diagnostics(m), [], "{}", m.path());
    }
}
