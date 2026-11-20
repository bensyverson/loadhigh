//! Each tick's cost on a built ROM under a case's input, keys and pokes
//! alike, and a cycle profile of one chosen tick: `ldh measure`'s own
//! measurement (ldh_gbcli::measure::measure_ticks), which the verb runs
//! with no pokes, for scripts/r7_figures.py.
//!
//! Usage: `cargo run -q -p ldh --example tick_costs -- ROM LAYOUT
//! INPUT.json [PROFILE_TICK]`, with `LDH_GBCLI` naming gbcli. ROM's .sym
//! sits beside it and LAYOUT is the `.layout.json` `ldh build` wrote;
//! INPUT is a case's `input.json` (fixtures/README.md ▸ traces), its
//! pokes by layout path. Prints one JSON object: `ticks`, each tick's
//! `[tick, scene, m, exempt]`, `exempt` being why the verb lists the tick
//! apart and never gates it (`"scene change"` or `"display off"`) or null,
//! and `m` leaving out a `cut`'s between-ticks wait before the tick;
//! `cut_waits`, each such wait as `[tick, m]`, which the verb lists apart
//! and never gates (06 ▸ Budgets, Revision 615); and with PROFILE_TICK
//! `profile`,
//! that tick's routines `[label, calls, inclusive_t, exclusive_t]`, most
//! inclusive first.

use std::path::{Path, PathBuf};

use gbcli_protocol::{Op, ProfileArgs};
use ldh_gbcli::Serve;
use ldh_gbcli::measure::{Probe, Script, measure_ticks, report};
use ldh_ir::{Input, Layout};
use ldh_oracle::gbcli::{Plan, Symbols, key_events};
use ldh_target::Target;

fn fail(why: String) -> ! {
    eprintln!("tick_costs: {why}");
    std::process::exit(1)
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| fail(format!("{}: {e}", p.display())))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        fail("usage: tick_costs ROM LAYOUT INPUT.json [PROFILE_TICK]".into());
    }
    let rom = PathBuf::from(&args[0]);
    let layout: Layout = serde_json::from_str(&read(Path::new(&args[1])))
        .unwrap_or_else(|e| fail(format!("the layout: {e}")));
    let input =
        Input::from_json(&read(Path::new(&args[2]))).unwrap_or_else(|e| fail(format!("{e}")));
    let profile_tick: Option<u32> = args.get(3).map(|t| t.parse().expect("a tick"));
    let bin = PathBuf::from(std::env::var("LDH_GBCLI").unwrap_or_else(|_| "gbcli".into()));
    // A session store of its own: a session named again in a store that
    // holds it resumes from where it stopped.
    let work = rom
        .parent()
        .unwrap_or(Path::new("."))
        .join(format!("tick-costs-{}", std::process::id()));
    std::fs::create_dir_all(work.join(".gbcli")).unwrap_or_else(|e| fail(format!("{e}")));
    let symbols = Symbols::parse(&read(&rom.with_extension("sym")));
    let plan = Plan::new(&layout, &symbols).unwrap_or_else(|e| fail(format!("{e}")));
    let probe = Probe::from_layout(&layout, |a| symbols.resolve(a))
        .unwrap_or_else(|e| fail(format!("{e}")));
    let pokes_at = |tick: u32| {
        let pokes: Vec<_> = input
            .pokes
            .iter()
            .filter(|g| g.tick == tick)
            .flat_map(|g| g.pokes.iter().cloned())
            .collect();
        plan.boundary(tick, Vec::new(), &pokes)
            .unwrap_or_else(|e| fail(format!("{e}")))
            .writes
    };
    let keys = key_events(&input);
    let script = Script {
        ticks: input.ticks,
        keys: keys.clone(),
        pokes: input
            .pokes
            .iter()
            .map(|g| (g.tick, pokes_at(g.tick)))
            .collect(),
    };
    let mut serve = Serve::start(&bin, &work, Some(("tick-costs", &rom)))
        .unwrap_or_else(|e| fail(format!("{e}")));
    let costs =
        measure_ticks(&mut serve, &probe, &script).unwrap_or_else(|e| fail(format!("{e:?}")));
    drop(serve);
    // Which ticks the verb exempts, by the verb's own report: its scene
    // changes and display-off ticks (06 ▸ Budgets; question 640 (a)).
    let names = probe.scene.as_ref().map_or(&[][..], |s| &s.names[..]);
    let r = report(&costs, names, ldh::measure::frame_m(Target::Dmg));
    let why = |tick: u32| {
        r.scenes.iter().find_map(|s| {
            if s.changes.iter().any(|c| c.tick == tick) {
                Some("scene change")
            } else if s.display_off.iter().any(|f| f.tick == tick) {
                Some("display off")
            } else {
                None
            }
        })
    };
    let ticks: Vec<serde_json::Value> = costs
        .iter()
        .map(|c| serde_json::json!([c.tick, c.scene, c.m, why(c.tick)]))
        .collect();
    let mut waits: Vec<(u32, u64)> = r
        .scenes
        .iter()
        .flat_map(|s| s.cut_waits.iter().map(|f| (f.tick, f.m)))
        .collect();
    waits.sort_unstable();
    let mut out = serde_json::json!({ "ticks": ticks, "cut_waits": waits });
    if let Some(t) = profile_tick {
        out["profile"] = profile(&bin, &work, &rom, &plan, &input, &keys, t);
    }
    let _ = std::fs::remove_dir_all(&work);
    println!("{out}");
}

/// Runs to tick `t`'s start as the oracle does, then tick `t` alone under
/// gbcli's profiler.
fn profile(
    bin: &Path,
    work: &Path,
    rom: &Path,
    plan: &Plan,
    input: &Input,
    keys: &[Vec<gbcli_protocol::KeyEvent>],
    t: u32,
) -> serde_json::Value {
    let mut serve = Serve::start(bin, work, Some(("tick-profile", rom)))
        .unwrap_or_else(|e| fail(format!("{e}")));
    let call = |serve: &mut Serve, op| serve.call(op).unwrap_or_else(|e| fail(format!("{e}")));
    call(&mut serve, Op::Run(plan.ready()));
    let mut made = None;
    for tick in 0..=t {
        let pokes: Vec<_> = input
            .pokes
            .iter()
            .filter(|g| g.tick == tick)
            .flat_map(|g| g.pokes.iter().cloned())
            .collect();
        let k = keys.get(tick as usize).cloned().unwrap_or_default();
        let mut args = plan
            .boundary(tick, k, &pokes)
            .unwrap_or_else(|e| fail(format!("{e}")));
        args.read = Vec::new();
        if tick == t {
            args.profile = Some(ProfileArgs { top: None });
        }
        made = Some(call(&mut serve, Op::Run(args)));
    }
    let mut rows: Vec<_> = made
        .and_then(|m| m.profile)
        .map(|p| p.routines)
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.calls > 0)
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.inclusive_t));
    serde_json::Value::Array(
        rows.iter()
            .map(|r| {
                let name = r.name.clone().unwrap_or_else(|| format!("${:04X}", r.addr));
                serde_json::json!([name, r.calls, r.inclusive_t, r.exclusive_t])
            })
            .collect(),
    )
}
