//! What a tick pays for each routine, in calls: the bank plan's order for
//! ROM0 (bank_plan.rs; 06 ▸ Banking, Revision 1303; patterns.md Errata
//! 409 to 411).
//!
//! A routine outside ROM0 costs a trampoline's M-cycles at each call
//! (switches.rs ▸ `TRAMPOLINE_M`), whatever its body, so what decides
//! where it goes is how many calls a tick can make of it and how many
//! bytes it needs. The calls are read from the measuring build's
//! assembly, where every routine is behind its trampoline and each
//! `Far<r>` names one: a site in a script weighs one, a site in routine
//! `s` weighs `s`'s own weight (a routine called four times by a routine
//! that runs four times a tick weighs sixteen), and a site in the
//! backend's fixed ROM0 code marks the routine called but weighs one,
//! since the plan cannot tell a scene's lifecycle from the sound player
//! and counting a lifecycle as per-tick is what kept a cold `scene
//! voices` hot.
//!
//! The same sites say who calls whom, which decides which bank a banked
//! routine goes in (bank_plan.rs): [`CallGraph::neighbors`] gives each
//! routine the units it exchanges calls with and what those calls weigh.

use std::collections::HashMap;

use ldh_ir::lir::Program;

use crate::banks::Unit;

/// A measuring build's call sites, by caller, for each routine.
struct Calls {
    /// Each routine's sites in the program's own scripts: the root of the
    /// per-tick weight.
    from_scripts: Vec<u32>,
    /// `from_routines[r]`: each routine calling `r`, with its sites of it.
    from_routines: Vec<Vec<(usize, u32)>>,
    /// Whether the assembly calls the routine at all.
    called: Vec<bool>,
    /// Each routine's sites in a script or a scene's walk, by that unit.
    from_units: Vec<Vec<(Unit, u32)>>,
}

impl Calls {
    fn add_unit_site(&mut self, r: usize, unit: Unit) {
        let sites = &mut self.from_units[r];
        match sites.iter_mut().find(|(u, _)| *u == unit) {
            Some((_, count)) => *count += 1,
            None => sites.push((unit, 1)),
        }
    }
}

/// What the plan reads of a measuring build's calls.
pub(crate) struct CallGraph {
    /// Each routine's per-tick call weight.
    pub weight: Vec<u64>,
    /// `neighbors[r]`: the scripts, walks and routines that call routine
    /// `r` or are called by it, each with the per-tick weight of those
    /// calls (a script's site weighs one, a routine's site weighs the
    /// calling routine's own weight).
    pub neighbors: Vec<Vec<(Unit, u64)>>,
}

/// Each routine's per-tick call weight: `p`'s routines, from `asm` (a
/// measuring build's) and `unit_of` (which section holds which unit).
pub(crate) fn call_graph(p: &Program, asm: &str, unit_of: &HashMap<&str, Unit>) -> CallGraph {
    let calls = calls(p, asm, unit_of);
    let weight = per_tick(&calls);
    let mut neighbors: Vec<Vec<(Unit, u64)>> = vec![Vec::new(); weight.len()];
    for r in 0..weight.len() {
        for &(unit, sites) in &calls.from_units[r] {
            neighbors[r].push((unit, u64::from(sites)));
        }
        for &(caller, sites) in &calls.from_routines[r] {
            let w = u64::from(sites).saturating_mul(weight[caller]);
            neighbors[r].push((Unit::Routine(caller), w));
            neighbors[caller].push((Unit::Routine(r), w));
        }
    }
    CallGraph { weight, neighbors }
}

/// The call sites `asm` makes, by caller: a script's count for the routine
/// it calls, and a routine's for the routine it calls. A site in the
/// backend's own ROM0 code only marks the routine called.
fn calls(p: &Program, asm: &str, unit_of: &HashMap<&str, Unit>) -> Calls {
    let n = p.routines.len();
    let mut out = Calls {
        from_scripts: vec![0; n],
        from_routines: vec![Vec::new(); n],
        called: vec![false; n],
        from_units: vec![Vec::new(); n],
    };
    let mut section = "";
    for line in asm.lines() {
        if let Some(rest) = line.strip_prefix("SECTION ") {
            section = rest.split('"').nth(1).unwrap_or_default();
            continue;
        }
        let op = line.split(';').next().unwrap_or_default().trim();
        let Some(target) = crate::switches::called(op) else {
            continue;
        };
        let Some(r) = target
            .strip_prefix("Far")
            .and_then(|r| r.parse::<usize>().ok())
            .filter(|&r| r < n)
        else {
            continue;
        };
        out.called[r] = true;
        match unit_of.get(section) {
            Some(&unit @ Unit::Script(_)) => {
                out.from_scripts[r] += 1;
                out.add_unit_site(r, unit);
            }
            Some(&unit @ Unit::Walk(_)) => out.add_unit_site(r, unit),
            Some(&Unit::Routine(s)) => {
                let sites = &mut out.from_routines[r];
                match sites.iter_mut().find(|(caller, _)| *caller == s) {
                    Some((_, count)) => *count += 1,
                    None => sites.push((s, 1)),
                }
            }
            _ => {}
        }
    }
    out
}

/// Each routine's weight to a fixed point: its own script sites plus every
/// calling routine's sites times that routine's weight, and at least one
/// for a routine the assembly calls at all. D-RECURSION refuses a cycle of
/// routines; saturating arithmetic and one round a routine keep a cycle
/// that slipped from looping.
fn per_tick(calls: &Calls) -> Vec<u64> {
    let n = calls.from_scripts.len();
    let mut weight: Vec<u64> = calls
        .from_scripts
        .iter()
        .map(|&sites| u64::from(sites))
        .collect();
    for _ in 0..n {
        let before = weight.clone();
        let mut changed = false;
        for r in 0..n {
            let mut through = 0u64;
            for &(caller, sites) in &calls.from_routines[r] {
                through = through.saturating_add(u64::from(sites).saturating_mul(before[caller]));
            }
            weight[r] = u64::from(calls.from_scripts[r]).saturating_add(through);
            changed |= weight[r] != before[r];
        }
        if !changed {
            break;
        }
    }
    for (r, weight) in weight.iter_mut().enumerate() {
        if calls.called[r] {
            *weight = (*weight).max(1);
        }
    }
    weight
}
