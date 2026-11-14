//! The `dmg` target's harness: gbcli, driven through `gbcli serve` in its
//! own protocol crate's types (07 ▸ How `ldh` talks to gbcli). `ldh` never
//! defines a twin of a gbcli wire type. A ROM run becomes a trace whose
//! records hold what the layout names, for [`crate::compare`].

mod decode;
mod error;
mod keys;
mod plan;
mod serve;
mod symbols;

pub use error::{FoundProtocol, HarnessError, check_protocol};
pub use keys::key_events;
pub use plan::Plan;
pub use serve::Serve;
pub use symbols::Symbols;

use gbcli_protocol::Op;
use ldh_ir::{Input, TraceRecord};

/// Runs the ROM `serve` was started on for `input`: one request to the
/// layout's `$ready`, then one per tick boundary, each applying that
/// tick's key changes and pokes, running until the tick counter reads the
/// next tick and reading every byte the layout names
/// (`spikes/s2/trace.md` ▸ Boundary protocol). Record k is the state
/// after tick k − 1.
pub fn run_rom(
    serve: &mut Serve,
    plan: &Plan,
    input: &Input,
) -> Result<Vec<TraceRecord>, HarnessError> {
    serve.call(Op::Run(plan.ready()))?;
    let mut records = Vec::with_capacity(input.ticks as usize);
    for (tick, keys) in (0..input.ticks).zip(key_events(input)) {
        let pokes = input
            .pokes
            .iter()
            .filter(|g| g.tick == tick)
            .flat_map(|g| g.pokes.iter().cloned())
            .collect::<Vec<_>>();
        let result = serve.call(Op::Run(plan.boundary(tick, keys, &pokes)?))?;
        let values = result
            .reads
            .unwrap_or_default()
            .into_iter()
            .map(|r| {
                r.value.ok_or_else(|| {
                    HarnessError::Pipe(format!(
                        "tick {tick}: `{}` read no value: {:?}",
                        r.expr, r.error
                    ))
                })
            })
            .collect::<Result<Vec<i64>, _>>()?;
        records.push(plan.decode(&values)?);
    }
    Ok(records)
}
