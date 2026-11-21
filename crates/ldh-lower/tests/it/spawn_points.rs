//! Leaf wahleh: a map larger than the screen's legend spawns are spawn
//! points on the ROM (05 ▸ Spawn points in maps, Revisions 565 and 568):
//! each scene option showing one carries a table of its points, the
//! band's camera positions and the despawn line from ldh-target's
//! stream.rs, its state kept in `wPoints`; the despawn is a kill, so a
//! kind spawned there can end; and what the ROM does not build is
//! refused by name. The oracle's spawns.rs runs the built ones.

use ldh_ir::lir;
use ldh_lower::LowerError;

use crate::support::{lower_text, repo};

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// A 64 × 18 map of `storage` whose `w` cells spawn `W` into `ws`, of
/// `pool` (its capacity, then `recycle` or nothing), one row per entry of
/// `rows`, then `rest`.
fn program(rows: &[&str], storage: &str, pool: &str, rest: &str) -> String {
    let mut grid: Vec<String> = rows.iter().map(|r| format!("{r:.<64}")).collect();
    while grid.len() < 18 {
        grid.push(".".repeat(64));
    }
    format!(
        "game P {{ target: dmg, edition: 1 }}
tiles ts (empty)
actor W 8x8 {{}}
pool ws: W{pool}
map wide cell 8 {storage} legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
{rest}",
        grid.join("\n")
    )
}

const SCENE: &str = "scene Level {\n  map wide\n  wait 9999\n}\nstart Level\n";

fn shown(p: &lir::Program) -> &lir::SceneMap {
    &p.scenes[0].map.as_ref().expect("a map").options[0]
}

#[test]
fn a_wide_maps_points_are_a_table_beside_its_spawns() {
    // Columns 2, 21 and 22 of row 0, then column 40 of row 1.
    let src = program(
        &[
            "..w..................ww",
            "........................................w",
        ],
        "",
        "[3]",
        SCENE,
    );
    let p = lower_text("p", &src).expect("lowers");
    let m = shown(&p);
    let points = m.points.as_ref().expect("spawn points");
    assert_eq!(points.scrolls, [true, false]);
    assert_eq!(
        m.spawns.len(),
        4,
        "one spawn per point, the pool's three or not"
    );
    assert_eq!(points.points.len(), 4);
    let start: Vec<bool> = points.points.iter().map(|x| x.at_start).collect();
    assert_eq!(
        start,
        [true, true, false, false],
        "column 21 overlaps 160..176"
    );
    // Column 22's cell, 176..184, is in the band from camera 1 to 191.
    assert_eq!(points.points[2].band[0], [1, 200]);
    assert_eq!(points.points[2].band[1], [0, u16::MAX], "y does not scroll");
    // An 8 × 8 actor: gone at or below camera − 40, or at or past + 192.
    assert_eq!(points.points[2].despawn[0], [40, 192]);
    let word = p.memory.symbol("wPoints").expect("the points' state");
    assert_eq!(word.bytes, lir::Points::bytes(4));
    assert!(
        word.address + word.bytes <= p.memory.union_start,
        "outside the scenes' union"
    );
}

#[test]
fn a_one_screen_maps_spawns_stay_the_scene_starts() {
    let src = "game P { target: dmg, edition: 1 }
tiles ts (empty)
actor W 8x8 {}
pool ws: W[3]
map small cell 8 legend { '.': empty, 'w': empty spawn W in ws } \"\"\"
..w
\"\"\"
scene Level {
  map small
  wait 9999
}
start Level
";
    let p = lower_text("p", src).expect("lowers");
    assert!(shown(&p).points.is_none());
    assert!(p.memory.symbol("wPoints").is_none());
}

#[test]
fn a_tall_map_within_the_hardware_map_keeps_the_camera_for_its_points() {
    let rows = std::iter::once(format!("{:.<20}", "..w")).chain((1..24).map(|_| ".".repeat(20)));
    // 20 × 24: taller than the screen, within the hardware map.
    let src = format!(
        "game P {{ target: dmg, edition: 1 }}
tiles ts (empty)
actor W 8x8 {{}}
pool ws: W[2]
map wide cell 8 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
{SCENE}",
        rows.collect::<Vec<_>>().join("\n")
    );
    let p = lower_text("p", &src).expect("lowers");
    let points = shown(&p).points.as_ref().expect("spawn points");
    assert_eq!(points.scrolls, [false, true]);
    let cam = p
        .camera
        .as_ref()
        .expect("the camera, which the despawns read");
    assert!(
        cam.stream.is_none(),
        "no ring: the hardware map holds it whole"
    );
}

#[test]
fn spawn_points_in_a_ram_map_are_refused() {
    refused(
        &program(&["..w"], "ram", "[3]", SCENE),
        "spawn points in a `ram` map",
    );
}

#[test]
fn more_points_than_a_recycle_pool_holds_are_refused() {
    refused(
        &program(&["..w....w....w"], "", "[2] recycle", SCENE),
        "spawn points that can fill a `recycle` pool",
    );
}

#[test]
fn a_recycle_pool_its_points_cannot_fill_lowers() {
    let src = program(&["..w....w"], "", "[2] recycle", SCENE);
    let p = lower_text("p", &src).expect("lowers");
    assert!(shown(&p).points.is_some());
}

#[test]
fn a_kind_a_despawn_can_end_takes_no_reference_unchecked() {
    // No `kill` and no `recycle` pool: only the despawn ends a W.
    let rest = "actor H 8x8 {}
scene Level {
  map wide
  guard let h = spawn H() else { return }
  wait 9999
}
start Level
";
    refused(
        &program(&["..w"], "", "[3]", rest),
        "a reference to an actor a `kill` can end",
    );
}

#[test]
fn the_scroller_lowers_past_its_spawn_points() {
    let path = repo().join("examples/scroller/scroller.ldh");
    let text = std::fs::read_to_string(&path).expect("the scroller");
    match lower_text("scroller", &text) {
        Ok(_) => {}
        Err(LowerError::Unsupported { what, at }) => assert!(
            !what.contains("legend spawn") && !what.contains("spawn point"),
            "{at}: {what}"
        ),
        Err(e) => panic!("{e:?}"),
    }
}
