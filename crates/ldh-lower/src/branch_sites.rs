//! A `suspend` in a `race` or `par` branch (04 ▸ 5, Revision 48;
//! ldh-interp race.rs, rv22's and rv25's probes). The two branches of one
//! statement are one trail, so a branch's suspension freezes neither its
//! parent nor its siblings: each branch record's trail is frozen as its
//! parent is, by every site but its script's own (program.rs ▸
//! make_trail). What a branch adds:
//!
//! - its suspension ends at the statement that leaves its body (its end,
//!   `break`, `continue`, `return`, as anywhere), and when its branch is
//!   aborted, at the race's end or at an exit out of the race: the winner
//!   and every exit clear the bit of each site in the statement's
//!   branches (one not active is already clear). The code clearing them
//!   runs in this owner's turn, so for a pooled kind no other slot holds
//!   one of them (the owner test lets only the issuing slot run while
//!   one is set);
//! - a later branch issues at its own record's turn, after its parent's
//!   in the walk, so the walk tests the freeze after that record too
//!   (walk.rs ▸ sites), and the trails after it are frozen from there.
//!
//! The winner of the first branch runs before the later branches are
//! lowered, so the sites of every `suspend` in a statement's branches are
//! given out when the statement is reached, in source order, and each
//! `suspend` takes its own when lowered. One reached through a call (an
//! inlined `proc` or a task) has no site given out and is refused by
//! name. A goto, or the owner's own kill, inside one ends it in phase 5
//! (lifecycle.rs's free, a scene start).

use ldh_ir::ast::{self, Origin, StmtKind};
use ldh_ir::lir::{Op, ScriptOwner};

use crate::LowerError;
use crate::code::Lower;

/// Every `suspend` in `blocks` that a branch's own code lowers:
/// nested races' branches included, a `finally` body (where a `suspend`
/// is only its body, finally_stmts.rs) and callees not.
fn branch_suspends<'b>(blocks: impl IntoIterator<Item = &'b ast::Block>, out: &mut Vec<Origin>) {
    for b in blocks {
        for s in b {
            match &s.kind {
                StmtKind::Suspend { body, .. } => {
                    out.push(s.origin);
                    branch_suspends([body], out);
                }
                StmtKind::Race { branches, .. } | StmtKind::Par { branches, .. } => {
                    branch_suspends(branches, out);
                }
                _ => branch_suspends(crate::races::inner_blocks(s), out),
            }
        }
    }
}

impl Lower<'_> {
    /// A new suspend site of this script's.
    fn new_site(&mut self) -> usize {
        let site = *self.site_count;
        *self.site_count += 1;
        let pooled = match self.owner {
            ScriptOwner::Kind(k) => self.statics.pooled[k],
            ScriptOwner::Scene(_) => false,
        };
        self.site_pooled.push(pooled);
        self.sites.push(site);
        site
    }

    /// The site of the `suspend` at `o`: given out ahead in a race
    /// branch, else new; a branch's kept by its trail.
    pub(crate) fn suspend_site(&mut self, o: &Origin) -> Result<usize, LowerError> {
        if self.in_race.is_empty() {
            return Ok(self.new_site());
        }
        let Some(site) = self.reserved_sites.remove(o) else {
            return Err(self.unsupported("a `suspend` a `race` branch reaches through a call", o));
        };
        if self.cur_trail != self.own_trail {
            self.branch_sites.push((self.cur_trail, site));
        }
        Ok(site)
    }

    /// Gives out the sites of the `suspend`s in `branches` not already
    /// given out (an enclosing race's did); every one in them, in order.
    pub(crate) fn reserve_branch_sites(&mut self, branches: &[ast::Block]) -> Vec<usize> {
        let mut found = Vec::new();
        branch_suspends(branches, &mut found);
        found
            .into_iter()
            .map(|o| match self.reserved_sites.get(&o) {
                Some(&site) => site,
                None => {
                    let site = self.new_site();
                    self.reserved_sites.insert(o, site);
                    site
                }
            })
            .collect()
    }

    /// Ends the suspension of every site of `sites`, a statement's
    /// branches' (this module's head).
    pub(crate) fn clear_branch_sites(&mut self, o: &Origin, sites: &[usize]) {
        for &site in sites {
            self.op(o, Op::SuspendClear(site));
        }
    }
}
