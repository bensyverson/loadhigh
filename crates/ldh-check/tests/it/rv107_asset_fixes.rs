//! Review rv107's confirmed findings in the asset forms (leaf znLvbi),
//! copied from its probes as red tests: a font's width read from its width
//! word, never its name (F2, both readings), and an asset's file with its
//! escapes read (F6).

use ldh_ir::ast::{AssetData, AssetDecl, FontWidth};

use super::rv101_probes::all;

/// The accepted program `src` and its typed asset named `name`.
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

/// F2: a font named `fixed` declared `variable` is a variable font; the
/// elaborator's `has_word("fixed")` (asset_forms.rs ▸ font) reads the
/// font's own name, so the typed AST says `Fixed`, and ldh-assets plans a
/// fixed font's `.yaff` for it, while the checker's own reading
/// (effects/env.rs, `variable` among the item's words) calls it variable.
#[test]
fn f2_a_font_named_fixed_is_still_variable() {
    let a = asset("font fixed variable\n", "fixed");
    assert_eq!(
        a.data,
        AssetData::Font {
            width: FontWidth::Variable
        }
    );
}

/// F2b, the mirror: a font named `variable` declared `fixed` is a fixed
/// font, and its text does not wait, but effects/env.rs ▸ Env::of reads
/// `variable` among the item's words, its name included, so a proc
/// drawing in it is D-VARIABLE-FONT-NO-WAIT. The typed AST says `Fixed`.
#[test]
fn f2b_a_font_named_variable_declared_fixed_does_not_wait() {
    let a = asset("font variable fixed\n", "variable");
    assert_eq!(
        a.data,
        AssetData::Font {
            width: FontWidth::Fixed
        }
    );
    let src = "font variable fixed\nproc show() {\n  text \"a\" at (0, 0) font variable\n}\nscene S {\n  show()\n  wait 1\n}\nstart S\n";
    let got = all(src);
    assert!(
        !got.iter().any(|d| d.contains("D-VARIABLE-FONT-NO-WAIT")),
        "{got:#?}"
    );
}

/// F6: 02 ▸ Literals reads a string's escapes "in any string", and the
/// test statement `screen "…"` path has them read (stmt_forms.rs ▸
/// token_string, glyphs.rs ▸ decoded, whose doc calls it "an asset's
/// path"), but an asset's `from "…"` (program_facts.rs ▸ string_after) and
/// a sprite's `dmg "…"` sheet (asset_forms.rs ▸ unquote) keep them as
/// written, so `from "art\\hero.png"` names `art\\hero.png`, two
/// backslashes, in the typed AST that ldh-assets resolves.
#[test]
fn f6_an_assets_file_has_its_escapes_read() {
    let a = asset(
        "sprite s 8x8 from \"a\\u{41}.png\" dmg \"b\\\\c.png\" (idle)\n",
        "s",
    );
    let AssetData::Sprite { sheets, .. } = &a.data else {
        panic!("{:?}", a.data);
    };
    assert_eq!(
        (a.path.as_deref(), sheets[0].path.as_str()),
        (Some("aA.png"), "b\\c.png")
    );
}

/// F4: an `animtiles` whose frames are kinds of two tilesets is
/// D-ANIMTILES-TILESET (08), at the first frame the first frame's tileset
/// lacks, kept beside any other error; a frame no tileset declares is
/// D-UNKNOWN-NAME's alone.
#[test]
fn f4_an_animtiles_across_tilesets_is_refused() {
    let decls = "tiles forest (empty, fall1, fall2)\ntiles cave (empty, lava1)\n";
    let src = format!("{decls}animtiles falls (fall1, fall2, lava1) every 8\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:32 D-ANIMTILES-TILESET: animtiles falls (fall1, fall2, lava1): lava1 is a kind of tileset cave, and fall1 of tileset forest"
        ]
    );
    let beside = format!("{src}var x: u8 = true\n");
    let got = all(&beside);
    assert!(
        got.iter().any(|d| d.contains("D-ANIMTILES-TILESET")),
        "{got:?}"
    );
    assert!(got.len() >= 2, "{got:?}");
    // One tileset declares every frame, `empty` in both: clean.
    assert_eq!(
        all(&format!("{decls}animtiles a (empty, lava1) every 8\n")),
        Vec::<String>::new()
    );
    let unknown = all(&format!("{decls}animtiles b (fall1, nope) every 8\n"));
    assert!(
        unknown.iter().all(|d| !d.contains("D-ANIMTILES-TILESET")),
        "{unknown:?}"
    );
}
