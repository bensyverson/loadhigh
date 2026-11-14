//! A pool's kind (03 ▸ Pools: `pool name: Kind[N]`): the symbols make a
//! kind of whatever word is written there, so a pool of a name that names
//! nothing, or of something that is no actor kind, had no report and ran
//! (review rv76 F3).

use ldh_ir::ast::{Origin, Span};
use ldh_syntax::ast::ItemKind;

use super::super::stmt::Item;
use super::{Elab, Reported};
use crate::ty::Ty;

impl<'a> Elab<'a, '_> {
    /// Pool `item`'s kind, written in its own file: D-UNKNOWN-NAME at the
    /// kind where it names nothing, the program's one report of that fault
    /// (no check of the walk sees it), and the checker's gap where it names
    /// something that is no actor kind (a record, a scene, a number type, a
    /// member of a module ldh-std does not embed; question 432).
    pub(super) fn pool_kind(&mut self, item: &Item<'a>, name: &str) -> Result<(), Reported> {
        self.label = format!("pool {name}");
        let Some(cst) = self.cst_item(item.origin, ItemKind::Pool) else {
            return Ok(());
        };
        let Some(kind) = cst.item_words().get(2).copied() else {
            return Ok(());
        };
        let at = Origin {
            span: Span {
                start: kind.token.start as u32,
                end: kind.token.end() as u32,
            },
            ..item.origin
        };
        match self.syms_here().named_type(kind.text) {
            Some(Ty::Kind(_)) => Ok(()),
            None => {
                if !self.quiet {
                    self.out.sole.insert((at.file.0, at.span));
                }
                Err(self.unknown_type(kind.text, at))
            }
            Some(ty) => {
                let remedy =
                    format!("a pool holds actors: write pool {name}: K[2] with K an actor kind");
                let decl = format!("pool {name}");
                match self.wrong_sort(at, (kind.text, &ty), ("an actor kind", &decl), remedy) {
                    Some(why) => Err(why),
                    None => Err(self.gap(at, format!("a pool of no actor kind: {name}"))),
                }
            }
        }
    }
}
