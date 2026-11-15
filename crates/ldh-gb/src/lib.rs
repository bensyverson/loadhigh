//! Turns LIR into RGBDS assembly text by spikes/patterns.md's rows (design
//! part 06 ▸ Stages 5), with the hardware layer's assembly as an embedded
//! file (`runtime.asm`). Every SECTION is named `file:line:owner` for its
//! source, so a linker message, which names a section and no line, maps
//! back to the `.ldh` line ([`section_source`]); nothing is placed in
//! `$0000–$00FF` but the vectors, and every block label, each a possible
//! resume, is asserted to be at `$0100` or above.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod asm;
mod code;
mod cond;
mod dispatch;
mod lifecycle;
mod walk;

use std::fmt;

use ldh_ir::lir::{Program, Raise, ScriptOwner};

use crate::asm::{Asm, hex};

/// The hardware layer, ported from the spikes' runtime includes.
const RUNTIME: &str = include_str!("runtime.asm");

/// Why a program has no assembly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmitError {
    /// A construct patterns.md has no row for: a table defect to report,
    /// never lowered by improvisation (stage 4 plan ▸ What binds).
    NoRow(String),
    /// LIR that breaks its own invariants: a lowering defect.
    Lir(String),
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EmitError::NoRow(what) => write!(f, "no pattern-table row for {what}"),
            EmitError::Lir(what) => write!(f, "malformed LIR: {what}"),
        }
    }
}

impl std::error::Error for EmitError {}

/// A block's label: script `sid`, block `bid`.
pub(crate) fn label(sid: usize, bid: usize) -> String {
    format!("S{sid}_B{bid}")
}

/// Scene `si`'s dispatch of event `e` (K8's `e_dispatch_<scene>`).
pub(crate) fn dispatch_label(si: usize, e: usize) -> String {
    format!("D{si}_E{e}")
}

/// The source a section was named for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionSource {
    pub file: String,
    pub line: u32,
    pub owner: String,
}

/// The source of the first section `message` names, read from its
/// `"file:line:owner"` name; None when it names none of ours.
pub fn section_source(message: &str) -> Option<SectionSource> {
    message.split('"').skip(1).step_by(2).find_map(|name| {
        let name = name.split('#').next()?;
        let mut parts = name.splitn(3, ':');
        let file = parts.next()?;
        let line = parts.next()?.parse().ok()?;
        let owner = parts.next()?;
        (!file.is_empty()).then(|| SectionSource {
            file: file.to_owned(),
            line,
            owner: owner.to_owned(),
        })
    })
}

/// The program's assembly: one RGBDS source holding its state's labels,
/// the hardware layer and its code.
pub fn emit(p: &Program) -> Result<String, EmitError> {
    let mut a = Asm::default();
    let file = p
        .scripts
        .first()
        .map_or_else(|| "game.ldh".to_owned(), |s| lifecycle::origin(s).0);
    a.comment(format!("Emitted by ldh-gb from {file}'s LIR."));
    memory(&mut a, p, &file);
    for (n, line) in RUNTIME.lines().enumerate() {
        a.text
            .push_str(&line.replace("@LINE@", &(n + 1).to_string()));
        a.text.push('\n');
    }
    code(&mut a, p, &file)?;
    Ok(a.text)
}

/// The state's labels at LIR's addresses: the program-fixed words in one
/// section, and each union symbol in a piece of one `SECTION UNION`, since
/// the scenes' arms overlay; then the hardware layer's own words.
fn memory(a: &mut Asm, p: &Program, file: &str) {
    let m = &p.memory;
    let fixed: Vec<_> = m
        .symbols
        .iter()
        .filter(|s| s.address < m.union_start)
        .collect();
    if let Some(first) = fixed.first() {
        a.section(file, 1, "state", &format!("WRAM0[{}]", hex(first.address)));
        let mut at = first.address;
        for s in fixed {
            if s.address > at {
                a.op(format!("ds {}", s.address - at));
            }
            a.label(format!("{}:", s.name));
            a.op(format!("ds {}", s.bytes));
            at = s.address + s.bytes;
        }
    }
    for s in m.symbols.iter().filter(|s| s.address >= m.union_start) {
        let kind = format!("WRAM0[{}]", hex(m.union_start));
        a.union_section(file, 1, "scene union", &kind);
        if s.address > m.union_start {
            a.op(format!("ds {}", s.address - m.union_start));
        }
        a.label(format!("{}:", s.name));
        a.op(format!("ds {}", s.bytes));
    }
}

fn code(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    let owner_origin = |o: ScriptOwner| {
        p.scripts
            .iter()
            .find(|s| s.owner == o)
            .map_or((file.to_owned(), 1), lifecycle::origin)
    };
    a.section(file, 1, "start-up", "ROM0");
    lifecycle::program_init(a, p);
    for (si, s) in p.scenes.iter().enumerate() {
        let (f, line) = owner_origin(ScriptOwner::Scene(si));
        a.section(&f, line, &format!("{} walk", s.name), "ROM0");
        lifecycle::tick(a, p, si);
        walk::scene_walks(a, p, si)?;
        lifecycle::phase4(a, p, si)?;
        a.section(&f, line, &format!("{} dispatch", s.name), "ROM0");
        dispatch::dispatches(a, p, si)?;
        a.section(&f, line, &format!("{} lifecycle", s.name), "ROM0");
        lifecycle::phase5(a, p, si);
        lifecycle::scene_start(a, p, si);
    }
    let any_suspends = p.scenes.iter().any(|s| s.suspends);
    for (k, kind) in p.kinds.iter().enumerate() {
        let (f, line) = owner_origin(ScriptOwner::Kind(k));
        a.section(&f, line, &format!("{} walk", kind.name), "ROM0");
        walk::kind_walk(a, p, k)?;
        if any_suspends {
            walk::kind_walk_second(a, p, k)?;
        }
    }
    for (g, group) in p.groups.iter().enumerate() {
        let (f, line) = owner_origin(ScriptOwner::Kind(group.kind));
        let name = group.pool.as_deref().unwrap_or(&p.kinds[group.kind].name);
        a.section(&f, line, &format!("{name} spawn"), "ROM0");
        lifecycle::spawn(a, p, g);
    }
    let saves_emitter = p.scenes.iter().any(|s| {
        s.dispatches.iter().any(|d| {
            d.entries.iter().any(|e| {
                matches!(
                    e.raise,
                    Raise::Compare {
                        kind_places: Some(_),
                        ..
                    }
                )
            })
        })
    });
    for (sid, script) in p.scripts.iter().enumerate() {
        let (f, line) = lifecycle::origin(script);
        a.section(&f, line, &script.name, "ROM0");
        let cx = code::ScriptCx {
            p,
            sid,
            script,
            trail: code::trail_of(p, script),
            saves_emitter,
        };
        code::script(a, &cx)?;
        for bid in 0..script.blocks.len() {
            let l = label(sid, bid);
            a.op(format!(
                "ASSERT {l} >= $0100, \"resume label {l} below $0100\""
            ));
        }
    }
    let counters = std::mem::take(&mut a.counters);
    if !counters.is_empty() || saves_emitter {
        a.section(file, 1, "runtime words", "WRAM0");
        for c in counters {
            a.label(c);
            a.op("db");
        }
        if saves_emitter {
            a.label("wEmitter");
            a.op("ds 2");
        }
    }
    Ok(())
}
