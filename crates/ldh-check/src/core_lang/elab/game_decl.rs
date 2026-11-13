//! The manifest `game` into the typed AST (07 ▸ the manifest; 05 ▸ Text
//! and font): `target:`, `edition:`, `sram:` and `font:`, each as the
//! checker validated it (items.rs: D-UNKNOWN-TARGET, D-SRAM-SIZE). A
//! setting no part designs (spike s4's `type_ticks`, gap G33) or a value
//! the typed field cannot hold is a gap.

use ldh_ir::ast::{AssetKind, Game, Origin, Program};
use ldh_syntax::ast::{Item, Node};

use super::Decls;
use crate::check_sources::{DEFAULT_TARGET, field_names, field_value};

/// Fills `prog.game` from manifest `item`, named `name`; the gap, if one.
pub(super) fn game(
    decls: &Decls<'_, '_>,
    item: &Item<'_>,
    origin: Origin,
    name: &str,
    prog: &mut Program,
) -> Option<String> {
    let text = |field: &str| field_value(item, field).map(|v: Node<'_>| v.text().trim().to_owned());
    let int = |field: &str| -> Result<Option<u32>, String> {
        match text(field) {
            None => Ok(None),
            Some(t) => crate::expr::parse_int(&t)
                .and_then(|v| u32::try_from(v).ok())
                .map(Some)
                .ok_or_else(|| format!("a game {field} that is no count: {t}")),
        }
    };
    for f in field_names(item) {
        if !matches!(f.text, "target" | "edition" | "sram" | "font") {
            return Some(format!("a game setting no part designs: {}", f.text));
        }
    }
    let target = match text("target") {
        None => DEFAULT_TARGET,
        Some(t) => match t.parse() {
            Ok(t) => t,
            Err(_) => return Some(format!("a game target that is no target: {t}")),
        },
    };
    let (edition, sram) = match (int("edition"), int("sram")) {
        (Ok(e), Ok(s)) => (e, s),
        (Err(why), _) | (_, Err(why)) => return Some(why),
    };
    let font = match text("font") {
        None => None,
        Some(f) => match decls.asset(&f) {
            Some((a, AssetKind::Font)) => Some(a),
            _ => return Some(format!("a game font that is no font: {f}")),
        },
    };
    prog.game = Some(Game {
        name: name.to_owned(),
        origin,
        target,
        edition,
        sram,
        font,
    });
    None
}
