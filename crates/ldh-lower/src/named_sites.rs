//! A `suspend` statement (04 ▸ 5; patterns.md T16; ldh-interp memory.rs ▸
//! freezes, ▸ issue), `others` or named (`suspend walkers, shots { }`).
//! Each lowering of one is a site with a bit in `wSuspend`, set at the
//! issue and cleared where its body is left. A named site freezes only
//! the actors of the kinds it names: a trail of an unnamed kind, and the
//! scene's, is not frozen by it (program.rs ▸ make_trail's `frozen_by`,
//! walk.rs's entries and freeze tests), so nested suspensions of one
//! trail union bit by bit and each body's end clears only its own.
//!
//! A pool is named by its kind's freeze, so one whose kind has a member
//! outside it (another pool, a single actor) is refused by name: the
//! ROM's freeze tests are by kind, its walk shared by every group of a
//! kind. A pooled kind's named site must name its own kind, as the owner
//! test that keeps the issuer's other slots out (walk.rs in ldh-gb ▸
//! guarded) holds only then.
//!
//! One suspension is in force at a time (the interpreter's
//! `World::suspension`): a trail that reaches a `suspend` while another
//! trail's is in force waits to issue, and its body begins at its turn
//! once that one has ended. Without named sites such a trail is frozen
//! already (an `others` site freezes every trail but its issuer's own).
//! With them, an issuer they do not freeze is not, so in a program that
//! names a `suspend`, each issue first waits until no bit but its own
//! script's is set (an `until` test of `wSuspend`'s bytes, its masks
//! filled once the script's sites are all known). A `cut`, which issues
//! as a `suspend others` does (04 ▸ 5), is refused in such a program.

use ldh_ir::ast::{self, Frozen, Origin};
use ldh_ir::lir::{Arith, Cond, Op, Operand, ScriptOwner, Term};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

/// The kinds the site of `which` freezes, as LIR kind indexes; None for
/// `others`.
pub(crate) fn freezes(named: &[(usize, Vec<usize>)], site: usize) -> Option<&[usize]> {
    named
        .iter()
        .find(|(s, _)| *s == site)
        .map(|(_, ks)| ks.as_slice())
}

/// Whether `site` freezes a trail of kind `kind` (None: the scene's),
/// given every named site of the program.
pub(crate) fn freezes_owner(
    named: &[(usize, Vec<usize>)],
    site: usize,
    kind: Option<usize>,
) -> bool {
    match (freezes(named, site), kind) {
        (None, _) => true,
        (Some(ks), Some(k)) => ks.contains(&k),
        (Some(_), None) => false,
    }
}

impl Lower<'_> {
    /// `suspend others { body }` or `suspend names { body }`.
    pub(crate) fn suspend_stmt(
        &mut self,
        o: &Origin,
        which: &ast::Suspended,
        body: &ast::Block,
    ) -> Result<(), LowerError> {
        if self.item.is_some() {
            return Err(self.unsupported("a `suspend` in a `for` body", o));
        }
        let kinds = match which {
            ast::Suspended::Others => None,
            ast::Suspended::Named(names) => Some(self.named_kinds(o, names)?),
        };
        if self.statics.named_suspends {
            self.wait_to_issue(o)?;
        }
        let site = self.suspend_site(o)?;
        if let Some(ks) = kinds {
            self.named_sites.push((site, ks));
        }
        self.op(o, Op::SuspendSet(site));
        self.suspends.push((site, self.loops.len()));
        let lowered = self.block(body);
        self.suspends.pop();
        lowered?;
        if self.reached() {
            self.op(o, Op::SuspendClear(site));
        }
        Ok(())
    }

    /// The LIR kinds `names` freeze, a pool by its kind (this module's
    /// head).
    fn named_kinds(&self, o: &Origin, names: &[Frozen]) -> Result<Vec<usize>, LowerError> {
        let p = self.m.p;
        let mut kinds = Vec::new();
        for n in names {
            let k = match *n {
                Frozen::Kind(k) => k,
                Frozen::Pool(pool) => {
                    let k = p.pools[pool.index()].kind;
                    let lir = self.m.kinds.iter().position(|&x| x == k);
                    let shared = self
                        .statics
                        .groups
                        .iter()
                        .any(|g| Some(g.kind) == lir && g.pool != Some(pool));
                    if shared {
                        return Err(self.unsupported(
                            "a named `suspend` of a pool whose kind has members outside it (the ROM freezes by kind)",
                            o,
                        ));
                    }
                    k
                }
            };
            // A kind no scene holds has no trail to freeze.
            if let Some(i) = self.m.kinds.iter().position(|&x| x == k)
                && !kinds.contains(&i)
            {
                kinds.push(i);
            }
        }
        if let ScriptOwner::Kind(own) = self.owner
            && self.statics.pooled[own]
            && !kinds.contains(&own)
        {
            return Err(self.unsupported(
                "a named `suspend` in a pooled kind's code that does not name its own kind (its other slots would issue it again)",
                o,
            ));
        }
        Ok(kinds)
    }

    /// Waits until no site but this script's own is set (this module's
    /// head): at once when none is.
    fn wait_to_issue(&mut self, o: &Origin) -> Result<(), LowerError> {
        let Some(w) = self.statics.words.iter().find(|w| w.name == "wSuspend") else {
            return Err(LowerError::Internal("no wSuspend".into()));
        };
        let (address, bytes) = (w.address, w.bytes);
        let waits = match self.owner {
            ScriptOwner::Kind(k) => self.m.kind_trails[k].get(self.cur_trail),
            ScriptOwner::Scene(s) => self.m.scene_trails[s].get(self.cur_trail),
        }
        .map(|t| t.waits);
        if !matches!(
            waits,
            Some(ldh_check::Waits::Untimed | ldh_check::Waits::Timed)
        ) {
            return Err(self.unsupported(
                "a `suspend` that may wait to issue in a trail that never waits",
                o,
            ));
        }
        let (test, resume) = (self.new_block(o), self.new_block(o));
        self.finish(o, Term::WaitUntil { cond: test, resume });
        self.until_blocks.push(test);
        self.waited(true);
        self.enter(test);
        let held = self.temp_of(Scalar::U8, o)?;
        for byte in 0..bytes {
            let cell = Operand::Abs {
                address: address + byte,
                ty: Scalar::U8,
            };
            let mask = Operand::Imm {
                value: 0xFF,
                ty: Scalar::U8,
            };
            let b = self.here(o);
            self.issue_masks.push((b, self.blocks[b].ops.len(), byte));
            self.op(
                o,
                Op::Bin {
                    op: Arith::And,
                    dst: held.clone(),
                    a: cell,
                    b: mask,
                },
            );
            let next = self.new_block(o);
            let ret = self.ret_block(o);
            self.finish(
                o,
                Term::If {
                    cond: Cond::Truthy(held.clone()),
                    then: ret,
                    otherwise: next,
                },
            );
            self.enter(ret);
            self.finish(o, Term::Return);
            self.enter(next);
        }
        self.finish(o, Term::Goto(resume));
        self.enter(resume);
        Ok(())
    }

    /// Fills each wait to issue's masks: every bit but this script's own
    /// sites'.
    pub(crate) fn fill_issue_masks(&mut self) {
        for &(b, i, byte) in &self.issue_masks {
            let own = self
                .sites
                .iter()
                .filter(|&&s| s / 8 == usize::from(byte))
                .fold(0u8, |m, &s| m | 1 << (s % 8));
            if let Some(Op::Bin {
                b: Operand::Imm { value, .. },
                ..
            }) = self.blocks[b].ops.get_mut(i)
            {
                *value = i64::from(!own);
            }
        }
    }
}
