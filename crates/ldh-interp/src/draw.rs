//! The drawing statements as far as the trace's compared state needs them
//! (04 ▸ 7): what reaches the record is the write queue's program-level
//! state (06 ▸ Trace format ▸ `display`; queue.rs), never pixels, which are
//! the framebuffer leaf's.

use ldh_ir::ast::{Arg, Builtin, Call, Expr, ExprKind, TemplatePart, TextStmt};

use crate::error::{R, Unsupported};
use crate::exec::{Exec, Flow};
use crate::trail::Env;
use crate::value::Val;

impl<'a> Exec<'_, 'a> {
    /// `text e at (x, y)`: its position evaluated, so a trap there stops
    /// the run as it would on the ROM, and, where the record carries
    /// `display`, its text rendered as one visible-lane entry of its glyphs
    /// (04 §7). A record without `display` reads nothing the text gives, so
    /// a text the renderer cannot render yet stops no such run.
    pub(crate) fn text_stmt(&mut self, t: &'a TextStmt, env: &mut Env, base: usize) -> R<Flow<'a>> {
        self.charge_text(&t.text, env, base)?;
        self.value(&t.x, env, base)?;
        self.value(&t.y, env, base)?;
        Ok(Flow::Next)
    }

    /// Text `e`'s entry in the visible lane, where the record carries
    /// `display`.
    fn charge_text(&mut self, e: &'a Expr, env: &mut Env, base: usize) -> R<()> {
        if self.world.shape.display {
            let n = self.glyphs(e, env, base)?;
            self.world.queue.entry(n);
        }
        Ok(())
    }

    /// How many glyphs text `e` renders to: a literal's characters, and a
    /// template's text with each integer hole in decimal. Another hole is
    /// not rendered yet.
    fn glyphs(&mut self, e: &'a Expr, env: &mut Env, base: usize) -> R<u32> {
        let at = self.text(&e.origin);
        let n = match &e.kind {
            ExprKind::Text(s) => s.chars().count(),
            // Pong's `center(if p1 == 5 { "YOU WIN" } else { "CPU WINS" }, 8)`.
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                let pick = if self.value(cond, env, base)?.truth(at)? {
                    then
                } else {
                    otherwise
                };
                // Weighed as a nesting form is (depth.rs).
                self.deeper(crate::depth::FORM_WEIGHT, at)?;
                let n = self.glyphs(pick, env, base);
                self.shallower(crate::depth::FORM_WEIGHT);
                return n;
            }
            ExprKind::Template(parts) => {
                let mut n = 0;
                for p in parts {
                    n += match p {
                        TemplatePart::Text(s) => s.chars().count(),
                        TemplatePart::Hole {
                            value,
                            format: None,
                        } => match self.value(value, env, base)? {
                            Val::Num(v) if v.ty().integer() => v.raw().to_string().len(),
                            _ => {
                                return Err(Unsupported::new("a text hole of this type", at).into());
                            }
                        },
                        TemplatePart::Hole { .. } => {
                            return Err(Unsupported::new("a text hole of this type", at).into());
                        }
                    };
                }
                n
            }
            _ => return Err(Unsupported::new("a text hole of this type", at).into()),
        };
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// A built-in called as a statement: `center(s, row)`, which draws as
    /// `text` does, and `settile` (assets.rs).
    pub(crate) fn builtin_stmt(
        &mut self,
        b: Builtin,
        c: &'a Call,
        env: &mut Env,
        base: usize,
        at: &str,
    ) -> R<Flow<'a>> {
        match (b, c.args.as_slice()) {
            (Builtin::Center, [Arg::Value(text), Arg::Value(row)]) => {
                self.charge_text(text, env, base)?;
                self.value(row, env, base)?;
                Ok(Flow::Next)
            }
            (Builtin::Settile, [Arg::Value(m), Arg::Value(x), Arg::Value(y), Arg::Value(t)]) => {
                let vals = vec![
                    self.value(m, env, base)?,
                    self.value(x, env, base)?,
                    self.value(y, env, base)?,
                    self.value(t, env, base)?,
                ];
                self.settile(&vals, at)?;
                Ok(Flow::Next)
            }
            _ => Err(Unsupported::new("a built-in called as a statement", at).into()),
        }
    }
}
