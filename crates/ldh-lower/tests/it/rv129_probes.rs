//! Review rv129's lowering probes of commits 836250ee (a `ram` map read
//! from a scene that does not show it refused by name, a kind's layer-less
//! text by the running scene) and 4ba89864 (a later race winner's rejoin).
//! Each asserts what the language requires, so a red probe is a finding.

use ldh_ir::lir::{self, Op};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"
##
##
\"\"\"
map lw cell 8 ram legend { '.': empty, '#': wall } \"\"\"
..
..
\"\"\"
var seen: bool = false
";

fn lower(body: &str) -> Result<lir::Program, LowerError> {
    lower_text("p", &format!("{HEAD}{body}"))
}

fn ops(p: &lir::Program) -> Vec<&Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .collect()
}

/// A kind spawned only from a `proc` (a K1 routine) that scene `Away`
/// calls: its code runs in `Away`, which does not show `lv`, so its read of
/// `lv` must be refused (or the spawn refused) — never lowered to read
/// `Away`'s memory as `lv`'s shadow.
#[test]
fn rv129_a_kind_spawned_from_a_proc_reading_a_ram_map_elsewhere_is_refused() {
    let r = lower(
        "actor Peek 8x8 {\n  every frame { seen = props_at(lv, 0, 0).solid }\n}\n\
         proc make(n: u8) {\n  spawn Peek()\n}\n\
         scene Level {\n  map lv\n  wait 3\n  goto Away\n}\n\
         scene Away {\n  make(1)\n  loop { yield }\n}\nstart Level\n",
    );
    match r {
        Err(LowerError::Unsupported { what, .. }) => eprintln!("refused: {what}"),
        Err(e) => panic!("not refused by name: {e}"),
        Ok(p) => {
            let reads = ops(&p)
                .iter()
                .filter(|op| matches!(op, Op::PropsAt { .. }))
                .count();
            panic!("lowered: {reads} PropsAt op(s) reading lv from scene Away");
        }
    }
}

/// The same through a `proc` with no parameters, which is inlined
/// (frames.rs ▸ inlined): statics.rs ▸ groups does not look into a call,
/// so `Peek`'s group's scenes are `Level`'s alone and its read of `lv`
/// passes ram_map_reach, though `Away` spawns it too.
#[test]
#[ignore = "red probe: rv129 F1"]
fn rv129_a_kind_spawned_from_an_inlined_proc_reading_a_ram_map_elsewhere_is_refused() {
    let r = lower(
        "actor Peek 8x8 {\n  every frame { seen = props_at(lv, 0, 0).solid }\n}\n\
         proc make() {\n  spawn Peek()\n}\n\
         scene Level {\n  map lv\n  spawn Peek()\n  wait 3\n  goto Away\n}\n\
         scene Away {\n  make()\n  loop { yield }\n}\nstart Level\n",
    );
    match r {
        Err(LowerError::Unsupported { what, .. }) => eprintln!("refused: {what}"),
        Err(e) => panic!("not refused by name: {e}"),
        Ok(p) => {
            let groups: Vec<_> = p.groups.iter().map(|g| (g.kind, g.slots.clone())).collect();
            panic!("lowered; groups {groups:?}");
        }
    }
}

/// Two levels, each showing its own `ram` map of one tileset, both calling
/// one proc with their own map: each read is of the showing scene's map.
/// The ruling (Errata 23's correction) counts a read through a map value
/// as a read of every shown `ram` map of its tileset, so this is refused;
/// the probe records that the refusal fires on a program that is fine.
#[test]
#[ignore = "suspected (by ruling): rv129 F3, over-refusal of a proc called from two levels with each one's own map"]
fn rv129_a_proc_called_from_two_levels_with_each_ones_map_lowers() {
    lower(
        "proc peek(m: map, x: i16) {\n  seen = props_at(m, x, 0).solid\n}\n\
         scene Level {\n  map lv\n  peek(lv, 1)\n  wait 3\n  goto Away\n}\n\
         scene Away {\n  map lw\n  loop {\n    peek(lw, 1)\n    yield\n  }\n}\nstart Level\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
}
