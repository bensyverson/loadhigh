//! Leaf x8F39B's fixes of review rv74 beyond its probes (rv74_probes.rs):
//! a legend spawn's arguments, which override the legend's `pos` and
//! `cell` (05 ▸ Spawn points in maps); a map past one screen in either
//! direction stops at its legend spawns, since the streamer that would arm
//! them is not built; `settile` on a `ram double` map stops at the double
//! lane, not as "not `ram`"; and the animation counter runs a cycle past
//! 65,536 ticks without wrapping early.

use ldh_interp::{RunError, Unsupported};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game G { target: dmg, edition: 1 }
sprite hero 8x8 (idle, a1)
tiles ts (empty, wall)
";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap()
}

fn unsupported(src: &str) -> Unsupported {
    let files = parse_clean("t.ldh", src);
    match run(&files, &input(1, &[])) {
        Err(RunError::Unsupported(u)) => u,
        other => panic!("{other:?}"),
    }
}

/// A `Crate` that stands on a cell, and a map whose legend places it with
/// `entry`.
fn crates(entry: &str, grid: &str) -> String {
    format!(
        "{HEAD}use std.grid {{ Cell, Gridded }}\nactor Crate: Gridded 8x8 sprite hero {{\n  cell: Cell = Cell(x: 0, y: 0)\n  wait 99\n}}\npool crates: Crate[2]\nmap level cell 8 ram legend {{ '.': empty, 'c': {entry} }} \"\"\"\n{grid}\n\"\"\"\nscene Level {{\n  map level\n  wait 9\n}}\nstart Level\n"
    )
}

#[test]
fn a_legend_spawns_arguments_override_its_pos_and_cell() {
    let r = records(
        &crates(
            "empty spawn Crate(pos: (1, 2), cell: Cell(x: 5, y: 6)) in crates",
            "...\n..c",
        ),
        1,
    );
    let a = &r[0].actors[0];
    assert_eq!(
        (a.fields["pos.x"], a.fields["pos.y"]),
        (1 << 8, 2 << 8),
        "{a:?}"
    );
    assert_eq!((a.fields["cell.x"], a.fields["cell.y"]), (5, 6), "{a:?}");
}

#[test]
fn a_legend_spawns_pos_argument_leaves_the_legends_cell() {
    let r = records(
        &crates("empty spawn Crate(pos: (1, 2)) in crates", "...\n..c"),
        1,
    );
    let a = &r[0].actors[0];
    assert_eq!(
        (a.fields["pos.x"], a.fields["pos.y"]),
        (1 << 8, 2 << 8),
        "{a:?}"
    );
    assert_eq!((a.fields["cell.x"], a.fields["cell.y"]), (2, 1), "{a:?}");
}

/// A map of `rows` rows of `cols` cells, its last cell a legend spawn.
fn sized(cols: usize, rows: usize) -> String {
    let mut grid = String::new();
    for r in 0..rows {
        let mut row = ".".repeat(cols);
        if r + 1 == rows {
            row.replace_range(cols - 1.., "w");
        }
        grid.push_str(&row);
        grid.push('\n');
    }
    format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  wait 99\n}}\npool heroes: Hero[2]\nmap level cell 8 ram legend {{ '.': empty, 'w': empty spawn Hero in heroes }} \"\"\"\n{grid}\"\"\"\nscene Level {{\n  map level\n  wait 9\n}}\nstart Level\n"
    )
}

#[test]
fn a_one_screen_map_spawns_every_point_at_the_start() {
    // 20 × 18 cells of 8 px is the dmg screen, 160 × 144.
    let r = records(&sized(20, 18), 1);
    let a = &r[0].actors[0];
    assert_eq!((a.fields["pos.x"], a.fields["pos.y"]), (152 << 8, 136 << 8));
}

#[test]
fn a_map_taller_than_the_screen_stops_at_its_legend_spawns() {
    let u = unsupported(&sized(20, 19));
    assert!(u.what.contains("streamer"), "{u:?}");
}

#[test]
fn a_map_wider_than_the_screen_stops_at_its_legend_spawns() {
    let u = unsupported(&sized(21, 1));
    assert!(u.what.contains("streamer"), "{u:?}");
}

#[test]
fn settile_on_a_ram_double_map_stops_at_the_double_lane() {
    let src = format!(
        "{HEAD}map level cell 8 ram double legend {{ '.': empty, '#': wall }} \"\"\"\n.#\n\"\"\"\nscene Level {{\n  map level\n  settile(level, 0, 0, ts.wall)\n  wait 9\n}}\nstart Level\n"
    );
    let u = unsupported(&src);
    assert!(u.what.contains("`double`"), "{u:?}");
}

/// This was `an_animation_cycle_past_65536_ticks_does_not_wrap_early`, over
/// an 80,000-tick cycle, which the checker now refuses (D-COUNT-RANGE,
/// rulings ▸ Eighty-second round 9). The longest cycle it takes, 65,535
/// ticks, shows its last frame to its end and then its first: a counter
/// wrapped at 65,536 would show the last frame one tick too long.
#[test]
#[ignore = "pre-release: about 0.7 s alone; 65,535 ticks; the other rv74 animation tests stay warm"]
fn prerelease_the_longest_animation_cycle_wraps_at_65535_ticks() {
    let src = "game G { target: dmg, edition: 1 }
sprite hero 8x8 (idle, a1, a2) {
  slow: [idle, a1, a2] every 21845
}
actor Hero 8x8 sprite hero {
  anim slow
  wait 65535
  wait 65535
}
scene Level {
  spawn Hero
  wait 65535
  wait 65535
}
start Level
";
    let r = records(src, 65_540);
    let frame = |t: usize| r[t].actors[0].fields["frame"];
    assert_eq!(frame(43_700), 2);
    assert_eq!(frame(65_533), 2);
    assert_eq!(frame(65_536), 0);
}
