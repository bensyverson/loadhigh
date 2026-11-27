//! Leaf KyXAi0: the interpreter reads a seamless change's stream set from
//! the shared tile slots (ldh-ir tile_slots.rs) when its host gives none,
//! so `ldh run`, which has no ROM and no art, streams what the cartridge
//! does: a scene's tilesets the old scene does not hold, through the
//! queue's share, with `loading` held until they land. A host's own table
//! (`Placement::stream_sets`) still wins for the pair it names.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{check, parse_clean};

/// Scene A, then B by a seamless change at tick 1; each shows a map of a
/// tileset of `kinds` kinds, B's a screen of 20 by 18 cells. B notes the
/// tick its script first reads `loading` false.
fn program(kinds: usize, same_tileset: bool) -> String {
    let names = |p: &str| {
        (0..kinds)
            .map(|k| format!("{p}_{k}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let row = ".".repeat(20);
    let rows = vec![row; 18].join("\n");
    let (tb, kb) = if same_tileset {
        ("ta", "ta")
    } else {
        ("tb", "tb")
    };
    let tiles_b = if same_tileset {
        String::new()
    } else {
        format!("tiles tb ({})\n", names("tb"))
    };
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ta ({})\n{tiles_b}\
         map ma cell 8 legend {{ '.': ta_0 }} \"\"\"\n.\n\"\"\"\n\
         map mb cell 8 tiles {tb} legend {{ '.': {kb}_0 }} \"\"\"\n{rows}\n\"\"\"\n\
         var done: u32 = 0\n\
         scene A {{\n  map ma\n  wait 1\n  goto B seamless\n}}\n\
         scene B {{\n  map mb\n  wait until !loading\n  done = ticks\n  wait 40\n}}\nstart A\n",
        names("ta")
    )
}

fn run(src: &str, ticks: u32, placement: Placement) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::new(&checked).unwrap();
    i.set_shape(TraceShape {
        display: true,
        stream: true,
        ..TraceShape::default()
    });
    i.set_placement(placement);
    (0..ticks)
        .map(|_| {
            i.tick(&[]).unwrap();
            i.record()
        })
        .collect()
}

fn loading(rs: &[TraceRecord]) -> Vec<bool> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().loading)
        .collect()
}

/// The ticks `loading` holds true after tick 1's goto.
fn loaded_after(rs: &[TraceRecord]) -> usize {
    loading(rs).iter().filter(|&&l| l).count()
}

fn injected(tiles: u32) -> Placement {
    let mut p = Placement::default();
    p.stream_sets.insert(("A".into(), "B".into()), tiles);
    p
}

#[test]
fn a_host_with_no_table_streams_the_new_scenes_tileset_from_the_shared_slots() {
    // 2 x 200 tiles total more than 255: scoped, so B's 200 stream.
    let src = program(200, false);
    let rs = run(&src, 80, Placement::default());
    let want = run(&src, 80, injected(200));
    assert_eq!(
        loading(&rs),
        loading(&want),
        "the shared table is 200 tiles"
    );
    // Seven a tick behind the map draw's three: well past a draw alone.
    assert!(loaded_after(&rs) > 25, "{}", loaded_after(&rs));
    let resident = run(&program(40, false), 80, Placement::default());
    assert!(loaded_after(&resident) < 6, "{}", loaded_after(&resident));
}

#[test]
fn a_tileset_both_scenes_hold_streams_nothing() {
    // One tileset of 300 kinds is scoped too; both scenes hold it.
    let src = program(300, true);
    let rs = run(&src, 80, Placement::default());
    let resident = run(&program(40, true), 80, Placement::default());
    assert_eq!(loading(&rs), loading(&resident));
}

#[test]
fn a_hosts_own_table_wins_for_the_pair_it_names() {
    let src = program(200, false);
    let rs = run(&src, 80, injected(7));
    let shared = run(&src, 80, Placement::default());
    assert!(loaded_after(&rs) < loaded_after(&shared));
    let none = run(&src, 80, injected(0));
    assert!(loaded_after(&none) < loaded_after(&rs));
}
