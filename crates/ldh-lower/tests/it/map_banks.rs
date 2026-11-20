//! Leaf VwEHhF (question 753 (a)): a map's `bank NAME` option reaches LIR,
//! where the bank plan keeps the maps naming one bank together; a map with
//! none carries none.

use crate::support::lower_text;

const SRC: &str = r#"game P { target: dmg, edition: 1 }
tiles t (empty, coin)
map a cell 8 bank Levels legend { '.': empty, 'o': coin } """
o.
"""
map b cell 8 legend { '.': empty, 'o': coin } """
.o
"""
map c cell 8 ram bank Levels legend { '.': empty, 'o': coin } """
oo
"""
var k: t.Tile = t.empty
scene S {
  map c
  every frame {
    k = tile_at(a, 0, 0)
    k = tile_at(b, 0, 0)
    settile(c, 0, 0, t.empty)
  }
}
start S
"#;

#[test]
fn a_maps_bank_name_reaches_lir() {
    let p = lower_text("p", SRC).expect("lowers");
    let bank = |name: &str| {
        p.maps
            .iter()
            .find(|m| m.name == name)
            .unwrap_or_else(|| panic!("no map {name}"))
            .bank
            .clone()
    };
    assert_eq!(bank("a").as_deref(), Some("Levels"));
    assert_eq!(bank("b"), None);
    assert_eq!(bank("c").as_deref(), Some("Levels"));
}
