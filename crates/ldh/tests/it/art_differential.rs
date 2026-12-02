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

use gbcli_protocol::{AssetManifest, ManifestImage, ObjectSize};
use ldh_art::ArtError;
use ldh_assets::{AssetError, Pad, Plan, PlannedImage};
use ldh_interp::Art;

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
/// draws and the source path it echoes.
fn normalized(mut art: Art) -> Art {
    for image in art.images.values_mut() {
        image.asset.preview.clear();
        image.asset.source.clear();
    }
    art
}

/// `plan` without its fonts, which the pure path refuses and the sweep
/// leaves out of both sides.
fn fontless(mut plan: Plan) -> Plan {
    plan.fonts.clear();
    plan.manifest.fonts.clear();
    plan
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
    let plan = fontless(game_plan(&repo().join("examples/pong")));
    assert_eq!(plan.images.len(), 2, "Pong's two sheets");
    assert!(matches!(compare("pong", &binary, &plan), Compared::Same));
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
    let mut unsupported = Vec::new();
    for path in games() {
        let case = path.file_stem().unwrap().to_string_lossy().into_owned();
        let plan = fontless(game_plan(&path));
        if plan.is_empty() {
            continue;
        }
        match compare(&case, &binary, &plan) {
            Compared::Same => same.push(case),
            Compared::BothRefuse => panic!("{case}: gbcli refuses a game that builds"),
            Compared::Unsupported(e) => unsupported.push(format!("{case}: {e}")),
        }
    }
    eprintln!("same as gbcli: {same:?}; pixel text, not read: {unsupported:?}");
    // Every game whose art is all PNG converts the same.
    for want in ["pong", "platformer", "scroller", "sokoban", "rpg"] {
        assert!(
            same.iter().any(|c| c == want),
            "{want} not converted: {same:?}"
        );
    }
    // The gap is pixel text (.pixels), which ldh-art does not read: the
    // games that draw any of their art in it are the converter's open
    // work (project/ ▸ the leaf's report).
    for u in &unsupported {
        assert!(u.contains("pixel text"), "an unexpected refusal: {u}");
    }
    let mut gap: Vec<&str> = unsupported
        .iter()
        .map(|u| u.split(':').next().unwrap())
        .collect();
    gap.sort();
    assert_eq!(
        gap,
        [
            "band",
            "haiku-platformer",
            "haiku-rogue",
            "haiku-shmup",
            "paint",
            "racer",
            "rogue",
            "shmup"
        ]
    );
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
