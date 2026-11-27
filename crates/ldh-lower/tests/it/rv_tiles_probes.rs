//! Review probes (reviewer-tiles) for 9638e2c1 and d51f66f3: the sprite and
//! background id sharing past 128 object tiles, exactly at its boundary,
//! and under scoped tilesets.

use ldh_ir::lir::{self, ArtObject};
use ldh_lower::HostArt;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn stage(kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("k{k}")).collect();
    format!(
        "{GAME}sprite dot 8x16 (d)\ntiles ts ({})\n\
         map stage cell 8 legend {{ '.': k0, 'a': k{} }} \"\"\"\n.a\n\"\"\"\n\
         actor B 8x16 sprite dot {{\n  every frame {{ pos.x += 1 }}\n}}\n\
         scene S {{\n  map stage\n  spawn B(pos: (8, 16))\n  loop {{ yield }}\n}}\nstart S\n",
        names.join(", "),
        kinds - 1
    )
}

fn sheet(tiles: usize) -> lir::SheetArt {
    lir::SheetArt {
        name: "dot".into(),
        tiles: (0..tiles * 16).map(|i| i as u8).collect(),
        width: 8,
        height: 16,
        frames: vec![vec![ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }
}

fn lowered(text: &str, sheets: &[lir::SheetArt]) -> Result<lir::Program, ldh_lower::LowerError> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    ldh_lower::lower_with_host(
        &c,
        &HostArt {
            sheets,
            ..HostArt::default()
        },
    )
}

/// The background ends at id 127 (blank + 127 kinds): ids 128 and up are
/// free for 130 object tiles; one kind more and they are not.
#[test]
fn the_background_through_id_127_leaves_object_ids_128_up_free() {
    lowered(&stage(127), &[sheet(130)]).expect("blank + 127 kinds ends at id 127");
    let e = lowered(&stage(128), &[sheet(130)]).unwrap_err().to_string();
    assert!(e.contains("past the 128 the object block holds"), "{e}");
    // The edge on the object side: 128 object tiles never conflict.
    lowered(&stage(255), &[sheet(128)]).expect("128 object tiles beside 255 kinds");
    // 129 object tiles: object id 128 reads background id 128.
    let e = lowered(&stage(255), &[sheet(129)]).unwrap_err().to_string();
    assert!(e.contains("past the 128 the object block holds"), "{e}");
}

fn three_scoped(kinds: usize, extra: &str) -> String {
    let set = |n: &str| {
        let names: Vec<String> = (0..kinds).map(|k| format!("{n}_{k}")).collect();
        format!(
            "tiles {n} ({})\nmap m_{n} cell 8 legend {{ '.': {n}_0, 'x': {n}_{} }} \"\"\"\n.x\n\"\"\"\n",
            names.join(", "),
            kinds - 1
        )
    };
    format!(
        "{GAME}sprite dot 8x16 (d)\n{}{}{}{extra}\
         actor Q 8x16 sprite dot {{ }}\n\
         scene A {{\n  map m_ta\n  spawn Q(pos: (8, 16))\n  wait 3\n  goto B seamless fade 2\n}}\n\
         scene B {{\n  map m_tb\n  wait 3\n  goto C seamless fade 2\n}}\n\
         scene C {{\n  map m_tc\n  loop {{ yield }}\n}}\nstart A\n",
        set("ta"),
        set("tb"),
        set("tc")
    )
}

/// Scoped tilesets (width 201 here) beside sprite tiles: 128 object tiles
/// share nothing; more than 128 would read the streamed tiles.
#[test]
fn scoped_tilesets_beside_sprite_tiles() {
    let p = lowered(&three_scoped(200, ""), &[sheet(128)]).expect("128 object tiles");
    assert!(p.tile_scopes.is_some(), "scoped");
    let e = lowered(&three_scoped(200, ""), &[sheet(130)])
        .unwrap_err()
        .to_string();
    assert!(e.contains("past the 128 the object block holds"), "{e}");
    // A scoped width of 127 (three 60-kind sets would be resident; make
    // them total over 255 by 100-kind sets with a 5-kind fourth).
}
