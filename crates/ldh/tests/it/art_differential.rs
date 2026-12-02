//! ldh-art against gbcli (leaf DTSe8g): the pure converter must give the
//! art gbcli's `assets` op gives, ldh-assets' shade and padding rewrites
//! included, for every image the examples and fixtures hold. gbcli is the
//! oracle (07 ▸ Portability): a difference is the converter's bug.
//!
//! Three levels. The smoke (Pong, one gbcli session) stays warm; the
//! sweeps are `prerelease_`: every game under `examples/` and `fixtures/`
//! as a whole (its plan: frame sizes, padding, palettes, pins), and every
//! PNG on its own in each cut it could be (tileset, background, sheet,
//! sheet with frames), where gbcli's refusal must be the converter's too.
//! They need gbcli (`LDH_GBCLI`, else a sibling checkout's debug build);
//! without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{
    AssetManifest, GbcPalette, ManifestFont, ManifestImage, NamedPalette, ObjectSize, Rgb555,
};
use ldh_art::ArtError;
use ldh_assets::{AssetError, Pad, Plan, PlannedImage, PlannedPalette};
use ldh_interp::Art;
use ldh_ir::ast::PaletteColor;

use crate::rv102_probes::gbcli;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh working folder for gbcli's conversion of `case`.
fn scratch(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("art-differential")
        .join(case);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `art` without what the interpreter never reads: the preview gbcli
/// draws and the source path it echoes (a font's too).
fn normalized(mut art: Art) -> Art {
    for image in art.images.values_mut() {
        image.asset.preview.clear();
        image.asset.source.clear();
    }
    for font in art.fonts.values_mut() {
        font.source.clear();
    }
    art
}

/// The plan of the game at `path`: a folder, or one file with its folder
/// as the root, as `ldh run` reads it.
fn game_plan(path: &Path) -> Plan {
    let shown = path.display().to_string();
    let game = ldh::game::load(&shown, None).expect("the game loads");
    let checked = ldh::game::check(&shown, &game).expect("the game checks");
    let typed = checked.runnable().expect("an accepted program");
    let root = ldh::shot::root(&shown);
    ldh_assets::plan(typed, &std::path::absolute(&root).unwrap())
}

/// Asserts the two converters' art is equal, image by image, naming the
/// first difference.
fn assert_same(case: &str, gbcli_art: Art, pure: Art) {
    let (a, b) = (normalized(gbcli_art), normalized(pure));
    assert_eq!(
        a.images.keys().collect::<Vec<_>>(),
        b.images.keys().collect::<Vec<_>>(),
        "{case}: the images converted"
    );
    for (name, want) in &a.images {
        let got = &b.images[name];
        assert_eq!(want.asset, got.asset, "{case}: `{name}`'s account");
        assert_eq!(want.data, got.data, "{case}: `{name}`'s tile data");
    }
    assert_eq!(
        a.fonts.keys().collect::<Vec<_>>(),
        b.fonts.keys().collect::<Vec<_>>(),
        "{case}: the fonts converted"
    );
    for (name, want) in &a.fonts {
        assert_eq!(want, &b.fonts[name], "{case}: font `{name}`");
    }
    assert_eq!(a.palettes, b.palettes, "{case}: the palette bytes");
    assert_eq!(a.shades, b.shades, "{case}: the shade answer");
}

/// What the pure converter must say of `plan` where gbcli converted it:
/// the same art, or, for pixel text, a refusal naming the file.
fn compare(case: &str, binary: &Path, plan: &Plan) -> Compared {
    let work = scratch(&format!("{case}-gbcli"));
    let oracle = ldh_assets::convert(binary, plan, &work);
    let pure = ldh_assets::convert_pure(plan);
    match (oracle, pure) {
        (Ok(a), Ok(b)) => {
            assert_same(case, a, b);
            Compared::Same
        }
        (Err(_), Err(_)) => Compared::BothRefuse,
        (Ok(_), Err(AssetError::Art(e @ ArtError::Unsupported { .. }))) => Compared::Unsupported(e),
        (Ok(_), Err(e)) => panic!("{case}: gbcli converts it and ldh-art refuses it: {e:?}"),
        (Err(e), Ok(_)) => panic!("{case}: ldh-art converts what gbcli refuses ({e:?})"),
    }
}

#[derive(Debug)]
enum Compared {
    Same,
    BothRefuse,
    Unsupported(ArtError),
}

#[test]
fn pong_converts_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let plan = game_plan(&repo().join("examples/pong"));
    assert_eq!(plan.images.len(), 2, "Pong's two sheets");
    assert!(matches!(compare("pong", &binary, &plan), Compared::Same));
}

/// A 16x16 pixel text image: `legend` lines, then the grid of `blank` with
/// each `(x, y, symbol)` of `dots` set (`.` is clear).
fn text_image(legend: &str, blank: char, dots: &[(usize, usize, char)]) -> String {
    let mut grid = vec![vec![blank; 16]; 16];
    for &(x, y, c) in dots {
        grid[y][x] = c;
    }
    let rows: Vec<String> = grid.iter().map(|r| r.iter().collect()).collect();
    format!(
        "format gbcli-pixels 1\nsize 16 16\ncolor . clear\n{legend}\nrows 0 0\n{}\n",
        rows.join("\n")
    )
}

/// A plan of one image `image` read from `file` (and `dmg`), under a
/// palette `p` that pixel text may name.
fn text_plan(image: &str, file: &Path, dmg: Option<&Path>, pad: Option<Pad>) -> Plan {
    let mut plan = one_image(file, image.into(), "hero", pad);
    plan.manifest.images[0].dmg =
        dmg.map(|d| std::path::absolute(d).unwrap().display().to_string());
    let gray = |g: u8| Rgb555::from_rgb888(g, g, g);
    plan.manifest.palettes.palettes.push(NamedPalette {
        name: "p".into(),
        colors: GbcPalette([
            gray(255),
            Rgb555::from_rgb888(0xFF, 0xEE, 0xCC),
            Rgb555::from_rgb888(0xAA, 0x44, 0x11),
            gray(0),
        ]),
    });
    plan.palettes.push(PlannedPalette {
        name: "p".into(),
        colors: [
            PaletteColor::Gray(0),
            PaletteColor::Rgb([0xFF, 0xEE, 0xCC]),
            PaletteColor::Rgb([0xAA, 0x44, 0x11]),
            PaletteColor::Gray(3),
        ],
    });
    plan
}

/// Pixel text and `dmg` override sheets, one gbcli session each: art the
/// examples do not hold (no example declares a `dmg` sheet), so the
/// override rules are held to gbcli here, and a refusal must be the same.
#[test]
fn pixel_text_and_dmg_overrides_convert_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("dmg-sheets");
    let write = |name: &str, text: String| {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    };
    // Color art: red (a palette's entry) and blue; the DMG version draws
    // black and dark gray in the same places.
    let color = write(
        "hero.pixels",
        text_image(
            "color r p 2\ncolor b #2030c0",
            '.',
            &[(0, 0, 'r'), (9, 0, 'b'), (3, 9, 'r')],
        ),
    );
    let over = write(
        "hero.dmg.pixels",
        text_image(
            "color k #000000\ncolor d #303030",
            '.',
            &[(0, 0, 'k'), (9, 0, 'd'), (3, 9, 'k')],
        ),
    );
    let shifted = write(
        "shifted.dmg.pixels",
        text_image(
            "color k #000000",
            '.',
            &[(1, 0, 'k'), (9, 0, 'k'), (3, 9, 'k')],
        ),
    );
    // The same art as an opaque background, which has no clear to leave.
    let color_bg = write(
        "bg.pixels",
        text_image(
            "color w #ffffff\ncolor r p 2\ncolor b #2030c0",
            'w',
            &[(0, 0, 'r'), (9, 0, 'b'), (3, 9, 'r')],
        ),
    );
    let over_bg = write(
        "bg.dmg.pixels",
        text_image(
            "color w #ffffff\ncolor k #000000\ncolor d #303030",
            'w',
            &[(0, 0, 'k'), (9, 0, 'd'), (3, 9, 'k')],
        ),
    );
    let derived = text_plan("bg/hero.png", &color_bg, None, None);
    let overridden = text_plan("sprites/hero.16x16.png", &color, Some(&over), None);
    let pad = Pad {
        width: 16,
        height: 8,
        padded: 16,
    };
    // Padding goes through gbcli's `pixels` op, which knows no palettes, so
    // the padded sheets name only hex colors.
    let plain = write(
        "plain.pixels",
        text_image(
            "color r #aa4411\ncolor b #2030c0",
            '.',
            &[(0, 0, 'r'), (9, 0, 'b'), (3, 9, 'r')],
        ),
    );
    let padded = text_plan("sprites/hero.16x16.png", &plain, Some(&over), Some(pad));
    // A padded sheet that names a palette entry: ldh-assets' gbcli path
    // cannot pad it (finding, reported; not changed here), ldh-art can.
    let padded_palette = text_plan("sprites/hero.16x16.png", &color, Some(&over), Some(pad));
    let background = text_plan("bg/hero.png", &color_bg, Some(&over_bg), None);
    // A sheet's clear pixels in a background are refused.
    let clear_background = text_plan("bg/hero.png", &color, Some(&over), None);
    // A sheet and its override clear in different places: gbcli refuses.
    let mismatched = text_plan("sprites/hero.16x16.png", &color, Some(&shifted), None);
    let refused = ldh_assets::convert(&binary, &padded_palette, &scratch("dmg-padded-palette"));
    assert!(
        matches!(&refused, Err(AssetError::Gbcli(_))),
        "gbcli's padding reads no palette: {refused:?}"
    );
    assert!(
        ldh_assets::convert_pure(&padded_palette).is_ok(),
        "ldh-art reads it"
    );
    for (case, plan, want) in [
        ("derived", &derived, true),
        ("overridden", &overridden, true),
        ("padded", &padded, true),
        ("background", &background, true),
        ("clear-background", &clear_background, false),
        ("mismatched", &mismatched, false),
    ] {
        let got = compare(&format!("dmg-{case}"), &binary, plan);
        match (got, want) {
            (Compared::Same, true) | (Compared::BothRefuse, false) => {}
            (got, _) => panic!("{case}: {got:?}"),
        }
    }
}

/// A plan of one font, `text` written to a file named `stem.yaff` in a
/// folder of its own, beside a tile image when `with_image` says.
fn font_plan(case: &str, stem: &str, text: &[u8]) -> Plan {
    let dir = scratch(&format!("{case}-files"));
    let file = dir.join(format!("{stem}.yaff"));
    fs::write(&file, text).unwrap();
    let mut plan = Plan::default();
    plan.manifest.fonts.push(ManifestFont {
        font: format!("fonts/{stem}.yaff"),
        file: file.display().to_string(),
    });
    plan.fonts.push(stem.replace('-', "_"));
    plan
}

fn glyph(key: &str, rows: &[&str]) -> String {
    let body: Vec<String> = rows.iter().map(|r| format!("    {r}")).collect();
    format!("{key}:\n{}\n\n", body.join("\n"))
}

const EIGHT: [&str; 8] = ["@......@"; 8];
const THREE: [&str; 8] = ["@@@....."; 8];

/// A font of mixed widths, named and code-point keys, and a label from a
/// stem with `-` and `_`: the smoke for fonts, one gbcli session.
#[test]
fn a_font_converts_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let three: Vec<&str> = THREE.iter().map(|r| &r[..3]).collect();
    let text = [
        glyph("'b'", &EIGHT),
        glyph("u+0061", &three),
        glyph("\"heart\"", &EIGHT),
        glyph("'\u{3042}'", &EIGHT),
    ]
    .concat();
    let plan = font_plan("font-smoke", "big-type_two", text.as_bytes());
    assert!(matches!(
        compare("font-smoke", &binary, &plan),
        Compared::Same
    ));
}

/// Fonts that gbcli refuses and fonts at its edges, one session each: the
/// converter refuses what gbcli refuses and converts what it converts.
#[test]
#[ignore = "pre-release: a gbcli session for each font shape"]
fn prerelease_font_edge_cases_convert_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let many: String = (0x100..0x100 + 300)
        .map(|c| glyph(&format!("u+{c:04x}"), &EIGHT))
        .collect();
    let cases: Vec<(&str, Vec<u8>, bool)> = vec![
        ("no-glyphs", Vec::new(), true),
        ("only-a-comment", b"# nothing here\n".to_vec(), true),
        ("past-254-glyphs", many.into_bytes(), true),
        ("not-utf8", vec![0xFF, 0xFE, b'\n'], false),
        (
            "short-row",
            glyph("'a'", &["@@@", "@@"]).into_bytes(),
            false,
        ),
        (
            "nine-wide",
            glyph("'a'", &["@@@@@@@@@"; 8]).into_bytes(),
            false,
        ),
        (
            "seven-tall",
            glyph("'a'", &["@@@@@@@@"; 7]).into_bytes(),
            false,
        ),
        (
            "repeated-key",
            [glyph("'a'", &EIGHT), glyph("'a'", &EIGHT)]
                .concat()
                .into_bytes(),
            false,
        ),
        ("bad-key", glyph("Q?", &EIGHT).into_bytes(), false),
    ];
    for (case, text, converts) in cases {
        let plan = font_plan(&format!("font-{case}"), "main", &text);
        match compare(&format!("font-{case}"), &binary, &plan) {
            Compared::Same => assert!(converts, "{case}: converted where a refusal was expected"),
            Compared::BothRefuse => assert!(!converts, "{case}: both refuse a font that reads"),
            Compared::Unsupported(e) => panic!("{case}: the pure converter refuses: {e}"),
        }
    }
}

/// Every game under examples/ and fixtures/: a folder, or a loose program
/// of fixtures/programs, with the art it names.
fn games() -> Vec<PathBuf> {
    let mut games = Vec::new();
    for e in fs::read_dir(repo().join("examples")).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            games.push(path);
        }
    }
    // The frozen music app, and the two loose programs of
    // fixtures/programs that draw its sprites and tiles.
    games.push(repo().join("fixtures/band"));
    games.push(repo().join("fixtures/programs/pong.ldh"));
    games.push(repo().join("fixtures/programs/plat.ldh"));
    games.sort();
    games
}

#[test]
#[ignore = "pre-release: every example and fixture game through gbcli, one session each"]
fn prerelease_every_game_converts_as_gbcli_does() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let mut same = Vec::new();
    for path in games() {
        let case = path.file_stem().unwrap().to_string_lossy().into_owned();
        let plan = game_plan(&path);
        if plan.is_empty() {
            continue;
        }
        match compare(&case, &binary, &plan) {
            Compared::Same => same.push(case),
            Compared::BothRefuse => panic!("{case}: gbcli refuses a game that builds"),
            Compared::Unsupported(e) => panic!("{case}: the pure converter refuses: {e}"),
        }
    }
    eprintln!("same as gbcli: {same:?}");
    // Every game with art converts the same and none is refused: PNG, pixel
    // text, `dmg` sheets and fonts alike.
    for want in [
        "pong",
        "platformer",
        "scroller",
        "sokoban",
        "rpg",
        "haiku-platformer",
        "haiku-rogue",
        "haiku-shmup",
        "paint",
        "racer",
        "rogue",
        "shmup",
        "band",
        "adventure",
    ] {
        assert!(
            same.iter().any(|c| c == want),
            "{want} not converted: {same:?}"
        );
    }
}

/// Every PNG under examples/ and fixtures/.
fn pngs() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|x| x == "png") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&repo().join("examples"), &mut out);
    walk(&repo().join("fixtures"), &mut out);
    // The generated shot PNGs are not art.
    out.retain(|p| {
        p.components()
            .any(|c| c.as_os_str() == "assets" || c.as_os_str() == "art")
    });
    out.sort();
    out
}

/// A one-image plan: `file` as manifest image `image`, padded as `pad`.
fn one_image(file: &Path, image: String, stem: &str, pad: Option<Pad>) -> Plan {
    Plan {
        manifest: AssetManifest {
            images: vec![ManifestImage {
                image,
                file: std::path::absolute(file).unwrap().display().to_string(),
                dmg: None,
                resident: true,
            }],
            objects: Some(ObjectSize::Tall),
            ..AssetManifest::default()
        },
        images: vec![PlannedImage {
            name: "img".into(),
            stem: stem.into(),
            pad,
        }],
        fonts: Vec::new(),
        palettes: Vec::new(),
        songs: Vec::new(),
    }
}

#[test]
#[ignore = "pre-release: every PNG in each cut it could be, a gbcli session each"]
fn prerelease_every_png_converts_as_gbcli_does_in_every_cut() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let files = pngs();
    assert!(files.len() >= 30, "PNG assets found: {}", files.len());
    let (mut same, mut refused) = (0, 0);
    for file in &files {
        let stem = file.file_stem().unwrap().to_string_lossy().into_owned();
        let (w, h) = {
            let bytes = fs::read(file).unwrap();
            let r = ldh_art::png::decode(&bytes).unwrap();
            (r.width, r.height)
        };
        let mut cuts = vec![
            format!("tiles/{stem}.png"),
            format!("bg/{stem}.png"),
            format!("sprites/{stem}.png"),
        ];
        for (fw, fh) in [
            (8, 16),
            (16, 16),
            (16, 32),
            (24, 16),
            (32, 16),
            (48, 16),
            (96, 16),
        ] {
            if w % fw == 0 && h % fh == 0 {
                cuts.push(format!("sprites/{stem}.{fw}x{fh}.png"));
            }
        }
        // Frames of 8 padded to 16, as ldh pads a 16x24 or 8x8 sheet.
        let mut cases: Vec<(String, Option<Pad>)> = cuts.into_iter().map(|c| (c, None)).collect();
        if h % 8 == 0 && w % 8 == 0 {
            cases.push((
                format!("sprites/{stem}.8x16.png"),
                Some(Pad {
                    width: 8,
                    height: 8,
                    padded: 16,
                }),
            ));
        }
        for (image, pad) in cases {
            let case = format!("{stem}:{image}");
            let plan = one_image(file, image, &stem, pad);
            match compare(&format!("{stem}-{}", same + refused), &binary, &plan) {
                Compared::Same => same += 1,
                Compared::BothRefuse => refused += 1,
                Compared::Unsupported(e) => panic!("{case}: a PNG ldh-art does not read: {e}"),
            }
        }
    }
    assert!(same >= 60, "cuts that converted: {same}");
    assert!(refused >= 20, "cuts both refused: {refused}");
    eprintln!("every PNG: {same} cuts equal, {refused} refused by both");
}

/// The shot gbcli's art draws: Pong after 30 ticks, as `ldh run --shot`
/// writes it, and the same frame from the pure converter's art.
#[test]
#[ignore = "pre-release: Pong's shot through the ldh binary and gbcli"]
fn prerelease_pong_shot_is_byte_identical_with_the_pure_converter() {
    let Some(binary) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let pong = repo().join("examples/pong");
    let out = scratch("pong-shot").join("gbcli.png");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "run",
            &pong.display().to_string(),
            "--logic-ticks",
            "30",
            "--shot",
        ])
        .arg(&out)
        .env("LDH_GBCLI", &binary)
        .output()
        .expect("the ldh binary runs");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let shown = pong.display().to_string();
    let game = ldh::game::load(&shown, None).unwrap();
    let checked = ldh::game::check(&shown, &game).unwrap();
    let art = ldh::shot::art_pure(&shown, &checked).expect("the pure converter's art");
    let input = ldh_ir::Input {
        ticks: 30,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let session = ldh_interp::play(&checked, &Default::default(), &input, &mut |_| {
        ldh_interp::Control::Go
    })
    .expect("the run starts");
    let frame = session.interp.expect("it ran").frame(&art);
    let png = ldh_assets::png::encode(frame.width, frame.height, &frame.shades);
    assert_eq!(fs::read(&out).unwrap(), png, "the two shots' bytes");
}
