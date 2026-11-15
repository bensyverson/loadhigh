//! Review rv107 F4, copied from its probe as a red test (leaf znLvbi): an
//! `animtiles` whose frames span two tilesets is refused, so it never
//! reaches the plan as a tileset image.

use std::path::Path;

/// F4: an `animtiles` whose frames are kinds of two tilesets is
/// D-ANIMTILES-TILESET by 08, which no checker pass builds, so the program
/// is accepted; the elaborator (asset_forms.rs ▸ animtiles) then leaves the
/// declaration `AssetData::None` with no defect, and plan.rs, which tells an
/// `animtiles` from a tileset only by `AssetData::AnimTiles`, plans it as a
/// tileset image, `assets/tiles/falls.png`, a file no declaration names.
#[test]
fn f4_an_animtiles_across_tilesets_is_never_a_tileset_image() {
    let src = "game G { target: dmg, edition: 1 }
tiles forest (empty, fall1, fall2)
tiles cave (empty, lava1)
animtiles falls (fall1, fall2, lava1) every 8
scene S {
  wait 1
}
start S
";
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    if !checked.diagnostics.is_empty() {
        // Refused (D-ANIMTILES-TILESET built): nothing reaches the plan.
        return;
    }
    let typed = checked.runnable().expect("accepted, so a typed AST");
    let plan = ldh_assets::plan(typed, Path::new("game"));
    assert!(
        !plan.images.iter().any(|i| i.name == "falls"),
        "{:#?}",
        plan.manifest.images
    );
}
