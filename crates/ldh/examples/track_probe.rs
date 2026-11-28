//! The register tracker over programs read from stdin, for the
//! differential fuzzer (scripts/track_fuzz.py; leaf g1BPEM).
//!
//! Usage: `cargo run -q -p ldh --example track_probe -- [SWITCHES]`.
//! Programs on stdin are separated by a line `=====`; each is tracked
//! (ldh_gb::track_code), then given the jump rewrites (ldh_gb::jumps_code)
//! as the compiler does, and printed, the outputs separated by `=====`
//! lines. SWITCHES is `default` (what the compiler runs), `off` (every
//! step off), `all`, or a comma list of the steps to turn on (from
//! `default` when the list names it first, else from none): `meet`,
//! `loops`, `relations`, `hl`, `reoffset`, `live`, `a-holds`, `temps`,
//! `temps-exits` (with `temps`), `layout`, `thread`, `relax`, `hold-de`,
//! `hold-bytes`. The selection rules the rows make (Switches::const_store
//! and the compares) do not reach text tracked here.

use std::io::Read;

use ldh_gb::{TrackSwitches, jumps_code, track_code, track_with};

fn switches(arg: Option<&str>) -> Result<TrackSwitches, String> {
    let off = TrackSwitches::OFF;
    match arg {
        None | Some("default") => Ok(TrackSwitches::DEFAULT),
        Some("off") => Ok(off),
        Some("all") => Ok(TrackSwitches {
            meet: true,
            loops: true,
            relations: true,
            hl_steps: true,
            reoffset: true,
            live_flow: true,
            a_holds: true,
            dead_temps: true,
            temps_die_at_exits: true,
            layout: true,
            thread: true,
            relax: true,
            hold_de: true,
            hold_bytes: true,
            ..off
        }),
        Some(list) => list.split(',').try_fold(off, |mut sw, name| {
            match name {
                "default" => sw = TrackSwitches::DEFAULT,
                "meet" => sw.meet = true,
                "loops" => sw.loops = true,
                "relations" => sw.relations = true,
                "hl" => sw.hl_steps = true,
                "reoffset" => sw.reoffset = true,
                "live" => sw.live_flow = true,
                "a-holds" => sw.a_holds = true,
                "temps" => sw.dead_temps = true,
                "temps-exits" => sw.temps_die_at_exits = true,
                "layout" => sw.layout = true,
                "thread" => sw.thread = true,
                "relax" => sw.relax = true,
                "hold-de" => sw.hold_de = true,
                "hold-bytes" => sw.hold_bytes = true,
                other => return Err(format!("no step {other:?}")),
            }
            Ok(sw)
        }),
    }
}

fn main() {
    let arg = std::env::args().nth(1);
    let sw = switches(arg.as_deref()).unwrap_or_else(|e| {
        eprintln!("track_probe: {e}");
        std::process::exit(2);
    });
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .expect("reading stdin");
    let outs: Vec<String> = input
        .split("\n=====\n")
        .map(|p| track_with(sw, || jumps_code(&track_code(p))))
        .collect();
    print!("{}", outs.join("=====\n"));
}
