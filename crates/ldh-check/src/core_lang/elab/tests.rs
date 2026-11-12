//! `fit` on values no form of this leaf makes yet: a chain's optional
//! value (a member chain is the next leaf's), so D-OPTIONAL-RESULT is
//! tested on a value built by hand.

use ldh_ir::ast::{
    CstKind, Expr as Typed, ExprKind as TKind, FileId, GlobalId, Name, Origin, Span, Type,
};

use super::{Decls, Elab, Names, Site, Val, Want};
use crate::symbols::Symbols;

const SRC: &str = "var probe: u8 = b?.hp\n";

/// `fit` of a value of type `ty` spanning `b?.hp` against `want`: the
/// result and the diagnostics' messages and remedies.
fn fit(ty: Type, want: &Want) -> (Val, Vec<String>) {
    let files = [ldh_syntax::check("t.ldh", SRC)];
    let symbols = Symbols::collect(&files);
    let decls = Decls::new(&symbols);
    let names = Names::default();
    let mut elab = Elab::new(&files, &decls, &names);
    let start = SRC.find("b?.hp").unwrap() as u32;
    let origin = Origin::cst(
        FileId(0),
        Span {
            start,
            end: start + 5,
        },
        CstKind(0),
    );
    let value = Typed {
        ty,
        origin,
        kind: TKind::Name(Name::Global(GlobalId(0))),
    };
    let v = elab.fit(Val::Typed(value), want);
    let diags = elab
        .out
        .diags
        .iter()
        .map(|d| format!("{} | {}", d.message, d.remedy.as_deref().unwrap_or("")))
        .collect();
    (v, diags)
}

fn place() -> Site {
    Site::named(
        "local",
        "y",
        Span {
            start: 0,
            end: SRC.len() as u32 - 1,
        },
    )
}

#[test]
fn a_chains_optional_value_is_d_optional_result_wherever_it_meets_a_want() {
    let optional = Type::Optional(Box::new(Type::U8));
    let (v, diags) = fit(optional.clone(), &Want::Exactly(Type::U8, place()));
    assert!(matches!(v, Val::Unknown { .. }));
    assert_eq!(
        diags,
        [
            "b?.hp may be none, so it cannot be stored in y | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }"
        ]
    );
    let (_, diags) = fit(optional.clone(), &Want::Bool(Site::condition("if")));
    assert_eq!(
        diags,
        [
            "b?.hp may be none, so it cannot be used as a condition | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }"
        ]
    );
    let (_, diags) = fit(
        optional,
        &Want::Exactly(Type::U8, Site::argument("k", "take")),
    );
    assert_eq!(diags.len(), 1);
    assert!(diags[0].contains("cannot be passed to take"), "{diags:?}");
    // Under `Nothing` it is left to its consumer (`??`, `==`).
    let (v, diags) = fit(Type::Optional(Box::new(Type::U8)), &Want::Nothing);
    assert!(matches!(v, Val::Typed(_)) && diags.is_empty());
}

#[test]
fn an_optional_record_value_offers_no_default() {
    let (_, diags) = fit(
        Type::Optional(Box::new(Type::Text)),
        &Want::Exactly(Type::Text, place()),
    );
    assert_eq!(
        diags,
        ["b?.hp may be none, so it cannot be stored in y | unwrap it: if let hp = b?.hp { … }"]
    );
}
