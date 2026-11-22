//! D-PALETTE-NAME's leading character (leaf `ZouqXa`): gbcli requires
//! `[a-z][a-z0-9_]*`, so a palette name that starts with `_` is refused by
//! gbcli on deserialization and stops the whole conversion — and until
//! this leaf `ldh check` passed it clean, because `is_palette_name` took a
//! leading `_` for a palette name. A name that starts with a letter and
//! keeps gbcli's alphabet is still legal, wherever the `_` falls.

use ldh_diag::{Code, Diagnostic, Severity};

fn report(src: &str) -> (Vec<Diagnostic>, bool) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    let checked = ldh_check::check(&parses);
    let accepted = checked.runnable().is_some();
    (checked.diagnostics, accepted)
}

fn game(palette: &str) -> String {
    format!(
        "palette {palette} (white, lightgray, darkgray, black)\nscene Play {{\n  wait 1\n}}\nstart Play\n"
    )
}

fn palettes(diags: &[Diagnostic]) -> Vec<&Diagnostic> {
    diags
        .iter()
        .filter(|d| d.code == Code::PaletteName)
        .collect()
}

/// `palette _p` passes gbcli's deserialization as no name it accepts, so
/// D-PALETTE-NAME refuses it at the name, with a remedy that says the
/// leading character is the fault and no fix (no rename is determined).
#[test]
fn a_leading_underscore_is_refused_by_name() {
    let (diags, accepted) = report(&game("_p"));
    assert!(!accepted, "palette _p is accepted:\n{diags:#?}");
    let errors = palettes(&diags);
    assert_eq!(errors.len(), 1, "{diags:#?}");
    let e = errors[0];
    assert_eq!(e.severity, Severity::Error);
    assert!(
        e.message.contains("starts with a letter"),
        "message does not say what is wrong: {}",
        e.message
    );
    assert_eq!((e.primary.line, e.primary.col), (1, 9), "{e:#?}");
    assert!(
        e.remedy
            .as_deref()
            .is_some_and(|r| r.contains("start") || r.contains("letter")),
        "remedy does not say how to fix it: {:?}",
        e.remedy
    );
    assert!(e.fixes.is_empty(), "a rename is offered: {e:#?}");
}

/// The near misses stay legal: a `_` after the first letter, and a digit
/// after it, are inside gbcli's alphabet.
#[test]
fn an_underscore_or_digit_after_the_first_letter_is_still_a_palette_name() {
    for name in ["p_", "p_2", "p2", "palette_2"] {
        let (diags, accepted) = report(&game(name));
        assert!(accepted, "palette {name} is refused:\n{diags:#?}");
        assert!(palettes(&diags).is_empty(), "palette {name}:\n{diags:#?}");
    }
}
