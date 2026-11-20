//! A scene's `sprites cycle` lowered (04 §7 ▸ Sprites; question 875):
//! its kept groups, its cycled groups by first ordinal over the groups the
//! scene holds (the interpreter's walk, ldh-interp cycle.rs ▸ ordinals),
//! Q and D, and the cycle's WRAM; a scene with no cycle, or a program with
//! no sprites, has none.

use ldh_ir::lir::{ArtObject, SheetArt, SpriteCycle};

/// `Dot` in two pools and its single slot, a kind with no sprite, and a
/// kept `Ship`; `Field` spawns into `dots` and Dot's single slot, not
/// `spare`; `Plain` has no cycle.
const GAME: &str = "game C { target: dmg, edition: 1 }
sprite dot 8x16 (a)
sprite ship 16x16 (a)
actor Dot 8x16 sprite dot {
  loop { yield }
}
actor Ghost 8x8 {
  loop { yield }
}
actor Ship 16x16 sprite ship {
  loop { yield }
}
pool dots: Dot[12]
pool spare: Dot[4]
scene Field {
  sprites cycle keep Ship
  spawn Ship(pos: (72, 120))
  spawn Ghost(pos: (0, 0))
  spawn Dot(pos: (0, 100))
  spawn Dot(pos: (0, 60)) in dots
  wait 5
  goto Plain
}
scene Plain {
  spawn Dot(pos: (0, 60)) in spare
  loop { yield }
}
start Field
";

fn sheet(name: &str, cols: u16) -> SheetArt {
    SheetArt {
        name: name.into(),
        tiles: vec![0; usize::from(cols) * 32],
        width: 8 * cols,
        height: 16,
        frames: vec![
            (0..cols)
                .map(|c| ArtObject {
                    dx: 8 * c,
                    dy: 0,
                    tile: 2 * c,
                    flip_x: false,
                    flip_y: false,
                })
                .collect(),
        ],
    }
}

fn lowered(text: &str, art: &[SheetArt]) -> ldh_ir::lir::Program {
    let parses = vec![ldh_syntax::check("cycle.ldh", text)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "does not check");
    ldh_lower::lower_with_art(&checked, art).unwrap_or_else(|e| panic!("{e:?}"))
}

fn group(p: &ldh_ir::lir::Program, kind: &str, pool: Option<&str>) -> usize {
    p.groups
        .iter()
        .position(|g| p.kinds[g.kind].name == kind && g.pool.as_deref() == pool)
        .unwrap_or_else(|| panic!("no group {kind} {pool:?}"))
}

#[test]
fn a_cycled_scene_lowers_its_walk_by_ordinals() {
    let p = lowered(GAME, &[sheet("dot", 1), sheet("ship", 2)]);
    let field = &p.scenes[0];
    assert_eq!(
        field.cycle,
        Some(SpriteCycle {
            kept: vec![group(&p, "Ship", None)],
            cycled: vec![
                (group(&p, "Dot", Some("dots")), 0),
                (group(&p, "Dot", None), 12)
            ],
            ordinals: 13,
            step: 8,
        })
    );
    assert_eq!(p.scenes[1].cycle, None, "Plain has no cycle");
}

#[test]
fn the_cycle_has_its_state_in_wram_beside_the_shadow_oam() {
    let p = lowered(GAME, &[sheet("dot", 1), sheet("ship", 2)]);
    let oam = p.memory.symbol("wOAM").expect("the shadow OAM");
    let cyc = p.memory.symbol("wCycle").expect("the cycle's bytes");
    assert_eq!(cyc.address, oam.address + oam.bytes);
}

#[test]
fn without_sprites_a_cycle_lowers_to_nothing() {
    let p = lowered(GAME, &[]);
    assert!(p.sprites.is_none());
    assert!(p.scenes.iter().all(|s| s.cycle.is_none()));
    assert!(p.memory.symbol("wCycle").is_none());
}
