//! Recycling pools (04 §3 ▸ Recycling pools; rulings ▸ Thirty-first round
//! 1): a spawn into a `recycle` pool cannot fail, so it is the kind, not
//! `K?`, and an `else` on it never runs: W-UNREACHABLE at the `else` block,
//! whether it follows a spawn statement (`spawn K() in p else { … }`) or a
//! `let` of one (`let b = spawn K() in p else { … }`). The elaborator
//! reports it where it types the spawn (elab/moved_forms.rs ▸
//! recycling_else_rule). That a kind held in such a pool is killable for
//! D-REF-ACROSS-WAIT is effects/refwait.rs ▸ killable's.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Block, Name, Node};

/// The remedy for an `else` on a spawn that cannot fail.
const REMEDY: &str =
    "delete the else: a spawn into a recycle pool replaces its oldest member when it is full";

/// The pool spawn `spawn` (`spawn K() in p`) writes, as written: None for
/// a spawn into no named pool.
pub(crate) fn spawn_pool<'a>(spawn: Node<'a>) -> Option<Name<'a>> {
    let mut words = spawn.words().skip(2);
    words.next().filter(|w| w.text == "in")?;
    words.next()
}

/// W-UNREACHABLE at `otherwise`, the `else` of spawn `spawn` into recycle
/// pool `pool`, in `parse`.
pub(crate) fn recycling_else(
    parse: &Parse,
    spawn: Node<'_>,
    otherwise: Block<'_>,
    pool: &str,
) -> Diagnostic {
    let (start, block_start) = (spawn.range().0, otherwise.0.range().0);
    let (_, end) = otherwise.0.range();
    // The spawn as written, up to its own `else` when it has one.
    let text = spawn.text();
    let upto = block_start.saturating_sub(start).min(text.len());
    let written = text[..upto].trim_end();
    let written = written.strip_suffix("else").unwrap_or(written).trim_end();
    let span = parse.span(block_start, end);
    let message = format!(
        "the else at :{} never runs: {written} cannot fail, since {pool} is a recycle pool",
        span.line
    );
    let d = Diagnostic::new(Code::Unreachable, span, message).with_remedy(REMEDY);
    // The `else` never runs, so deleting it, keyword and block, changes
    // nothing (rulings ▸ Hundred-twenty-first round 2).
    let src = parse.source();
    match src[start..block_start].rfind("else") {
        Some(at) => {
            let from = src[..start + at].trim_end().len();
            crate::deletion::delete_all(d, parse, &[(from, end)])
        }
        None => d,
    }
}
