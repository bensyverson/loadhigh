//! Review rv242's probe of the plan's palette stand-in (160f764e sends a
//! name gbcli refuses under it).
//!
//! F4: `stand_in` (crates/ldh-assets/src/plan.rs) takes the first of
//! `palette`, `palette2`, … that no palette is sent by, but gbcli refuses
//! two names of one label, not only one name twice: a palette `palette_` is
//! `PalettePalette`, as the stand-in `palette` is. `palette Bg` (warned,
//! W-PALETTE-NAME-BUILTIN, and sent under the stand-in) beside `palette
//! palette_` checks with exit 0, and `ldh build` on Pong with both added
//! stops: "the palette `palette` in the manifest's palettes and the palette
//! `palette_` in the manifest's palettes would both define `PalettePalette`
//! in the program" (exit 4).

use std::collections::BTreeMap;
use std::path::Path;

/// gbcli's label for a named palette (crates/build/src/images/emit/gbc.rs
/// ▸ palette_names): `Palette`, then each word between `_`s capitalized.
fn gbcli_label(name: &str) -> String {
    let words: String = name
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase())
                .into_iter()
                .chain(c)
                .collect::<String>()
        })
        .collect();
    format!("Palette{words}")
}

#[test]
#[ignore = "red probe: rv242 F4"]
fn f4_a_stand_in_never_shares_a_label_with_a_sent_palette() {
    let src = "game G { target: dmg, edition: 1 }\n\
               palette Bg (white, lightgray, darkgray, black)\n\
               palette palette_ (white, lightgray, darkgray, black)\n\
               scene Play {\n  bg.pal = Bg\n  wait 1\n}\nstart Play\n";
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    let program = checked.runnable().expect("accepted, with a warning");
    let plan = ldh_assets::plan(program, Path::new("game"));
    let mut labels: BTreeMap<String, String> = BTreeMap::new();
    for p in &plan.manifest.palettes.palettes {
        if let Some(first) = labels.insert(gbcli_label(&p.name), p.name.clone()) {
            panic!(
                "{first} and {} are both {} to gbcli",
                p.name,
                gbcli_label(&p.name)
            );
        }
    }
}
