//! LIR's terminators (06 ▸ LIR; patterns.md §6), split from code.rs.

use serde::{Deserialize, Serialize};

use super::{BlockId, Cond, Operand, SceneIx, SiteIx};

/// What the end of a trail's script stores (T10, T11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndAction {
    /// A D handler: `ret`.
    Ret,
    /// The record's resume goes null.
    Null,
    /// The record goes back to its idle block.
    Idle(BlockId),
    /// `every N` re-arms its timer at N, resuming at its entry.
    Rearm(u16),
}

/// `goto X seamless [fade N]`'s opt-out of the implicit cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seamless {
    /// `fade N`'s N, 1 to 255, if the change fades.
    pub fade: Option<u16>,
}

/// A block's terminator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Term {
    Goto(BlockId),
    If {
        cond: Cond,
        then: BlockId,
        otherwise: BlockId,
    },
    /// `wait N` on a T record (T6).
    WaitTicks {
        n: u16,
        resume: BlockId,
    },
    /// `wait n` of a computed count of one or two bytes on a T record
    /// (T6 with the count read, patterns.md Errata 156): the count's
    /// value stored as [`Term::WaitTicks`] stores its constant.
    WaitTicksOf {
        n: Operand,
        resume: BlockId,
    },
    /// `wait until c`: the resume is `cond`'s pure block, entered at once
    /// (T8); that block ends in an `If` to `resume` or [`Term::Return`].
    WaitUntil {
        cond: BlockId,
        resume: BlockId,
    },
    /// `wait press b`, `wait release b` (T9): the resume is the edge block
    /// `edge`, which tests the button and falls into `resume`.
    WaitEdge {
        edge: BlockId,
        resume: BlockId,
    },
    /// T7.
    Yield {
        resume: BlockId,
    },
    /// A cut's arming in its armed tick (04 §7 ▸ `cut`; patterns.md
    /// Errata 82): the record resumes at `resume`, the cut's body, which
    /// MainLoop runs between this tick and the next with the LCD off,
    /// with this owner's base; `site` is the cut's suspension, which the
    /// runtime lifts at the start of phase 3 `fade` ticks after the body
    /// (1 for a bare cut), and `fade` is the cut's N (0 for a bare cut).
    /// The body ends in [`Term::WaitTicks`] of `fade` (at least 1).
    WaitBetween {
        site: SiteIx,
        fade: u16,
        resume: BlockId,
    },
    /// `ret` from the block, the trail left as it is: a false `when`
    /// guard, an untrue `wait until` or an untaken edge.
    Return,
    /// The script ends (T10, T11).
    End(EndAction),
    /// A `race` branch after the first has won (T13, patterns.md Errata
    /// 35): the parent trail `trail`'s record resumes at `join` (a T
    /// record's timer zeroed), `hRejoin` is set and the turn ends, so the
    /// walk goes back to that trail's turn ([`super::Trail::rejoin`]) and
    /// the join runs there, as the interpreter runs every branch and the
    /// join in the parent's turn.
    Rejoin {
        trail: usize,
        join: BlockId,
    },
    /// T15: `wNextScene` = the scene, then the issuing trail ends. A
    /// `seamless` one starts its scene with the screen on, after its fade
    /// out if it has one (04 §7 ▸ Tile data under `seamless`; patterns.md
    /// Errata 136), and in a program with one, any `goto` while a seamless
    /// change is not yet whole changes nothing.
    GotoScene {
        scene: SceneIx,
        end: EndAction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seamless: Option<Seamless>,
    },
    /// F1's FOR_INIT: save the base, then visit each slot of the slot
    /// group `group` that passes the slot test, with the item as the
    /// base, running `body` (which ends in [`Term::ForNext`]); then `done`.
    ///
    /// With `snap`, a walk whose body waits: it visits only the slots
    /// [`Op::ForSnap`] found live, by their generation, from the owner's
    /// bytes at `snap` (patterns.md Errata 256).
    ForPool {
        group: usize,
        body: BlockId,
        done: BlockId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snap: Option<u16>,
    },
    /// F1's FOR_STEP: the next slot of the loop `ForPool` began.
    ForNext {
        group: usize,
        body: BlockId,
        done: BlockId,
    },
}
