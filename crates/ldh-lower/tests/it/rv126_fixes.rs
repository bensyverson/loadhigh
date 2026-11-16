//! Leaf b4Y4JK, review rv126's fixes as the lowering sees them: a `ram`
//! map reached from a scene that does not show it refused by name (F1), a
//! layer-less `text` following the running scene's default (F2), a
//! `settile` past the hardware map (F3) and its `allow tear` (F5), a map
//! value left out of the trace (F6), a spawn's vector argument at its
//! field's leaves, and the scenes a K1 routine runs in its callers'.

use ldh_ir::LayoutItem;
use ldh_ir::lir::{self, Cond, Op, Operand, Term};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }
tiles tt (empty, wall)
tileprops tt { solid: [wall] }
map lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"
##
##
\"\"\"
var seen: bool = false
";

fn refused(body: &str, why: &str) {
    let text = format!("{HEAD}{body}");
    match lower_text("p", &text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

fn lowers(body: &str) -> lir::Program {
    lower_text("p", &format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("{e}"))
}

/// Every op of the program's scripts and routines.
fn ops(p: &lir::Program) -> Vec<&Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .collect()
}

fn text_addresses(p: &lir::Program) -> Vec<u16> {
    ops(p)
        .into_iter()
        .filter_map(|op| match op {
            Op::Text { address, .. } => Some(*address),
            _ => None,
        })
        .collect()
}

const AWAY: &str = "scene Level {\n  map lv\n  wait 3\n  goto Away\n}\n";

#[test]
fn a_ram_map_read_from_a_kind_held_where_it_is_not_shown_is_refused() {
    refused(
        &format!(
            "actor Peek 8x8 {{\n  every frame {{ seen = props_at(lv, 0, 0).solid }}\n}}\n\
             {AWAY}scene Away {{\n  spawn Peek()\n  loop {{ yield }}\n}}\nstart Level\n"
        ),
        "a `props_at` of `ram` map `lv` from code that can run in scene `Away`",
    );
}

#[test]
fn a_ram_map_read_in_a_routine_called_from_another_scene_is_refused() {
    refused(
        &format!(
            "proc peek(x: i16) {{\n  seen = tile_at(lv, x, 0) == tt.wall\n}}\n\
             {AWAY}scene Away {{\n  loop {{\n    peek(1)\n    yield\n  }}\n}}\nstart Level\n"
        ),
        "a `tile_at` of `ram` map `lv` from code that can run in scene `Away`",
    );
}

#[test]
fn a_ram_map_read_through_a_map_value_from_another_scene_is_refused() {
    refused(
        &format!(
            "proc peek(m: map) {{\n  seen = props_at(m, 0, 0).solid\n}}\n\
             {AWAY}scene Away {{\n  loop {{\n    peek(lv)\n    yield\n  }}\n}}\nstart Level\n"
        ),
        "of `ram` map `lv` (through a map value that can name it) from code that can run in scene `Away`",
    );
}

#[test]
fn a_settile_from_a_scene_that_does_not_show_the_map_is_refused() {
    refused(
        &format!(
            "{AWAY}scene Away {{\n  settile(lv, 1, 1, tt.empty)\n  loop {{ yield }}\n}}\nstart Level\n"
        ),
        "a `settile` of `ram` map `lv` from code that can run in scene `Away`",
    );
}

/// The reads the ruling keeps: a kind and a routine (through a map value)
/// that run only in the showing scene, and a `ram` map no scene shows,
/// which has no shadow and is read from ROM.
#[test]
fn ram_map_reads_only_where_the_map_is_shown_lower() {
    lowers(
        "proc peek(m: map, x: i16) {\n  seen = props_at(m, x, 0).solid\n}\n\
         actor Peek 8x8 {\n  every frame { peek(lv, 1) }\n}\n\
         scene Level {\n  map lv\n  spawn Peek()\n  settile(lv, 0, 0, tt.empty)\n  wait 3\n  goto Away\n}\n\
         scene Away {\n  loop { yield }\n}\nstart Level\n",
    );
    lowers(
        "scene Level {\n  wait 3\n  goto Away\n}\n\
         scene Away {\n  loop {\n    seen = props_at(lv, 0, 0).solid\n    yield\n  }\n}\nstart Level\n",
    );
}

/// A kind's layer-less `text` in a scene with a `hud` and one without: a
/// test of the scene byte, then the window's cell or the background's.
#[test]
fn a_kinds_default_layer_text_follows_the_running_scene() {
    let p = lowers(
        "actor Sign 8x8 {\n  every frame { text \"HI\" at (1, 1) }\n}\n\
         scene Level {\n  hud top 2\n  spawn Sign()\n  wait 30\n  goto Away\n}\n\
         scene Away {\n  spawn Sign()\n  loop { yield }\n}\nstart Level\n",
    );
    let mut at = text_addresses(&p);
    at.sort_unstable();
    assert_eq!(at, vec![0x9821, 0x9C21]);
    // Level (walk-order scene 0) shows the `hud`, so the test that the
    // scene byte is 0 leads to the window's map, and its other way to the
    // background's.
    let scene = p.memory.symbol("wScene").expect("wScene").address;
    let sign = p
        .scripts
        .iter()
        .find(|s| s.name == "Sign.every frame")
        .expect("Sign.every frame");
    let (then, otherwise) = sign
        .blocks
        .iter()
        .find_map(|b| match &b.term {
            Term::If {
                cond:
                    Cond::Compare {
                        a: Operand::Abs { address, .. },
                        b: Operand::Imm { value: 0, .. },
                        ..
                    },
                then,
                otherwise,
            } if *address == scene => Some((*then, *otherwise)),
            _ => None,
        })
        .expect("a test of the scene byte");
    assert_eq!(first_text(sign, then), Some(0x9C21), "Level's way");
    assert_eq!(first_text(sign, otherwise), Some(0x9821), "Away's way");
}

/// The address of the first `Text` from block `b` on, through `Goto`s.
fn first_text(s: &lir::Script, mut b: usize) -> Option<u16> {
    for _ in 0..s.blocks.len() {
        let block = &s.blocks[b];
        if let Some(a) = block.ops.iter().find_map(|op| match op {
            Op::Text { address, .. } => Some(*address),
            _ => None,
        }) {
            return Some(a);
        }
        match block.term {
            Term::Goto(next) => b = next,
            _ => return None,
        }
    }
    None
}

/// A routine's scenes are its callers': a proc's layer-less `text` called
/// only from a `hud` scene goes to the window's map, though walk-order
/// scene 0 has none (before, a routine took scene 0's default).
#[test]
fn a_routines_default_layer_is_its_callers_scenes() {
    let p = lowers(
        "proc show(n: u8) {\n  text \"HI {n}\" at (1, 0)\n}\n\
         scene Level {\n  wait 3\n  goto Hud\n}\n\
         scene Hud {\n  hud top 1\n  show(3)\n  loop { yield }\n}\nstart Level\n",
    );
    assert_eq!(text_addresses(&p), vec![0x9C01]);
}

#[test]
fn a_settile_at_a_constant_cell_past_the_hardware_map_is_refused() {
    let wide = "#".repeat(40);
    let head = format!(
        "game W {{ target: dmg, edition: 1 }}\ntiles tt (empty, wall)\ntileprops tt {{ solid: [wall] }}\n\
         map lv cell 8 ram legend {{ '.': empty, '#': wall }} \"\"\"\n{wide}\n{wide}\n\"\"\"\n"
    );
    for (cell, ok) in [("32, 0", false), ("31, 1", true)] {
        let text = format!(
            "{head}scene S {{\n  map lv\n  settile(lv, {cell}, tt.empty)\n  loop {{ yield }}\n}}\nstart S\n"
        );
        match lower_text("w", &text) {
            Err(LowerError::Unsupported { what, .. }) if !ok => {
                assert!(what.contains("past the hardware's tile map"), "{what}")
            }
            Ok(_) if ok => {}
            other => panic!("{cell}: {other:?}"),
        }
    }
}

#[test]
fn a_settile_in_an_allow_tear_scene_opts_its_group_in() {
    for (tear, want) in [(" allow tear", true), ("", false)] {
        let p = lowers(&format!(
            "scene Level{tear} {{\n  map lv\n  settile(lv, 0, 0, tt.empty)\n  loop {{ yield }}\n}}\nstart Level\n"
        ));
        let got: Vec<bool> = ops(&p)
            .into_iter()
            .filter_map(|op| match op {
                Op::SetTile { allow_tear, .. } => Some(*allow_tear),
                _ => None,
            })
            .collect();
        assert_eq!(got, vec![want], "{tear}");
    }
}

/// A map value has no raw form in the trace (ldh-interp trace.rs ▸
/// flatten), so the layout leaves it out; the `var` keeps its byte and its
/// start value.
#[test]
fn a_map_var_is_left_out_of_the_layout() {
    let p = lowers("var cur: map = lv\nscene S {\n  map lv\n  loop { yield }\n}\nstart S\n");
    assert!(p.vars.iter().any(|v| v.name == "cur" && !v.traced));
    let layout = ldh_lower::layout_map(&p);
    let paths: Vec<&str> = layout
        .items
        .iter()
        .filter_map(|i| match i {
            LayoutItem::Field { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    assert!(paths.contains(&"vars.seen"), "{paths:?}");
    assert!(!paths.contains(&"vars.cur"), "{paths:?}");
}

/// A vector field other than `pos` is two leaves side by side (a `vel2`'s
/// two `fx`, two bytes apart), not `pos`'s three bytes apart.
#[test]
fn a_spawns_vector_argument_lands_on_its_fields_leaves() {
    let p = lowers(
        "actor W 8x8 {\n  vel: vel2 = (0, 0)\n}\n\
         scene S {\n  spawn W(pos: (8, 16), vel: (1, -2))\n  loop { yield }\n}\nstart S\n",
    );
    let args = ops(&p)
        .into_iter()
        .find_map(|op| match op {
            Op::Spawn { args, .. } => Some(args.iter().map(|(o, _)| *o).collect::<Vec<_>>()),
            _ => None,
        })
        .expect("a spawn");
    let vel = p.kinds[0]
        .fields
        .iter()
        .find(|f| f.name == "vel.x")
        .expect("vel.x")
        .offset;
    assert_eq!(args.len(), 4);
    assert_eq!(args[1] - args[0], 3, "pos.y is 3 past pos.x");
    assert_eq!(&args[2..], &[vel, vel + 2]);
}

/// `kill` in a K1 callee is refused as itself, not as another actor's.
#[test]
fn a_kill_in_a_proc_is_named_as_itself() {
    let text = format!(
        "{HEAD}proc die(n: u8) {{\n  kill\n}}\nactor A 8x8 {{\n  every frame {{ die(1) }}\n}}\n\
         scene S {{\n  spawn A()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    match lower_text("p", &text) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("`kill` in a proc or fn"), "{what}");
            assert!(!what.contains("another actor"), "{what}");
        }
        other => panic!("{other:?}"),
    }
}
