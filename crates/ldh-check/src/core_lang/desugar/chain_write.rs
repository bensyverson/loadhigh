//! A write through a chain, `a?.b… op= e` or `a?.b… = e`: one `if let` per
//! optional link, so the write does nothing when a link is none (03:41;
//! rulings ▸ Fifty-fourth round 9). assign.rs has already run an effectful
//! right side and hoisted the indexes after the first `?.`.

use ldh_ir::ast::{Hidden, Link, Origin, Span};

use super::Desugarer;
use super::assign::{PSeg, Write};
use crate::core_lang::stmt::{Block, Branch, Clause, Pattern, PatternKind, Stmt, StmtKind};
use crate::core_lang::tree::Expr;
use crate::core_lang::tree::{PlaceBase, Temp};

impl<'a> Desugarer<'a, '_> {
    /// The `if let` nest of a chain write; `ends` holds each segment's last
    /// byte (assign.rs ▸ seg_ends).
    pub(super) fn chain_write(
        &mut self,
        w: &Write<'a>,
        base: PlaceBase<'a>,
        segs: &[PSeg<'a>],
        ends: Vec<usize>,
        rhs: Expr<'a>,
    ) -> Stmt<'a> {
        let made = self.hidden(w.node, Hidden::Copy).with_sugar(w.sugar);
        let start = w.place.0.range().0;
        let base_end = w.place.base().map_or(start, |b| b.token.end());
        let mut links: Vec<(Temp, Expr<'a>, Span)> = Vec::new();
        let (mut prev, mut from) = (base, 0);
        for (o, s) in segs.iter().enumerate() {
            if !matches!(s, PSeg::Opt(_)) {
                continue;
            }
            let end = if o == 0 {
                base_end
            } else {
                ends.get(o - 1).copied().unwrap_or(base_end)
            };
            let span = Span {
                start: start as u32,
                end: end as u32,
            };
            let value = self.place_read(prev, &segs[from..o], Origin { span, ..made }, false);
            let t = self.temp();
            links.push((t, value, span));
            prev = PlaceBase::Temp(t);
            from = o;
        }
        let place_origin = self.at(w.place.0).with_sugar(w.sugar);
        let place = self.made_place(prev, &segs[from..], place_origin, None);
        let value = self.stored(w, prev, &segs[from..], place_origin.span, rhs);
        let mut stmt = Stmt {
            kind: StmtKind::Assign { place, value },
            origin: made,
        };
        let outermost = self.at(w.node).with_sugar(w.sugar);
        for (k, (t, value, span)) in links.into_iter().enumerate().rev() {
            let temp_origin = Origin {
                span,
                link: Link::Hidden(Hidden::Temporary),
                ..made
            };
            let clause = Clause::Let {
                pattern: Pattern {
                    kind: PatternKind::Temp(t),
                    origin: temp_origin,
                },
                value: Some(value),
                unwrap_in_place: false,
                origin: Origin { span, ..made },
            };
            let block = Block {
                stmts: vec![stmt],
                origin: made,
            };
            stmt = Stmt {
                kind: StmtKind::If {
                    branches: vec![Branch {
                        clauses: vec![clause],
                        block,
                    }],
                    else_block: None,
                },
                origin: if k == 0 { outermost } else { made },
            };
        }
        stmt
    }
}
