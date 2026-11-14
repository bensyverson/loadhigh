//! A map legend's tile kinds are its tileset's (09 ▸ Tile-kind properties:
//! "the checker rejects a kind from another tileset in a map's legend";
//! review rv62 F2). Since a map's `tiles NAME` option wins over its legend
//! (03 Revision 121), a legend kind that tileset lacks is D-UNKNOWN-NAME as
//! the qualified name it would be, `forest.rock is not declared`, with the
//! tileset's nearest kinds, as `forest.rock` written in a body is (tiles.rs
//! ▸ tileset_member). A map with no option takes its tileset from its
//! legend, and one whose kinds no one tileset declares (none does, or two
//! do) is a bare `map` (03 Revision 122), so its legend is not judged.
//! A legend character written twice is D-MEMBER-TWICE at its second
//! entry, whatever the map's options (leaf x8F39B, review rv74 F3).
//! The elaborator pushes these diagnostics too, worded alike, so the two
//! are one (owners.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, Name, Node};

use crate::symbols::Symbols;

/// D-UNKNOWN-NAME for each kind map `item`'s legend names that is no kind
/// of the tileset its `tiles` option names. A map with no option is not
/// judged, nor one whose option names no tileset (tiles.rs ▸
/// tiles_option_unknown's).
pub(crate) fn legend_unknown(
    syms: &Symbols<'_>,
    parse: &ldh_syntax::Parse,
    item: &Item<'_>,
) -> Vec<Diagnostic> {
    let Some(set) = crate::tiles::tiles_option_name(item).map(|w| w.text) else {
        return Vec::new();
    };
    let Some(kinds) = syms.tiles.tileset_kinds().get(set) else {
        return Vec::new();
    };
    let map = item.name().map_or("", |n| n.text);
    let mut out = Vec::new();
    for kind in legend_kinds(item) {
        if kinds.contains(&kind.text) {
            continue;
        }
        let near = crate::nearest::closest(kind.text, kinds.iter().copied());
        let near: Vec<String> = near.iter().map(|k| format!("{set}.{k}")).collect();
        let (name, nearest) = (format!("{set}.{}", kind.text), near.join(", "));
        let span = parse.span(kind.token.start, kind.token.end());
        let d = if nearest.is_empty() {
            Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", &name)])
        } else {
            Diagnostic::from_catalog(
                Code::UnknownName,
                span,
                &[("name", &name), ("nearest", &nearest)],
            )
        };
        out.push(
            d.expect("08's D-UNKNOWN-NAME")
                .with_item(format!("map {map}")),
        );
    }
    out
}

/// The tile kinds map `item`'s legend names, each entry's first word:
/// `empty` in `'@': empty spawn Hero`, none in `'w': spawn Walker`.
fn legend_kinds<'a>(item: &Item<'a>) -> Vec<Name<'a>> {
    let source = item.source_text();
    item.syntax()
        .descendants()
        .into_iter()
        .filter(|d| d.kind == NodeKind::LegendEntry)
        .filter_map(|d| {
            let first = Node::new(d, source).words().next()?;
            (!matches!(first.text, "spawn" | "point")).then_some(first)
        })
        .collect()
}

/// D-MEMBER-TWICE at each legend entry of map `item` whose character an
/// earlier entry gives: a character has one meaning in a legend, and which
/// of two a cell would take no part says.
pub(crate) fn legend_twice(parse: &ldh_syntax::Parse, item: &Item<'_>) -> Vec<Diagnostic> {
    let source = item.source_text();
    let map = item.name().map_or("", |n| n.text);
    let owner = format!("the legend of map {map}");
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for d in item.syntax().descendants() {
        if d.kind != NodeKind::LegendEntry {
            continue;
        }
        let Some(ch) = Node::new(d, source)
            .tokens()
            .find(|t| t.kind == ldh_syntax::TokenKind::Char)
        else {
            continue;
        };
        let text = ch.text(source);
        if !seen.contains(&text) {
            seen.push(text);
            continue;
        }
        let d = Diagnostic::from_catalog(
            Code::MemberTwice,
            parse.span(ch.start, ch.end()),
            &[("member", text), ("owner", &owner)],
        )
        .expect("08's D-MEMBER-TWICE")
        .with_item(format!("map {map}"));
        out.push(d);
    }
    out
}
