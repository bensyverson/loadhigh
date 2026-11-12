//! A write through a chain, `a?.b… op= e` or `a?.b… = e`: one core `if`
//! with one `let` clause per optional link, in order, so the write does
//! nothing when a link is none (03:41;
//! rulings ▸ Fifty-fourth round 9). assign.rs has already run an effectful
//! right side and hoisted the indexes after the first `?.`.

use ldh_ir::ast::{Hidden, Link, Origin, Span};

use super::Desugarer;
use super::assign::{PSeg, Write};
use crate::core_lang::stmt::{Block, Branch, Clause, Pattern, PatternKind, Stmt, StmtKind};
use crate::core_lang::tree::Expr;
use crate::core_lang::tree::{PlaceBase, Temp};

impl<'a> Desugarer<'a, '_> {
    /// The `if let` of a chain write; `ends` holds each segment's last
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
        let write = Stmt {
            kind: StmtKind::Assign { place, value },
            origin: made,
        };
        // One `if` whose clauses run in order: the tree stays flat however
        // many links the chain has (review rv42 B1).
        let clauses = links
            .into_iter()
            .map(|(t, value, span)| Clause::Let {
                pattern: Pattern {
                    kind: PatternKind::Temp(t),
                    origin: Origin {
                        span,
                        link: Link::Hidden(Hidden::Temporary),
                        ..made
                    },
                },
                value: Some(value),
                unwrap_in_place: false,
                origin: Origin { span, ..made },
            })
            .collect();
        Stmt {
            kind: StmtKind::If {
                branches: vec![Branch {
                    clauses,
                    block: Block {
                        stmts: vec![write],
                        origin: made,
                    },
                }],
                else_block: None,
            },
            origin: self.at(w.node).with_sugar(w.sugar),
        }
    }
}
