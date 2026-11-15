//! Review rv102 F2's other half: only a top HUD's rows hide objects. A
//! bottom HUD's window and the `messages` box's segment leave OBJ on (05 ▸
//! HUD; 06 ▸ Window and sprites at a split: a segment's entry writes only
//! WX), so the cartridge draws objects over them.

use crate::rv102_probes::frame_after;

fn game(settings: &str, layout: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}
sprite hero 8x16 (stand)
tiles ts (empty, wall)
map level cell 8 ram legend {{ '.': empty, '@': empty spawn Hero }} \"\"\"
{layout}
\"\"\"
actor Hero 8x16 sprite hero {{
  wait 99
}}
scene S {{
  map level
  {settings}
  wait 99
}}
start S
"
    )
}

/// The hero stands on the map's last two rows, under a bottom HUD's row.
#[test]
fn a_bottom_hud_row_shows_objects() {
    let rows = ["....\n"; 16].concat();
    let f = frame_after(&game("hud bottom 1", &format!("{rows}..@.")), 2);
    // Rows 16 and 17: the hero's top half at y 128, its bottom at 136.
    assert_eq!(f.shade(16, 136), 2, "a bottom HUD keeps OBJ on");
}

/// Below a top HUD, the box's rows show the hero.
#[test]
fn a_messages_box_row_below_a_top_hud_shows_objects() {
    let f = frame_after(
        &game("hud top 1\n  messages rows 2 at row 2", "....\n....\n..@."),
        2,
    );
    // The hero covers rows 2 and 3 (y 16 to 31), the box's rows.
    assert_eq!(f.shade(16, 16), 2, "the box's segment leaves OBJ on");
}
