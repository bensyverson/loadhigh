//! `blit` of a picture handle held in a place (03 ▸ Asset handles; leaf
//! 93KHGh): a picture value is its index among the program's pictures, as a
//! map value is its handle among the maps, so a `blit` whose picture is a
//! table cell indexed at run time draws the row's picture (`BlitPicture::
//! Computed`), and every declared picture is placed for a handle that could
//! name it.

use ldh_ir::lir::{BlitPicture, Op, PictureArt, Program};

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\npicture a 16x8 from \"a.png\"\npicture b 16x8 from \"b.png\"\n";

/// Every blit of `p`, its scripts' and its routines'.
fn blits(p: &Program) -> Vec<BlitPicture> {
    p.scripts
        .iter()
        .map(|s| &s.blocks)
        .chain(p.routines.iter().map(|r| &r.blocks))
        .flat_map(|bs| bs.iter())
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Blit { picture, .. } => Some(picture.clone()),
            _ => None,
        })
        .collect()
}

/// The art of each 16x8 picture: two tiles of their own, both cells given.
fn art() -> Vec<PictureArt> {
    ["a", "b"]
        .into_iter()
        .enumerate()
        .map(|(i, name)| PictureArt {
            name: name.to_owned(),
            tiles: vec![0x10 * i as u8; 32],
            cells: vec![Some(0), Some(1)],
        })
        .collect()
}

fn lower_with_pictures(src: &str) -> Program {
    let parses = vec![ldh_syntax::check("p.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "does not check: {:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| &d.message)
            .collect::<Vec<_>>()
    );
    ldh_lower::lower_with_pictures(&checked, &[], &[], &art()).expect("lowers")
}

#[test]
fn a_blit_of_a_picture_in_a_table_cell_is_computed() {
    let src = format!(
        "{HEAD}record Art {{ art: picture }}\ntable arts: Art (art) {{\n  a\n  b\n}}\nvar k: u8 = 0\n\
         scene S {{\n  k = 1\n  blit(arts[k].art, 0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lower_text("p", &src).expect("lowers");
    assert_eq!(blits(&p).len(), 1, "one blit");
    assert!(
        matches!(&blits(&p)[0], BlitPicture::Computed(_)),
        "a handle held in a place is computed at run time"
    );
}

/// A picture value is its index among the program's pictures, in
/// declaration order: `b` starts its place at 1.
#[test]
fn a_picture_held_in_a_var_is_its_index_among_the_pictures() {
    let src = format!(
        "{HEAD}var art: picture = b\nscene S {{\n  blit(art, 0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lower_text("p", &src).expect("lowers");
    let field = p.vars.iter().find(|f| f.name == "art").expect("the var");
    assert_eq!(field.start, 1, "`b` is the second picture");
    assert!(
        matches!(&blits(&p)[0], BlitPicture::Computed(_)),
        "a var's value is read at run time"
    );
}

/// Every picture's art is placed when a handle could name any of them,
/// since the drawing code picks the picture at run time.
#[test]
fn a_computed_picture_places_every_picture() {
    let src = format!(
        "{HEAD}var art: picture = b\nscene S {{\n  blit(art, 0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lower_with_pictures(&src);
    let named: Vec<(&str, usize, u16)> = p
        .pictures
        .iter()
        .map(|x| (x.name.as_str(), x.tiles.len(), x.first_tile))
        .collect();
    assert_eq!(named, vec![("a", 32, 1), ("b", 32, 3)]);
}

/// The near miss: a picture named at the blit stays a compile-time index,
/// and a picture no blit names keeps no tiles.
#[test]
fn a_named_picture_stays_fixed_and_unused_pictures_keep_no_tiles() {
    let src = format!("{HEAD}scene S {{\n  blit(a, 0, 0)\n  loop {{ yield }}\n}}\nstart S\n");
    let p = lower_with_pictures(&src);
    assert_eq!(blits(&p), vec![BlitPicture::Fixed(0)]);
    let wanted: Vec<(&str, usize)> = p
        .pictures
        .iter()
        .map(|x| (x.name.as_str(), x.tiles.len()))
        .collect();
    assert_eq!(wanted, vec![("a", 32), ("b", 0)]);
}

/// The RPG's own site (leaf 93KHGh): `blit(foe_kinds[f.kind].art, …)`,
/// a picture in a table row named by a `foe_kinds.Row` field. Every
/// picture the table can name is placed.
#[test]
fn the_rpgs_foe_kinds_blit_lowers() {
    let src = format!(
        "{HEAD}record FoeKind {{ name: text, hp: u8, art: picture }}
table foe_kinds: FoeKind (name, hp, art) {{
  SLIME: \"SLIME\" 12 a
  BAT: \"BAT\" 9 b
}}
record Foe {{ name: text, kind: foe_kinds.Row, hp: u8 }}
var foes: Foe[3]
scene Battle {{
  for (i, f) in foes {{
    if f.hp > 0 {{ blit(foe_kinds[f.kind].art, 1 + (i as u8) * 6, 2) }}
  }}
  loop {{ yield }}
}}
start Battle
"
    );
    let p = lower_with_pictures(&src);
    assert_eq!(blits(&p).len(), 1, "one blit");
    assert!(
        matches!(&blits(&p)[0], BlitPicture::Computed(_)),
        "the row's picture is a handle read at run time"
    );
    let placed: Vec<(&str, usize)> = p
        .pictures
        .iter()
        .map(|x| (x.name.as_str(), x.tiles.len()))
        .collect();
    assert_eq!(placed, vec![("a", 32), ("b", 32)]);
}
