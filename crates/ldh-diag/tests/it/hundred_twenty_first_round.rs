//! Rulings ▸ Hundred-twenty-first round, in the catalog (leaf `QQybPJ`):
//! L-INEXACT-DEFAULT-FIELD is retired (7), since W-INEXACT-LITERAL already
//! fires at a field default with a fix; D-NO-RETURN is new (5). And the
//! catalog's own doc comment names the test that holds it to 08 where that
//! test is.

use std::fs;

use ldh_diag::{Code, Diagnostic, Fixability, Span};

#[test]
fn l_inexact_default_field_is_retired() {
    assert!(
        !Code::ALL
            .iter()
            .any(|c| c.name() == "L-INEXACT-DEFAULT-FIELD"),
        "the code is retired and never reused (08 ▸ Diagnostics catalog)"
    );
    // What covers it still stands.
    assert!(Code::ALL.contains(&Code::InexactLiteral));
}

#[test]
fn d_no_return_renders_both_remedies() {
    let at = Span {
        file: "t.ldh".into(),
        start: 0,
        end: 1,
        line: 8,
        col: 1,
    };
    assert_eq!(Code::NoReturn.fixability(), Fixability::Never);
    let d = Diagnostic::from_catalog(
        Code::NoReturn,
        at,
        &[
            ("kind", "proc"),
            ("name", "h"),
            ("ty", "Ball?"),
            ("line", "8"),
            ("ret", "a return of type Ball, or return none"),
        ],
    )
    .expect("08's template, filled");
    assert_eq!(
        d.message,
        "proc h returns Ball? but can reach its end at :8 without return"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("end every path with a return of type Ball, or return none")
    );
}

/// Every `crates/…` path the catalog's module comment names exists.
#[test]
fn the_catalogs_doc_comment_names_paths_that_exist() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let src = fs::read_to_string(format!("{root}/crates/ldh-diag/src/catalog.rs"))
        .expect("catalog.rs is readable");
    let head: String = src
        .lines()
        .take_while(|l| l.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    let named: Vec<&str> = head
        .split('`')
        .filter(|s| s.starts_with("crates/"))
        .collect();
    assert!(!named.is_empty(), "the comment names the test:\n{head}");
    for p in named {
        assert!(
            std::path::Path::new(&format!("{root}/{p}")).exists(),
            "catalog.rs names {p}, which does not exist"
        );
    }
}
