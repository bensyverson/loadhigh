//! What a scene declares of the fixed layer, read from its CST, for
//! D-WRITES-EXCEED-BUDGET's size of `clear(fixed)` (rulings ▸ Eighty-eighth
//! round 7 (c), question 520 (c)): its `hud`, its `messages` box, and the
//! constant rows of its own script's and handlers' `text … on fixed`,
//! which below a top HUD open a second window segment. The interpreter
//! reads the same from the typed AST (ldh-interp's clear.rs); which rows
//! that makes is ldh-target's `FixedLayer::rows`, shared by both.

use ldh_syntax::ast::{ItemKind, Node};
use ldh_syntax::{NodeKind, TokenKind};
use ldh_target::FixedLayer;

use crate::program::CheckedProgram;

/// Scene `scene`'s fixed layer; None for a name no scene has.
pub(super) fn of_scene(program: &CheckedProgram<'_>, scene: &str) -> Option<FixedLayer> {
    for parse in program.files {
        for item in parse.file().items() {
            if item.kind != ItemKind::Scene || item.name().is_none_or(|n| n.text != scene) {
                continue;
            }
            let mut layer = FixedLayer::default();
            visit(Node::new(item.syntax(), item.source_text()), &mut layer);
            return Some(layer);
        }
    }
    None
}

fn visit(n: Node<'_>, layer: &mut FixedLayer) {
    for c in n.children() {
        match c.kind() {
            NodeKind::HudDecl => {
                let rows = ints(c).first().copied().unwrap_or(0);
                match c.words().nth(1).map(|w| w.text) {
                    Some("top") => layer.hud_top = rows,
                    Some("bottom") => layer.hud_bottom = rows,
                    _ => {}
                }
            }
            NodeKind::MessagesDecl => {
                if let [rows, at_row, ..] = ints(c)[..] {
                    layer.messages = Some((at_row, rows));
                }
            }
            NodeKind::TextStmt => layer.texts.extend(fixed_row(c)),
            _ => visit(c, layer),
        }
    }
}

/// A setting's whole numbers, in order, each as a `u8`.
fn ints(n: Node<'_>) -> Vec<u8> {
    let (start, _) = n.range();
    n.tokens()
        .filter(|t| t.kind == TokenKind::Int)
        .filter_map(|t| {
            let text = &n.text()[t.start - start..t.end() - start];
            crate::expr::parse_int(text).and_then(|v| u8::try_from(v).ok())
        })
        .collect()
}

/// A text's row, when it is written `on fixed` at a literal row: `text e
/// at (x, y) on fixed`, `y` its third expression.
fn fixed_row(t: Node<'_>) -> Option<i64> {
    let words: Vec<&str> = t.words().map(|w| w.text).collect();
    let on_fixed = words.windows(2).any(|w| w == ["on", "fixed"]);
    if !on_fixed {
        return None;
    }
    crate::expr::parse_int(t.children().nth(2)?.text().trim())
}
