//! A statement through a chain: a write `a?.b… op= e` or `a?.b… = e`, a
//! test's `set a?.b… = e`, or a call statement `a?.b….f(…)`. Each is one
//! core `if` with one `let` clause per optional link, in order, so the
//! statement does nothing when a link is none (03:41; rulings ▸
//! Fifty-fourth round 9). The caller has already run an effectful right
//! side and hoisted the indexes after the first `?.` (assign.rs ▸
//! rewritten_segs).

use ldh_ir::ast::{Hidden, Link, Origin, Span, Sugar};
use ldh_syntax::ast::{Arg as SArg, Node, Place as SPlace};

use super::Desugarer;
use super::assign::{PSeg, Write, seg_ends};
use crate::core_lang::stmt::{Block, Branch, Clause, Pattern, PatternKind, Stmt, StmtKind};
use crate::core_lang::tree::{Callee, Expr, PlaceBase, Temp};

/// The statement a chain's `if` runs once every link is there, built from
/// the last link's hidden local and the segments after it.
pub(super) struct Last<'a, 'p> {
    pub base: PlaceBase<'a>,
    pub segs: &'p [PSeg<'a>],
    /// The CST place's origin, with the chain's sugar.
    pub place_origin: Origin,
    /// A hidden copy of the whole statement, with the chain's sugar.
    pub made: Origin,
}

impl<'a> Desugarer<'a, '_> {
    /// The `if let` of a chain write.
    pub(super) fn chain_write(
        &mut self,
        w: &Write<'a>,
        base: PlaceBase<'a>,
        segs: &[PSeg<'a>],
        rhs: Expr<'a>,
    ) -> Stmt<'a> {
        self.chain_if(w.node, w.place, w.sugar, base, segs, |d, last| {
            let place = d.made_place(last.base, last.segs, last.place_origin, None);
            let value = d.stored(w, last.base, last.segs, last.place_origin.span, rhs);
            StmtKind::Assign { place, value }
        })
    }

    /// A test's `set a?.b… = e`: the `if let` of a chain write whose body
    /// is the `set`.
    pub(super) fn chain_set(
        &mut self,
        node: Node<'a>,
        p: SPlace<'a>,
        value: Option<ldh_syntax::ast::Expr<'a>>,
        out: &mut Vec<Stmt<'a>>,
    ) {
        let (base, segs) = self.rewritten_segs(p, Sugar::ChainWrite, false, out);
        let stmt = self.chain_if(node, p, Sugar::ChainWrite, base, &segs, |d, last| {
            StmtKind::Set {
                place: d.made_place(last.base, last.segs, last.place_origin, None),
                value: value.map(|e| d.expr(e)),
            }
        });
        out.push(stmt);
    }

    /// A call statement through a chain, `a?.b….f(…)`: the `if let` of a
    /// chain write whose body is the call, its callee the place after the
    /// last link (03:41: it does nothing when a link is none). No callee
    /// through a link has parameters the desugarer knows (a member's
    /// signature needs the receiver's type), so the arguments stay as
    /// written.
    pub(super) fn chain_call(
        &mut self,
        node: Node<'a>,
        p: SPlace<'a>,
        args: &[SArg<'a>],
        out: &mut Vec<Stmt<'a>>,
    ) {
        let (base, segs) = self.rewritten_segs(p, Sugar::ChainWrite, false, out);
        let stmt = self.chain_if(node, p, Sugar::ChainWrite, base, &segs, |d, last| {
            let place = d.made_place(last.base, last.segs, last.place_origin, None);
            let mut call = d.written_call(node, Callee::Place(place), args);
            // The `if` carries the statement's CST link; the call inside is
            // a hidden copy, so no two Core nodes write one side-table entry.
            call.origin = last.made;
            StmtKind::Call(call)
        });
        out.push(stmt);
    }

    /// One core `if`, a `let` clause per optional link of `p` (whose
    /// rewritten base and segments are `base` and `segs`), its block the
    /// statement `last` builds.
    fn chain_if(
        &mut self,
        node: Node<'a>,
        p: SPlace<'a>,
        sugar: Sugar,
        base: PlaceBase<'a>,
        segs: &[PSeg<'a>],
        last: impl FnOnce(&mut Self, Last<'a, '_>) -> StmtKind<'a>,
    ) -> Stmt<'a> {
        let ends = seg_ends(p);
        let made = self.hidden(node, Hidden::Copy).with_sugar(sugar);
        let start = p.0.range().0;
        let base_end = p.base().map_or(start, |b| b.token.end());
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
        let place_origin = self.at(p.0).with_sugar(sugar);
        let kind = last(
            self,
            Last {
                base: prev,
                segs: &segs[from..],
                place_origin,
                made,
            },
        );
        let body = Stmt { kind, origin: made };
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
                        stmts: vec![body],
                        origin: made,
                    },
                }],
                else_block: None,
            },
            origin: self.at(node).with_sugar(sugar),
        }
    }
}
