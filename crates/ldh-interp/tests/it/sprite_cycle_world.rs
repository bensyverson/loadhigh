//! `sprites cycle` in a running scene (04 §7 ▸ Sprites; question 875):
//! the ordinals are the walk's slots of the kinds that draw and are not
//! kept, the kept kinds' actors go first, an actor not visible is a dead
//! ordinal, the state resets at each scene start, and a run given no
//! sheets keeps its state. The rule itself is tested against
//! sprite_cycle_sim.py in sprite_cycle.rs; here it is the reference the
//! table must follow.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Cycle, Interp, Placement};

use crate::support::{check, parse_clean};

/// The scenes' walk: `dots`, then `Dot`'s single slot.
const Q: usize = 17;

/// Fourteen dots on one line (ordinals 0 to 13 of a 17-ordinal walk:
/// `dots`' 16 slots, then `Dot`'s single slot, ordinal 16, on a line of
/// its own), one more off the screen (ordinal 14) and one not `visible`
/// (15); a kept two-object `Ship` on another line; a kind with no sprite
/// between them, and a pool no scene spawns into, which take no ordinal. `goto Again` after `SWITCH` ticks starts a scene with the same
/// actors.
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
pool dots: Dot[16]
pool spare: Dot[4]
proc fill() {
  spawn Ship(pos: (72, 120))
  spawn Ghost(pos: (0, 0))
  spawn Dot(pos: (0, 100))
  for i in 0..14 {
    spawn Dot(pos: ((i * 10) as px, 60)) in dots
  }
  spawn Dot(pos: (200, 60)) in dots
  let hidden = spawn Dot(pos: (150, 60)) in dots else { return }
  hidden.visible = false
}
scene First {
  sprites cycle keep Ship
  fill()
  wait SWITCH
  goto Again
}
scene Again {
  sprites cycle keep Ship
  fill()
  loop { yield }
}
start First
";

fn sheet(label: &str, cols: u32) -> ConvertedImage {
    let entry = |index| {
        Some(TileEntry {
            index,
            flip: Default::default(),
            palette: None,
        })
    };
    ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: format!("assets/sprites/{label}.png"),
            label: label.to_owned(),
            width: cols,
            height: 2,
            tiles: cols * 2,
            frames: Some(1),
            objects: Some(cols),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: (0..cols).map(|c| entry(c * 2)).collect(),
            gbc: None,
        },
        data: vec![0xFF; cols as usize * 32],
    }
}

fn art() -> Art {
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::from([
            ("dot".to_owned(), sheet("dot", 1)),
            ("ship".to_owned(), sheet("ship", 2)),
        ]),
        fonts: BTreeMap::new(),
    }
}

fn source(switch: u32) -> String {
    GAME.replace("SWITCH", &switch.to_string())
}

/// The table's positions after each of `ticks` ticks, given the sheets
/// or not.
fn tables(switch: u32, ticks: u32, sheets: bool) -> Vec<Vec<(i32, i32)>> {
    let files = parse_clean("c.ldh", &source(switch));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    if sheets {
        interp.set_placement(Placement {
            sheets: art().images,
            ..Placement::default()
        });
    }
    (0..ticks)
        .map(|_| {
            interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
            interp.object_positions(&art())
        })
        .collect()
}

/// The tables the rule gives, the state reset at tick `reset` and the
/// actors visible from tick `shown` on (none between, a tick the rule
/// still steps: the scene's phase 6 runs whether or not anything shows):
/// the ship's two objects, then the dots the rule places.
fn expected(reset: u32, shown: u32, ticks: u32) -> Vec<Vec<(i32, i32)>> {
    let mut cycle = Cycle::new(Q);
    let mut dots = vec![None; Q];
    for o in dots.iter_mut().take(14) {
        *o = Some(1);
    }
    dots[16] = Some(1);
    (0..ticks)
        .map(|t| {
            if t == reset {
                cycle = Cycle::new(Q);
            }
            if t < reset {
                return Vec::new();
            }
            if t < shown {
                cycle.order(40, 0, &[None; Q]).unwrap();
                return Vec::new();
            }
            let mut out = vec![(72, 120), (80, 120)];
            let placed = cycle.order(40, 2, &dots).unwrap();
            out.extend(placed.iter().map(|&o| match o {
                16 => (0, 100),
                _ => (o as i32 * 10, 60),
            }));
            out
        })
        .collect()
}

#[test]
fn the_kept_ship_goes_first_and_the_dots_follow_the_rule() {
    let got = tables(200, 40, true);
    assert_eq!(got, expected(0, 0, 40));
}

#[test]
fn the_order_moves_tick_by_tick() {
    let got = tables(200, 6, true);
    assert_ne!(got[0], got[1], "a forward tick, then a reversed one");
    assert_ne!(got[0][2..], got[2][2..], "the cut moves on");
}

/// The `goto`'s tick starts the new scene in phase 5, whose phase 6 runs
/// its fresh cycle over no actors (they spawn in its first tick of
/// logic, the next); a cycle carried over would give another order.
#[test]
fn a_scene_start_resets_the_cycle() {
    let (switch, ticks) = (9, 30);
    let got = tables(switch, ticks, true);
    let mut want = expected(0, 0, switch);
    want.extend(expected(switch, switch + 1, ticks).drain(switch as usize..));
    assert_eq!(got, want);
    let carried = expected(0, 0, ticks);
    assert_ne!(got[switch as usize + 1], carried[switch as usize + 1]);
}

#[test]
fn a_run_given_no_sheets_draws_the_state_it_has_without_moving_it() {
    let got = tables(200, 8, false);
    let fresh = expected(0, 0, 1).remove(0);
    for t in &got {
        assert_eq!(t, &fresh);
    }
}
