//! The last of the walk's checks moved out of it before its typing was
//! deleted (question 428 (c), leaf `n3OK3g`, seventh slice; design part 12
//! ▸ Where the checks no judge owns live): each is the elaborator's now,
//! with the walk's wording, span and remedy.

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

/// The elaborator's own diagnostics for `src`, as `CODE [text] message |
/// remedy`.
fn elaborators(src: &str) -> Vec<String> {
    ldh_check::core_lang::debug::elaborated(&parses(src)).diags
}

/// The checker's diagnostics for `src`, as `CODE [text] message`.
fn all(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} [{}] {}",
                d.code.name(),
                &src[d.primary.start..d.primary.end],
                d.message
            )
        })
        .collect()
}

// ---- D-UNKNOWN-NAME for a written type ------------------------------------

/// A declaration's written type that names nothing names the declared
/// names nearest in spelling, as a value's name does.
#[test]
fn an_undeclared_declared_type_names_the_nearest() {
    let src = "record Foe { hp: u8 }\nvar foes: Foe[4]\nvar i: fooes.Index = 0\n";
    let got = elaborators(src);
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-UNKNOWN-NAME [fooes] fooes is not declared; nearest: foes")),
        "{got:#?}"
    );
}

/// A local's written type names no local nearest, since a local is no
/// type (08 Revision 1063, leaf `8nOxFM`; it named `shield` before), but
/// the declared types still.
#[test]
fn an_undeclared_local_type_names_types_not_locals_nearest() {
    let src = "record Shields { hp: u8 }\nproc p() {\n  let shield = 1\n  let x: Shield = 2\n}\n";
    let got = elaborators(src);
    assert!(
        got.iter()
            .any(|d| d
                .starts_with("D-UNKNOWN-NAME [Shield] Shield is not declared; nearest: Shields |")),
        "{got:#?}"
    );
}

/// `f.Index` with `f` a field of the owner says a typed index is of a
/// top-level array, over the whole written type (rulings ▸ Forty-eighth
/// round 25), in a field's type and in a local's.
#[test]
fn a_fields_typed_index_says_it_is_top_level() {
    let src = "actor Hero 8x8 {\n  marks: u8[300] = [for i in 0..300: 0]\n  cur: marks.Index = 0\n  let c: marks.Index = 0\n}\n";
    let got = elaborators(src);
    let line = "D-UNKNOWN-NAME [marks.Index] marks.Index is not declared | a typed index is of a top-level array, and marks is none: use u16";
    assert_eq!(
        got.iter().filter(|d| d.starts_with(line)).count(),
        2,
        "{got:#?}"
    );
}

/// Reported once, beside another error.
#[test]
fn an_undeclared_type_is_reported_once_beside_another_error() {
    let src = "record Foe { hp: u8 }\nvar foes: Foe[4]\nvar i: fooes.Index = 0\nproc q() {\n  let x: u8 = true\n}\n";
    let got = all(src);
    assert_eq!(
        got.iter()
            .filter(|d| d.starts_with("D-UNKNOWN-NAME"))
            .count(),
        1,
        "{got:#?}"
    );
}
