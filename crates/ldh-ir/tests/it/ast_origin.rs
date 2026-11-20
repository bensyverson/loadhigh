//! Origins: a CST link gives back ldh-check's `NodeKey` parts; a hidden
//! node gives none; sugar changes neither.

use ldh_ir::ast::*;

const SPAN: Span = Span { start: 3, end: 9 };

#[test]
fn a_cst_origin_gives_its_node_key() {
    let o = Origin::cst(FileId(1), SPAN, CstKind(12));
    assert_eq!(o.link, Link::Cst(CstKind(12)));
    assert_eq!(o.sugar, None);
    assert_eq!(
        o.cst_key(),
        Some(CstKey {
            file: 1,
            start: 3,
            end: 9,
            kind: CstKind(12),
        })
    );
}

#[test]
fn a_hidden_origin_gives_no_node_key() {
    let o = Origin::hidden(FileId(0), SPAN, Hidden::Temporary);
    assert_eq!(o.link, Link::Hidden(Hidden::Temporary));
    assert_eq!(o.span, SPAN);
    assert_eq!(o.cst_key(), None);
}

#[test]
fn sugar_keeps_the_link() {
    let o = Origin::cst(FileId(1), SPAN, CstKind(12)).with_sugar(Sugar::CompoundAssign);
    assert_eq!(o.sugar, Some(Sugar::CompoundAssign));
    assert!(o.cst_key().is_some());
}

#[test]
fn an_origin_prints_its_file_span_link_and_sugar() {
    let cst = Origin::cst(FileId(1), SPAN, CstKind(12));
    assert_eq!(cst.to_string(), "f1:3..9 cst#12");
    let hidden = Origin::hidden(FileId(0), SPAN, Hidden::DefaultRef);
    assert_eq!(hidden.to_string(), "f0:3..9 hidden default-ref");
    assert_eq!(
        hidden.with_sugar(Sugar::Default).to_string(),
        "f0:3..9 hidden default-ref from default"
    );
}

#[test]
fn every_hidden_reason_has_a_word() {
    let words = [
        (Hidden::Temporary, "temporary"),
        (Hidden::DefaultRef, "default-ref"),
        (Hidden::Conversion, "conversion"),
        (Hidden::Copy, "copy"),
        (Hidden::CompoundOperator, "compound-operator"),
        (Hidden::Implied, "implied"),
        (Hidden::Snapshot, "snapshot"),
    ];
    for (h, w) in words {
        let o = Origin::hidden(FileId(0), SPAN, h);
        assert_eq!(o.to_string(), format!("f0:3..9 hidden {w}"));
    }
}

#[test]
fn every_sugar_has_a_word() {
    let words = [
        (Sugar::CompoundAssign, "compound-assign"),
        (Sugar::EffectfulRight, "effectful-right"),
        (Sugar::ChainWrite, "chain-write"),
        (Sugar::Clamp, "clamp"),
        (Sugar::UnwrapInPlace, "unwrap-in-place"),
        (Sugar::LetElse, "let-else"),
        (Sugar::Destructure, "destructure"),
        (Sugar::VectorDestructure, "vector-destructure"),
        (Sugar::Constant, "constant"),
        (Sugar::Default, "default"),
        (Sugar::Labels, "labels"),
        (Sugar::SpawnArgs, "spawn-args"),
        (Sugar::Loop, "loop"),
        (Sugar::Fold, "fold"),
        (Sugar::SingleActor, "single-actor"),
    ];
    for (s, w) in words {
        let o = Origin::cst(FileId(2), SPAN, CstKind(0)).with_sugar(s);
        assert_eq!(o.to_string(), format!("f2:3..9 cst#0 from {w}"));
    }
}
