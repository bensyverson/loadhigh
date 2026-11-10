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

/// Every module but the platformer checks clean (there are none yet; the
/// loop is the rule the next module joins).
#[test]
fn every_other_module_checks_clean() {
    for m in Module::ALL {
        if m == Module::Platformer {
            continue;
        }
        assert_eq!(diagnostics(m), [], "{}", m.path());
    }
}

/// std.platformer checks clean except where 05's bodies and 02 disagree:
/// eight procs and fns take a parameter named `pos`, a built-in name the
/// checker refuses to shadow (02 ▸ Notes: D-SHADOWS-BUILTIN). That is open
/// question 45 in design/11-open-questions.md, not a defect of either side.
/// When it is ruled, this test fails and becomes "checks clean".
#[test]
fn the_platformer_checks_clean_but_for_open_question_45() {
    let src: Vec<&str> = Module::Platformer.source().lines().collect();
    let mut heads = Vec::new();
    for (line, code, message) in diagnostics(Module::Platformer) {
        assert_eq!(code, "D-SHADOWS-BUILTIN", "{line}: {message}");
        assert_eq!(message, "parameter pos shadows the built-in pos", "{line}");
        let text = src[line as usize - 1];
        heads.push(text.split_inclusive('(').next().unwrap_or(text));
    }
    let expected = [
        "proc step(",
        "proc move_x(",
        "proc move_y(",
        "proc touch(",
        "fn box_left(",
        "fn box_right(",
        "fn box_top(",
        "fn box_bottom(",
    ];
    assert_eq!(heads, expected);
}
