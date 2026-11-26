//! A `fn` called with constant arguments, folded where a start or a table
//! entry names it (`[for i in 0..N: entry(i)]`, as std.racer's tables do):
//! the table is data in ROM, not a RAM cell power-on computes. Only the
//! body shapes a table entry takes fold: `let`s, `if` and `return`. Any
//! other statement, an `inout` parameter, a value that would fault (an
//! overflow, a division by zero) or a body that runs past its depth is
//! None, and the call stays code, as before, so the interpreter's fault
//! (and D-LET-FAULTS) stays the word on a bad entry.

use ldh_ir::ast::{self, CallableId, CallableKind, Clause, Pass, StmtKind};
use ldh_tables::Value;

use crate::fold::{PARAM, fold_at};

/// What running a block came to.
enum Flow {
    Next,
    Return(Value),
}

/// `fn id` of the argument values `args`, one per parameter.
pub(crate) fn call(p: &ast::Program, id: CallableId, args: Vec<Value>, depth: u8) -> Option<Value> {
    let decl = &p.callables[id.index()];
    if decl.kind != CallableKind::Fn || decl.params.iter().any(|q| q.pass != Pass::Value) {
        return None;
    }
    let mut env: Vec<(u32, Value)> = (0u32..).zip(args).map(|(i, v)| (PARAM | i, v)).collect();
    match block(p, &decl.body.block, depth, &mut env)? {
        Flow::Return(v) => Some(v),
        Flow::Next => None,
    }
}

fn block(p: &ast::Program, b: &ast::Block, depth: u8, env: &mut Vec<(u32, Value)>) -> Option<Flow> {
    let depth = depth.checked_sub(1)?;
    let mark = env.len();
    let mut flow = Flow::Next;
    for s in b {
        match &s.kind {
            StmtKind::Let { binder, value } => {
                let v = fold_at(p, value, depth, env)?;
                env.push((binder.slot.0, v));
            }
            StmtKind::Return(Some(e)) => {
                flow = Flow::Return(fold_at(p, e, depth, env)?);
                break;
            }
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => {
                let mut taken = true;
                for c in clauses {
                    let Clause::Test(e) = c else { return None };
                    if fold_at(p, e, depth, env)?.raw() == 0 {
                        taken = false;
                        break;
                    }
                }
                let branch = if taken {
                    Some(then)
                } else {
                    otherwise.as_ref()
                };
                if let Some(branch) = branch
                    && let Flow::Return(v) = block(p, branch, depth, env)?
                {
                    flow = Flow::Return(v);
                    break;
                }
            }
            _ => return None,
        }
    }
    env.truncate(mark);
    Some(flow)
}
