//! Review rv74's probes of commit 76f6a101 (leaf JOXGM2: maps, tileprops
//! and animations in the typed AST and the interpreter). Each is marked
//! `#[ignore = "rv74 F<n>: ..."]` and fails under `--include-ignored`
//! while its finding stands.

use ldh_ir::{Input, Poke, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game G { target: dmg, edition: 1 }
sprite hero 8x8 (idle)
tiles ts (empty, wall)
";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap()
}

/// 04 §3 ▸ Recycling pools: a `recycle` pool never refuses a spawn, and
/// its oldest member is "the one whose spawn statement ran earliest,
/// legend spawns counting in legend order at the scene's start". Three
/// legend spawns into a recycle pool of two leave the second and third
/// (columns 1 and 2, x = 8 and 16); assets.rs ▸ legend_spawns skips the
/// third as if the pool did not recycle, leaving columns 0 and 1.
#[test]
#[ignore = "rv74 F1: a legend spawn into a full recycle pool is dropped instead of replacing the oldest member"]
fn rv74_legend_spawn_into_a_full_recycle_pool_replaces_the_oldest() {
    let src = format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  wait 99\n}}\npool heroes: Hero[2] recycle\nmap level cell 8 ram legend {{ '.': empty, 'w': empty spawn Hero in heroes }} \"\"\"\nwww.\n\"\"\"\nscene Level {{\n  map level\n  wait 9\n}}\nstart Level\n"
    );
    let r = records(&src, 1);
    let mut xs: Vec<i64> = r[0].actors.iter().map(|a| a.fields["pos.x"]).collect();
    xs.sort();
    assert_eq!(xs, [8 << 8, 16 << 8], "{:?}", r[0].actors);
}

/// A poke names a compared path (06 ▸ Trace format); a ROM map's cells
/// are in no RAM the ROM could poke, and 04 §7 ▸ Logic-readable maps lets
/// only a `ram` or `edits` map change. trace.rs ▸ poke_cell gives the ROM
/// map a shadow anyway, so `tile_at` reads a cell the ROM can never hold.
#[test]
#[ignore = "rv74 F2: a poke to a ROM map's cell is accepted and changes what tile_at reads"]
fn rv74_a_poke_to_a_rom_maps_cell_is_refused() {
    let src = format!(
        "{HEAD}map level cell 8 legend {{ '.': empty, '#': wall }} \"\"\"\n.#\n\"\"\"\nvar k: ts.Tile = ts.empty\nscene Level {{\n  map level\n  loop {{\n    k = tile_at(level, 0, 0)\n    wait 1\n  }}\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    let mut inp: Input = input(4, &[]);
    inp.pokes = vec![
        (
            2,
            vec![Poke {
                path: "maps.level.r0c0".into(),
                raw: 1,
            }],
        )
            .into(),
    ];
    match run(&files, &inp) {
        Err(_) => {}
        Ok(r) => panic!(
            "the poke was taken: k reads {:?} by tick",
            r.iter().map(|r| r.vars["k"]).collect::<Vec<_>>()
        ),
    }
}

/// 05 ▸ Spawn points in maps: "A kind with a `cell` field, one that
/// conforms to `Gridded` or the protocols beside it, … also gets `cell`
/// set to the legend cell's grid coordinates", overriding its default as
/// `pos` is. assets.rs ▸ legend_spawns sets `pos` only, so a legend crate
/// at column 2, row 1 keeps `Cell(x: 0, y: 0)` (Sokoban's hero and crates,
/// spikes/s4/sokoban.ldh).
#[test]
#[ignore = "rv74 F7: a Gridded kind's legend spawn keeps its default `cell` instead of the legend cell's coordinates"]
fn rv74_a_gridded_legend_spawn_gets_its_cell() {
    let src = format!(
        "{HEAD}use std.grid {{ Cell, Gridded }}\nactor Crate: Gridded 8x8 sprite hero {{\n  cell: Cell = Cell(x: 0, y: 0)\n  wait 99\n}}\npool crates: Crate[2]\nmap level cell 8 ram legend {{ '.': empty, 'c': empty spawn Crate in crates }} \"\"\"\n...\n..c\n\"\"\"\nscene Level {{\n  map level\n  wait 9\n}}\nstart Level\n"
    );
    let r = records(&src, 1);
    let a = &r[0].actors[0];
    assert_eq!(
        (a.fields["pos.x"], a.fields["pos.y"]),
        (16 << 8, 8 << 8),
        "{a:?}"
    );
    assert_eq!((a.fields["cell.x"], a.fields["cell.y"]), (2, 1), "{a:?}");
}

/// 05 ▸ Spawn points in maps: in a map larger than the screen a legend
/// spawn is a spawn point the camera streamer arms "when its column enters
/// the activation band (2 tiles past the screen's right edge)"; only "in a
/// one-screen map every point spawns at scene start". The streamer is not
/// built, and assets.rs ▸ legend_spawns makes every point at the start
/// whatever the map's size, so an actor 30 columns out (x = 240, past the
/// band at 160 + 16) is live in the first tick instead of the run
/// stopping as Unsupported.
#[test]
#[ignore = "rv74 F8: a streamed map's legend spawns are all made at the scene start instead of stopping"]
fn rv74_a_wide_maps_far_legend_spawn_is_not_made_at_the_start() {
    let src = format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  wait 99\n}}\npool heroes: Hero[2]\nmap level cell 8 ram legend {{ '.': empty, 'w': empty spawn Hero in heroes }} \"\"\"\n{{.*30}}w{{.*9}}\n\"\"\"\nscene Level {{\n  map level\n  wait 9\n}}\nstart Level\n"
    );
    let files = parse_clean("t.ldh", &src);
    if let Ok(r) = run(&files, &input(1, &[])) {
        assert!(
            r[0].actors.is_empty(),
            "made at the start: {:?}",
            r[0].actors
        );
    }
}
