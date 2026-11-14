//! The drawing statements as far as the trace's compared state needs them
//! (04 ▸ 7): what reaches the record is the write queue's program-level
//! state (06 ▸ Trace format ▸ `display`), never pixels, which are the
//! framebuffer leaf's.

use ldh_ir::ast::{Arg, Builtin, Call, TextStmt};

use crate::error::{R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::trail::Env;

impl<'a> Exec<'_, 'a> {
    /// `text e at (x, y)`: its position is evaluated, so a trap there stops
    /// the run as it would on the ROM. The text itself reaches no compared
    /// state: the frozen traces' write queue drains every `text` within its
    /// tick (06 ▸ Trace format ▸ `display`; trace.rs ▸ display).
    pub(crate) fn text_stmt(&mut self, t: &'a TextStmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        self.value(&t.x, env, base)?;
        self.value(&t.y, env, base)?;
        Ok(Flow::Next)
    }

    /// A built-in called as a statement: `center(s, row)`, which draws as
    /// `text` does, its row evaluated and its text reaching no compared
    /// state.
    pub(crate) fn builtin_stmt(
        &mut self,
        b: Builtin,
        c: &'a Call,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        match (b, c.args.as_slice()) {
            (Builtin::Center, [_, Arg::Value(row)]) => {
                self.value(row, env, base)?;
                Ok(Flow::Next)
            }
            _ => Err(Unsupported::new("a built-in called as a statement (not run yet)", at).into()),
        }
    }
}
