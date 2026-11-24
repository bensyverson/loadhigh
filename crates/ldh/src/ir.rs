//! `ldh ir` (07 ▸ Verbs, the Read row): the game checked, lowered by
//! ldh-lower, and its LIR printed, as a summary of memory and trails or,
//! with `--json`, whole.

use std::fmt::Write as _;

use ldh_help::{ErrorCode, ExitCode};
use ldh_ir::lir::{self, Shape};
use ldh_lower::LowerError;
use serde::Serialize;

use crate::args::IrArgs;
use crate::error::CliError;
use crate::{Output, envelope, game};

#[derive(Serialize)]
struct IrResult<'a> {
    target: &'a str,
    lir: &'a lir::Program,
}

pub fn ir_verb(a: &IrArgs) -> Result<Output, CliError> {
    let path = a.path.as_deref().unwrap_or(".");
    let g = game::load(path, a.target)?;
    let checked = game::check(path, &g)?;
    let mut p = ldh_lower::lower(&checked).map_err(|e| lower_error(path, e))?;
    ldh_opt::optimize(&mut p, &a.passes);
    let text = if a.json {
        envelope::ok(&IrResult {
            target: g.target.name(),
            lir: &p,
        })
    } else {
        summary(&p)
    };
    Ok(Output::stdout(text, ExitCode::Success))
}

pub fn lower_error(path: &str, e: LowerError) -> CliError {
    match e {
        LowerError::Unsupported { .. } => CliError::new(
            ErrorCode::Unsupported,
            e.to_string(),
            format!(
                "ldh run {path} runs it on the interpreter, which the backend is catching up to"
            ),
        ),
        // The interpreter stops it too, so `ldh run` is no way on.
        LowerError::Unbuilt { .. } => CliError::new(
            ErrorCode::Unsupported,
            e.to_string(),
            "neither the interpreter nor the backend runs it yet; build a game without it"
                .to_owned(),
        ),
        LowerError::NotRunnable => CliError::new(
            ErrorCode::CheckFailed,
            format!("{path} does not check"),
            format!("ldh check {path} lists every error"),
        ),
        // Too big for the machine as written: no interpreter run is the
        // way on, but the way out is the figures'.
        LowerError::Overrun(o) => CliError::new(
            ErrorCode::Unsupported,
            o.message(),
            format!(
                "make room in WRAM: shrink the largest users named above; `ldh budget {path} --wram` reports them, and `ldh run {path}` runs the game on the interpreter meanwhile"
            ),
        )
        .with_overrun(*o),
        // A hardware limit the program as written reaches: the lowering's
        // remedy is the way on, and the build failed, not a missing feature.
        LowerError::Limit { ref remedy, .. } => {
            CliError::new(ErrorCode::BuildFailed, e.to_string(), remedy.clone())
        }
        LowerError::Internal(_) => CliError::new(
            ErrorCode::Unsupported,
            e.to_string(),
            "a compiler defect: report it with the game that shows it".to_owned(),
        ),
    }
}

fn trail_line(out: &mut String, t: &lir::Trail) {
    let shape = match t.shape {
        Shape::D => "D".to_owned(),
        s => {
            let at = t.record.unwrap_or(0);
            let link = if t.link { ", link" } else { "" };
            format!("{s:?} at +{at}{link}")
        }
    };
    let _ = writeln!(out, "  {}: {shape}", t.name);
}

/// Memory, then each scene and kind with its trails.
fn summary(p: &lir::Program) -> String {
    let mut out = String::new();
    let m = &p.memory;
    let _ = writeln!(
        out,
        "target {}; state ${:04X}-${:04X}, scene union ${:04X} ({} bytes)",
        p.target,
        m.symbols.first().map_or(m.union_start, |s| s.address),
        m.end.saturating_sub(1),
        m.union_start,
        m.union_len
    );
    for s in &p.scenes {
        let _ = writeln!(
            out,
            "scene {} (id {}): record ${:04X}, {} bytes",
            s.name, s.id, s.record, s.record_size
        );
        s.trails.iter().for_each(|t| trail_line(&mut out, t));
    }
    for k in &p.kinds {
        let _ = writeln!(
            out,
            "kind {} (id {}): {} bytes",
            k.name, k.id, k.record_size
        );
        k.trails.iter().for_each(|t| trail_line(&mut out, t));
    }
    for g in &p.groups {
        let slots: Vec<String> = g.slots.iter().map(|a| format!("${a:04X}")).collect();
        let name = g.pool.as_deref().unwrap_or(&p.kinds[g.kind].name);
        let _ = writeln!(out, "slots {name}: {}", slots.join(" "));
    }
    out
}
