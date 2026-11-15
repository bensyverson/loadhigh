//! K1's static frames (patterns.md K1, K2; 06 ▸ Frames): each `proc` and
//! `fn` that never waits has one fixed WRAM area for its arguments, its
//! value and its locals, which a call fills and the callee reads. A scalar
//! argument is copied in; an `inout`, actor or record argument arrives by
//! address, a two-byte `rarg` (S7's std.platformer: "Body and v2 arrive by
//! address", spikes/s7/include/platformer.inc). The call graph is acyclic
//! (04 §5), so one frame per callable holds every activation.

use ldh_ir::ast::{self, CallableKind, Pass};
use ldh_ir::lir::Symbol;

use crate::composite::{Leaf, is_composite, leaves, size};
use crate::model::Model;
use crate::statics::Slot;

/// Where a callee finds one parameter.
#[derive(Clone, Debug)]
pub(crate) enum Param {
    /// A scalar, copied into the frame.
    Value(Slot),
    /// The two bytes at `at` hold the argument's address: an `inout`
    /// place's, an actor's slot (`kind`), or a record's or vector's. A
    /// record or vector passed by value has a `scratch` slot in the frame,
    /// which an argument that is no one place's leaves is copied into and
    /// passed by (review rv124 F2).
    Ptr {
        at: u16,
        leaves: Vec<Leaf>,
        kind: Option<usize>,
        scratch: Option<Slot>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub params: Vec<Param>,
    /// By local slot; None for a local no leaf type has (refused at use).
    pub locals: Vec<Option<Slot>>,
    /// The value a `fn` (or a `proc` with a result) returns into.
    pub ret: Option<Slot>,
}

/// Whether calls of `c` run its body in place (a `proc` with no
/// parameters, locals or value, as Pong's are; stmts.rs ▸ call_stmt)
/// rather than through K1.
pub(crate) fn inlined(c: &ast::CallableDecl) -> bool {
    c.kind == CallableKind::Proc
        && c.params.is_empty()
        && c.body.locals.is_empty()
        && c.returns == ast::Type::Unit
}

/// One frame per callable K1 calls, placed from `*at`: each callable's
/// frame, or why it has none.
pub(crate) fn frames(
    m: &Model<'_>,
    at: &mut u16,
    page: u16,
    words: &mut Vec<Symbol>,
) -> Vec<Result<Frame, String>> {
    m.p.callables
        .iter()
        .enumerate()
        .map(|(i, c)| frame(m, i, c, at, page, words))
        .collect()
}

fn frame(
    m: &Model<'_>,
    i: usize,
    c: &ast::CallableDecl,
    at: &mut u16,
    page: u16,
    words: &mut Vec<Symbol>,
) -> Result<Frame, String> {
    if c.kind == CallableKind::Task {
        return Err("a call of a task (T18 is not built)".into());
    }
    if inlined(c) {
        return Err("an inlined proc".into());
    }
    // Offsets from the frame's start first; addresses once it is placed.
    let mut next: u16 = 0;
    let mut take = |bytes: u16| {
        let o = next;
        next += bytes;
        o
    };
    enum P {
        Value(u16, Vec<Leaf>),
        Ptr(u16, Vec<Leaf>, Option<usize>, Option<u16>),
    }
    let mut params = Vec::new();
    for p in &c.params {
        let by_address = p.pass == Pass::Inout || is_composite(&p.ty);
        params.push(match &p.ty {
            ast::Type::Kind(k) => {
                let kind = m.kinds.iter().position(|x| x == k);
                P::Ptr(take(2), Vec::new(), kind, None)
            }
            t => {
                let lv = leaves(m.p, t).ok_or_else(|| {
                    format!("a call passing `{}` of this type (K1's frame)", p.name)
                })?;
                if p.pass == Pass::Inout {
                    P::Ptr(take(2), lv, None, None)
                } else if by_address {
                    let at = take(2);
                    let scratch = take(size(&lv));
                    P::Ptr(at, lv, None, Some(scratch))
                } else {
                    let o = take(size(&lv));
                    P::Value(o, lv)
                }
            }
        });
    }
    let ret = match &c.returns {
        ast::Type::Unit => None,
        t => {
            let lv = leaves(m.p, t)
                .ok_or_else(|| "a call of a callable returning this type".to_owned())?;
            Some((take(size(&lv)), lv))
        }
    };
    let locals: Vec<Option<(u16, Vec<Leaf>)>> = c
        .body
        .locals
        .iter()
        .map(|l| leaves(m.p, &l.ty).map(|lv| (take(size(&lv)), lv)))
        .collect();
    let bytes = next.max(1);
    if bytes > page {
        return Err("a callable whose frame passes one page".into());
    }
    if bytes > 1 && *at / page != (*at + bytes - 1) / page {
        *at = (*at / page + 1) * page;
    }
    let base = *at;
    *at += bytes;
    words.push(Symbol {
        name: format!("wFr{i}_{}", c.name),
        address: base,
        bytes,
    });
    let slot = |o: u16, leaves: Vec<Leaf>| Slot {
        offset: base + o,
        leaves,
    };
    Ok(Frame {
        params: params
            .into_iter()
            .map(|p| match p {
                P::Value(o, lv) => Param::Value(slot(o, lv)),
                P::Ptr(o, leaves, kind, scratch) => Param::Ptr {
                    at: base + o,
                    scratch: scratch.map(|s| slot(s, leaves.clone())),
                    leaves,
                    kind,
                },
            })
            .collect(),
        locals: locals
            .into_iter()
            .map(|l| l.map(|(o, lv)| slot(o, lv)))
            .collect(),
        ret: ret.map(|(o, lv)| slot(o, lv)),
    })
}
