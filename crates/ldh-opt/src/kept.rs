//! The temporaries a call, an `emit` or a spawn keeps across it, cut to
//! those it needs.

use ldh_ir::lir::{Op, Operand};

use crate::live::Live;
use crate::ops::Loc;

/// `op`'s kept temporaries cut to the bytes live after it, and, for a
/// spawn that runs its kind's defaults, the ones its arguments name: it
/// reads them after the routine, from the temporaries it gave back
/// (ldh-gb calls.rs). The lowering makes no such spawn with arguments
/// (spawn_late passes none), so the argument half runs only on LIR written
/// by hand, as in the tests. Whether it changed.
pub(crate) fn trim(op: &mut Op, live: &Live) -> bool {
    let mut need = live
        .iter()
        .filter_map(|l| match l {
            Loc::Tmp(i) => Some(i + 1),
            Loc::Mem(_) => None,
        })
        .max()
        .unwrap_or(0);
    let kept = match op {
        Op::Call { live_temps, .. } | Op::Emit { live_temps, .. } => live_temps,
        Op::Spawn {
            args,
            live_temps: Some(live_temps),
            ..
        } => {
            for (_, o) in args.iter() {
                if let Operand::Tmp { index, ty } = o {
                    need = need.max(index.saturating_add(ty.bytes() as u8));
                }
            }
            live_temps
        }
        _ => return false,
    };
    if need < *kept {
        *kept = need;
        return true;
    }
    false
}
