//! The nesting limits: input that nests past them is an error, not a stack
//! overflow, in the parser or in any pass that later walks the tree.
//!
//! Two things grow deep. The parser's own recursion grows with brackets,
//! blocks, unary operators and types: [`Parser::nest`] counts it against
//! [`NESTING_LIMIT`], one level for each such construct, entered at the
//! token that opens it (`(`, `[`, `{`, `-`, `!`, `~`, `if`, `ring`). An
//! item's own body and its expressions are not levels, so 256 nested `if`
//! blocks in a proc or 256 parentheses in a `let` are exactly the limit.
//! Every way the parser recurses passes through one of these constructs. The tree grows deeper still where a loop wraps what it
//! has built, as a chain `1 + 1 + …` or `a.b.c…` does, one node per link and
//! no recursion at all: [`Parser::wrap_fits`] stops such a loop before the
//! tree passes [`MAX_DEPTH`], and the builder dissolves any other node that
//! would pass it, so no tree is ever deeper. Past either limit the item is
//! D-NESTING-TOO-DEEP. The limits are part of the language (02 ▸ Notes ▸
//! Nesting limits); how they were measured against a 2 MiB thread in a
//! debug build is in tests/deep.rs.

use super::Parser;
use super::recovery::Problem;
use crate::cst::{Checkpoint, MAX_DEPTH};

/// How many brackets, blocks, unary operators and nested types may enclose
/// one another.
pub(crate) const NESTING_LIMIT: usize = 256;
impl Parser<'_> {
    /// Runs `f`, which parses one construct that nests, at the token that
    /// opens it, one level down; or, past the limit, reports the input too
    /// deep at that token, enters panic mode and returns false without
    /// running it, having consumed nothing.
    pub fn nest(&mut self, f: impl FnOnce(&mut Self)) -> bool {
        if self.depth >= NESTING_LIMIT {
            self.too_deep(NESTING_LIMIT);
            return false;
        }
        self.depth += 1;
        f(self);
        self.depth -= 1;
        true
    }

    /// The node a chain would open at `cp` keeps the tree within its depth
    /// limit; if not, reports the input too deep and enters panic mode, and
    /// the chain must stop.
    pub fn wrap_fits(&mut self, cp: Checkpoint) -> bool {
        if self.builder.depth_if_wrapped(cp) <= MAX_DEPTH {
            return true;
        }
        self.too_deep(MAX_DEPTH);
        false
    }

    /// Reports that the input passed `limit`, once per item, and enters
    /// panic mode: as the parser climbs back out of deep input, the levels
    /// it closes may pass a limit again (the builder dissolving a node that
    /// would pass [`MAX_DEPTH`]), and recovery has left panic mode between
    /// them.
    pub fn too_deep(&mut self, limit: usize) {
        if !self.deep_item && !self.panicking {
            self.deep_item = true;
            self.report(Problem::TooDeep { limit });
        }
        self.panicking = true;
    }

    /// A new item starts: its depth is its own.
    pub fn start_item(&mut self) {
        self.deep_item = false;
    }
}
