//! Leaf 16wyem: what `ldh help raster` and its recipes say about bands
//! holds. The topic's road recipe is an expression a reader types into a
//! band, so it must type-check; and the pages say which executor reads
//! `scroll_x_at`.

use std::fs;
use std::path::Path;

fn text(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("text").join(rel)).unwrap()
}

/// The `BOW[...]` expression of the topic's road recipe line.
fn bow_expression(topic: &str) -> String {
    let at = topic.find("BOW[").expect("the road recipe names BOW[");
    let rest = &topic[at..];
    rest[..=rest.find(']').expect("a closing bracket")].to_owned()
}

#[test]
fn the_road_recipes_band_expression_type_checks() {
    let expr = bow_expression(&text("topics/raster.md"));
    let src = format!(
        "game Road {{ target: dmg, edition: 1 }}\n\
         use std.bands\n\
         let BOW: u8[432] = [for i in 0..432: bands.bow_at(i % 144, 8) as! u8]\n\
         var pick: u8 = 0\n\
         raster road scroll.x {{\n  lines 0..144: {expr}\n}}\n\
         scene Race {{ raster road; wait press start; goto Race }}\n\
         start Race\n"
    );
    let parse = ldh_syntax::check("road.ldh", &src);
    assert!(parse.errors().is_empty(), "{expr}: {:?}", parse.errors());
    let parses = [parse];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{expr}: {errors:?}");
}

#[test]
fn no_page_says_the_rom_reads_scroll_x_at() {
    for rel in ["recipes/bands.md", "topics/tests.md", "topics/raster.md"] {
        let t = text(rel);
        let flat = t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            !flat.contains("on the interpreter and on the ROM"),
            "{rel} says the ROM reads scroll_x_at"
        );
    }
    let recipe = text("recipes/bands.md");
    assert!(
        recipe.contains("interpreter only"),
        "the recipe says which executor"
    );
    let run = recipe.lines().find(|l| l.starts_with("Run:")).unwrap();
    assert!(
        !run.contains("--on"),
        "the recipe's run line must not promise a ROM verdict: {run}"
    );
}
