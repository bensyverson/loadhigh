//! The catalog changes of rulings ▸ Twenty-fourth round 1 and 3 (open
//! questions 18 and 21) and open question 37: D-NARROWING names what the
//! place is, a row may carry a second ("also") template, D-UNKNOWN-NAME's
//! nearest clause is optional, D-TYPE-MISMATCH exists and is fixable at some
//! sites, and D-BARE-MEMBER names a member written without its dot.

use ldh_diag::{Code, Diagnostic, Fixability, Span, TemplateError};

fn at() -> Span {
    Span {
        file: "a.ldh".to_string(),
        start: 0,
        end: 1,
        line: 1,
        col: 1,
    }
}

#[test]
fn narrowing_names_what_the_place_is() {
    let d = Diagnostic::from_catalog(
        Code::Narrowing,
        at(),
        &[
            ("from", "u16"),
            ("expr", "total"),
            ("to", "u8"),
            ("what", "var"),
            ("field", "hp"),
            // The remedy's clamp is written per site since leaf `cl5jx3`.
            ("clamp", "min(total, 255)"),
        ],
    )
    .unwrap();
    assert_eq!(d.message, "assigning u16 (total) to u8 var hp loses bits");
}

#[test]
fn exclusivity_has_a_second_template_for_a_written_actor() {
    assert!(Code::Exclusivity.also_template().is_some());
    let d = Diagnostic::from_catalog_also(
        Code::Exclusivity,
        at(),
        &[
            ("call", "animate(self, self.body)"),
            ("written", "self"),
            ("callee", "animate"),
            ("beside", "self.body"),
        ],
    )
    .unwrap();
    assert_eq!(
        d.message,
        "animate(self, self.body): self is written by animate, and self.body is passed beside it"
    );
    assert_eq!(d.remedy.as_deref(), Some("pass one, or split the call"));
}

#[test]
fn unknown_name_has_a_wording_with_no_nearest_clause() {
    let d = Diagnostic::from_catalog_also(Code::UnknownName, at(), &[("name", "hurt")]).unwrap();
    assert_eq!(d.message, "hurt is not declared");
    assert_eq!(d.remedy.as_deref(), Some("declare it, or fix the spelling"));
}

#[test]
fn a_code_with_no_second_template_refuses_one() {
    // D-NARROWING was this example until it took the compound wording
    // (rulings ▸ Sixty-seventh round 2).
    assert_eq!(Code::NegateUnsigned.also_template(), None);
    assert!(matches!(
        Diagnostic::from_catalog_also(Code::NegateUnsigned, at(), &[]),
        Err(TemplateError::NoSecondTemplate {
            code: Code::NegateUnsigned
        })
    ));
}

#[test]
fn type_mismatch_is_in_the_catalog_and_fixable_at_some_sites() {
    assert_eq!(Code::TypeMismatch.name(), "D-TYPE-MISMATCH");
    assert_eq!(Code::TypeMismatch.fixability(), Fixability::Sometimes);
    let d = Diagnostic::from_catalog(
        Code::TypeMismatch,
        at(),
        &[
            ("want", "u8"),
            ("place", "field hp"),
            ("got", "bool"),
            ("expr", "alive"),
        ],
    )
    .unwrap();
    assert_eq!(d.message, "expected u8 in field hp, found bool (alive)");
    assert_eq!(
        d.remedy.as_deref(),
        Some("convert it (as), or change the declaration")
    );
}

#[test]
fn bare_member_is_in_the_catalog_and_fixable() {
    assert_eq!(Code::BareMember.name(), "D-BARE-MEMBER");
    assert_eq!(Code::BareMember.fixability(), Fixability::Always);
    let d = Diagnostic::from_catalog(
        Code::BareMember,
        at(),
        &[("name", "Heal"), ("what", "variant"), ("ty", "Action")],
    )
    .unwrap();
    assert_eq!(
        d.message,
        "Heal is a variant of Action, written .Heal; a bare name is never a member or variant"
    );
    // The remedy no longer names the type, which the syntax checkers'
    // `x is Fire` wording does not know (rulings ▸ Twenty-eighth round 1).
    assert_eq!(
        d.remedy.as_deref(),
        Some("write .Heal, or qualify it with its type")
    );
}
