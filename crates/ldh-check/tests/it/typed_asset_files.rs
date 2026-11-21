//! The typed AST carries what the asset pipeline and `blit` read from an
//! asset's declaration (rulings ▸ Eighty-eighth round 7 (a)(b) and 14,
//! questions 520 and 541; design part 12 ▸ The typed AST 7): the file a
//! declaration names as written, a sprite's declared size and its target
//! sheets (`dmg "file"`), a picture's size in tiles, a font's width, and
//! each `animtiles` declaration's tileset, frame lists (each list's first
//! frame its base) and rate. ldh-assets reads these alone, never the parse.

use ldh_ir::ast::{AnimTiles, AssetData, AssetDecl, FontWidth, Size, TargetSheet};

use super::core_elab_stmts::{refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want:?} in:\n{t}");
}

/// The accepted program's typed asset named `name`.
#[track_caller]
fn asset(src: &str, name: &str) -> AssetDecl {
    let files = [ldh_syntax::check("t.ldh", src)];
    assert!(files[0].errors().is_empty(), "{:?}", files[0].errors());
    let checked = ldh_check::check(&files);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let typed = checked.runnable().expect("a typed AST");
    typed
        .assets
        .iter()
        .find(|a| a.name == name)
        .cloned()
        .unwrap_or_else(|| panic!("no asset {name}"))
}

const SPRITE: &str = "sprite hero 16x24 from \"art/hero.png\" dmg \"art/hero.dmg.png\" (idle, run) {\n  go: [idle, run] every 4\n}\n";

#[test]
fn a_sprite_carries_its_file_size_and_target_sheets() {
    let a = asset(SPRITE, "hero");
    assert_eq!(a.path.as_deref(), Some("art/hero.png"));
    let AssetData::Sprite {
        anims,
        size,
        sheets,
    } = &a.data
    else {
        panic!("{:?}", a.data);
    };
    assert_eq!(anims.len(), 1);
    assert_eq!(
        *size,
        Size {
            width: 16,
            height: 24
        }
    );
    assert_eq!(
        sheets,
        &[TargetSheet {
            target: "dmg".into(),
            path: "art/hero.dmg.png".into(),
        }]
    );
}

#[test]
fn a_sprite_without_a_file_or_animations_still_carries_its_size() {
    let a = asset("sprite shot 8x8 (fly)\n", "shot");
    assert_eq!(a.path, None);
    assert_eq!(
        a.data,
        AssetData::Sprite {
            anims: Vec::new(),
            size: Size {
                width: 8,
                height: 8
            },
            sheets: Vec::new(),
        }
    );
}

#[test]
fn a_sprite_part_names_its_own_sheet_not_the_sprites_file() {
    let a = asset(
        "sprite lead 16x16 (rest) part hat (bare, wide) part face from \"faces.png\" (calm, wild)\n",
        "lead",
    );
    assert_eq!(a.path, None);
}

#[test]
fn a_sprites_size_and_sheets_are_printed() {
    let t = typed(SPRITE);
    has(&t, "sprite hero from \"art/hero.png\" frames idle, run");
    has(&t, "\n    size 16x24\n");
    has(&t, "\n    sheet dmg from \"art/hero.dmg.png\"\n");
}

#[test]
fn a_picture_carries_its_file_and_its_size_in_tiles() {
    let a = asset(
        "picture title 160x144 from \"assets/bg/title.png\"\n",
        "title",
    );
    assert_eq!(a.path.as_deref(), Some("assets/bg/title.png"));
    assert_eq!(
        a.data,
        AssetData::Picture {
            tiles: Size {
                width: 20,
                height: 18
            }
        }
    );
    has(
        &typed("picture slime 48x16 from \"s.png\"\n"),
        "picture slime from \"s.png\"\n    size 6x2 tiles\n",
    );
}

/// Refused as D-ASSET-SIZE (question 573 (a)), so no longer a gap: the
/// program is not typed, and nothing is a defect.
#[test]
fn a_picture_of_no_whole_tiles_is_refused_not_a_gap() {
    let d = refused("picture odd 12x8 from \"o.png\"\n");
    assert!(d.contains("D-ASSET-SIZE"), "{d}");
}

#[test]
fn a_font_carries_its_file_and_width() {
    let a = asset("font main fixed from \"assets/fonts/main.yaff\"\n", "main");
    assert_eq!(a.path.as_deref(), Some("assets/fonts/main.yaff"));
    assert_eq!(
        a.data,
        AssetData::Font {
            width: FontWidth::Fixed
        }
    );
    let v = asset("font talk variable\n", "talk");
    assert_eq!(v.path, None);
    assert_eq!(
        v.data,
        AssetData::Font {
            width: FontWidth::Variable
        }
    );
    has(&typed("font main fixed\n"), "font main\n    width fixed\n");
}

const ANIMTILES: &str = "tiles ts from \"t.png\" (empty, water, water2, lip, lip2, body, body2)
animtiles waves (water, water2) every 16
animtiles fall (lip, lip2) (body, body2) every 4
";

#[test]
fn an_animtiles_carries_its_tileset_frame_lists_and_rate() {
    let a = asset(ANIMTILES, "fall");
    assert_eq!(a.path, None);
    let ts = {
        let files = [ldh_syntax::check("t.ldh", ANIMTILES)];
        let checked = ldh_check::check(&files);
        let typed = checked.runnable().expect("a typed AST");
        typed.assets.iter().position(|a| a.name == "ts").unwrap()
    };
    let AssetData::AnimTiles(AnimTiles {
        tileset,
        lists,
        every,
    }) = &a.data
    else {
        panic!("{:?}", a.data);
    };
    assert_eq!(tileset.index(), ts);
    assert_eq!(lists, &[vec![3, 4], vec![5, 6]]);
    assert_eq!(*every, 4);
}

#[test]
fn an_animtiles_leaves_its_tilesets_data_and_file_alone() {
    let ts = asset(ANIMTILES, "ts");
    assert_eq!(ts.path.as_deref(), Some("t.png"));
    assert_eq!(ts.data, AssetData::None);
}

#[test]
fn an_animtiles_is_printed_with_its_lists_and_rate() {
    let t = typed(ANIMTILES);
    has(
        &t,
        "\n    animtiles of ts every 4: (lip, lip2) (body, body2)\n",
    );
    has(&t, "\n    animtiles of ts every 16: (water, water2)\n");
}

/// Leaf JyB5G2: a palette's four colors, each a gray (its shade, 0 to 3,
/// under every rule, 04 ▸ The background's palette) or a hex color
/// (`#rgb` is `#rrggbb`), which ldh-assets sends gbcli for each palette's
/// BGP byte (09 ▸ Palettes).
#[test]
fn a_palette_carries_its_four_colors() {
    use ldh_ir::ast::PaletteColor::{Gray, Rgb};
    let src = "palette inverted (black, darkgray, lightgray, white)\npalette red (white, #fca, #a54b0c, #000)\n";
    let a = asset(src, "inverted");
    assert_eq!(
        a.data,
        AssetData::Palette {
            colors: [Gray(3), Gray(2), Gray(1), Gray(0)]
        }
    );
    let a = asset(src, "red");
    assert_eq!(
        a.data,
        AssetData::Palette {
            colors: [
                Gray(0),
                Rgb([0xff, 0xcc, 0xaa]),
                Rgb([0xa5, 0x4b, 0x0c]),
                Rgb([0, 0, 0])
            ]
        }
    );
}

/// A palette of other than four colors, or a color of 4 or 5 hex digits
/// (the lexer's COLOR takes 3 to 6), says nothing the typed AST can
/// carry: it is left without data, never guessed. The checker refuses
/// both (D-PALETTE-COLORS; this test ran on a program it accepted, before
/// the refusal), so the refused tree is what is read here.
#[test]
fn a_palette_of_other_than_four_colors_has_no_data() {
    // `lightgray` last, not a second `white`: a repeat is one color in
    // RGB555, which W-PALETTE-COLORS-MERGE reports beside these refusals.
    let src = "palette two (white, black)\npalette odd (#1234, white, black, lightgray)\n";
    let files = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&files);
    let codes: Vec<_> = checked.diagnostics.iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["D-PALETTE-COLORS", "D-PALETTE-COLORS"]);
    assert!(!checked.typed.runnable());
    for name in ["two", "odd"] {
        let a = checked.typed.assets.iter().find(|a| a.name == name);
        assert_eq!(a.map(|a| &a.data), Some(&AssetData::None), "{name}");
    }
}

#[test]
fn a_palette_is_printed_with_its_colors() {
    let t =
        typed("palette red (white, #fca, darkgray, black)\nscene S { loop { yield } }\nstart S\n");
    has(&t, "\n    colors white, #ffccaa, darkgray, black\n");
}
