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
        if m == Module::Bigsprite {
            continue;
        }
        assert_eq!(diagnostics(m), [], "{}", m.path());
    }
}

/// `std.bigsprite` alone: the checker cannot type `tile_at` and `settile`
/// through `mend`'s bare `map` parameter, with no tileset to read (a
/// program with one tileset reports the same two when it `use`s the module,
/// though the source inlined there checks clean). Exact, so fixing the
/// checker fails this test and the allowance goes.
#[test]
fn std_bigsprite_has_only_the_two_known_checker_gaps() {
    let got: Vec<(u32, String)> = diagnostics(Module::Bigsprite)
        .into_iter()
        .map(|(line, code, msg)| (line, format!("{code}: {msg}")))
        .collect();
    assert_eq!(
        got,
        [
            (83, "D-CHECKER-GAP: the checker cannot type this yet: the result of tile_at".to_owned()),
            (83, "D-CHECKER-GAP: the checker cannot type this yet: no type for parameter tile of settile".to_owned()),
        ]
    );
}
