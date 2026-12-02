//! A plan made a converter's request from the bytes of the files it names,
//! read by the host (a native one from disk, a browser's from uploads).

use std::collections::BTreeMap;

use gbcli_protocol::{
    AssetManifest, GbcPalette, ManifestFont, ManifestImage, NamedPalette, ObjectSize, Rgb555,
    ShadePin,
};
use ldh_art::{FramePad, PaletteEntry};
use ldh_ir::ast::PaletteColor;
use ldh_plan::{
    Pad, Plan, PlannedImage, PlannedPalette, PlannedSong, RequestError, SongFile, request,
};

fn image(name: &str, file: &str, dmg: Option<&str>) -> (PlannedImage, ManifestImage) {
    (
        PlannedImage {
            name: name.into(),
            stem: format!("{name}_stem"),
            pad: None,
        },
        ManifestImage {
            image: format!("sprites/{name}_stem.16x16.png"),
            file: file.into(),
            dmg: dmg.map(str::to_owned),
            resident: false,
        },
    )
}

/// A plan of the images given.
fn plan_of(images: Vec<(PlannedImage, ManifestImage)>) -> Plan {
    let (planned, entries) = images.into_iter().unzip();
    Plan {
        manifest: AssetManifest {
            images: entries,
            objects: Some(ObjectSize::Tall),
            ..AssetManifest::default()
        },
        images: planned,
        fonts: Vec::new(),
        palettes: Vec::new(),
        songs: Vec::new(),
    }
}

/// A host's files: bytes by path.
fn files(list: &[(&str, &[u8])]) -> impl Fn(&str) -> Result<Vec<u8>, String> {
    let map: BTreeMap<String, Vec<u8>> = list
        .iter()
        .map(|(p, b)| ((*p).to_owned(), b.to_vec()))
        .collect();
    move |path| map.get(path).cloned().ok_or_else(|| "not uploaded".into())
}

#[test]
fn each_image_carries_its_bytes_and_how_it_was_declared() {
    let (mut hero, entry) = image("hero", "/g/hero.png", None);
    hero.pad = Some(Pad {
        width: 16,
        height: 8,
        padded: 16,
    });
    let plan = plan_of(vec![(hero, entry), image("tiles", "/g/tiles.png", None)]);
    let r = request(
        &plan,
        files(&[("/g/hero.png", b"H"), ("/g/tiles.png", b"T")]),
    )
    .unwrap();
    assert_eq!(r.images.len(), 2);
    let hero = &r.images[0];
    assert_eq!(
        (hero.name.as_str(), hero.stem.as_str()),
        ("hero", "hero_stem")
    );
    assert_eq!(hero.image, "sprites/hero_stem.16x16.png");
    assert_eq!(
        (hero.file.as_str(), hero.bytes.as_slice()),
        ("/g/hero.png", &b"H"[..])
    );
    assert!(!hero.resident);
    assert_eq!(
        hero.pad,
        Some(FramePad {
            width: 16,
            height: 8,
            padded: 16
        })
    );
    assert_eq!(r.images[1].bytes, b"T");
    assert_eq!(r.objects, ObjectSize::Tall);
}

#[test]
fn a_dmg_override_is_read_with_its_sheet() {
    let plan = plan_of(vec![image("hero", "/g/hero.png", Some("/g/hero.dmg.png"))]);
    let r = request(
        &plan,
        files(&[("/g/hero.png", b"C"), ("/g/hero.dmg.png", b"D")]),
    )
    .unwrap();
    let over = r.images[0].dmg.as_ref().expect("the override");
    assert_eq!(
        (over.file.as_str(), over.bytes.as_slice()),
        ("/g/hero.dmg.png", &b"D"[..])
    );
}

#[test]
fn a_file_the_host_cannot_read_is_named() {
    let plan = plan_of(vec![image("hero", "/g/hero.png", Some("/g/hero.dmg.png"))]);
    let e = request(&plan, files(&[("/g/hero.png", b"C")])).unwrap_err();
    assert_eq!(
        e,
        RequestError::Unread {
            file: "/g/hero.dmg.png".into(),
            why: "not uploaded".into()
        }
    );
    let e = request(&plan, files(&[])).unwrap_err();
    assert!(
        matches!(e, RequestError::Unread { ref file, .. } if file == "/g/hero.png"),
        "{e:?}"
    );
}

#[test]
fn a_font_is_read_with_its_bytes_beside_the_images() {
    let mut plan = plan_of(vec![image("hero", "/g/hero.png", None)]);
    plan.fonts.push("big".into());
    plan.manifest.fonts.push(ManifestFont {
        font: "fonts/big.yaff".into(),
        file: "/g/big.yaff".into(),
    });
    let r = request(
        &plan,
        files(&[("/g/hero.png", b"H"), ("/g/big.yaff", b"F")]),
    )
    .unwrap();
    assert_eq!(r.fonts.len(), 1);
    let font = &r.fonts[0];
    assert_eq!(font.name, "big", "the declaration's name");
    assert_eq!(font.font, "fonts/big.yaff");
    assert_eq!(
        (font.file.as_str(), font.bytes.as_slice()),
        ("/g/big.yaff", &b"F"[..])
    );
    let e = request(&plan, files(&[("/g/hero.png", b"H")])).unwrap_err();
    assert!(
        matches!(e, RequestError::Unread { ref file, .. } if file == "/g/big.yaff"),
        "{e:?}"
    );
}

#[test]
fn palettes_and_pins_go_with_their_declarations() {
    let mut plan = plan_of(Vec::new());
    let wire = NamedPalette {
        name: "red".into(),
        colors: GbcPalette([Rgb555::from_rgb888(255, 255, 255); 4]),
    };
    plan.manifest.palettes.palettes.push(wire.clone());
    plan.palettes.push(PlannedPalette {
        name: "Red Palette".into(),
        colors: [
            PaletteColor::Gray(0),
            PaletteColor::Rgb([0xFF, 0xAA, 0xCC]),
            PaletteColor::Gray(2),
            PaletteColor::Gray(3),
        ],
    });
    plan.manifest.palettes.pins.push(ShadePin {
        color: Rgb555::from_rgb888(0xFF, 0xAA, 0xCC),
        shade: 1,
    });
    let r = request(&plan, files(&[])).unwrap();
    assert_eq!(r.palettes.len(), 1);
    assert_eq!(r.palettes[0].name, "Red Palette", "the declaration's name");
    assert_eq!(r.palettes[0].wire, wire, "the wire's copy");
    assert_eq!(
        r.palettes[0].entries,
        [
            PaletteEntry::Gray(0),
            PaletteEntry::Rgb([0xFF, 0xAA, 0xCC]),
            PaletteEntry::Gray(2),
            PaletteEntry::Gray(3)
        ]
    );
    assert_eq!(r.pins, plan.manifest.palettes.pins);
}

fn named_song(name: &str, file: &str) -> PlannedSong {
    PlannedSong {
        name: name.into(),
        file: SongFile::Named(file.into()),
    }
}

fn conventional_song(name: &str) -> PlannedSong {
    PlannedSong {
        name: name.into(),
        file: SongFile::Conventional([
            format!("/g/assets/song/{name}.uge"),
            format!("/g/assets/song/{name}.song"),
        ]),
    }
}

#[test]
fn songs_are_read_in_declaration_order_by_from_or_by_convention() {
    let mut plan = plan_of(Vec::new());
    plan.songs = vec![
        conventional_song("zed"),
        named_song("amp", "/g/music/amp.txt"),
        conventional_song("mid"),
    ];
    let r = request(
        &plan,
        files(&[
            ("/g/assets/song/zed.song", b"Z"),
            ("/g/music/amp.txt", b"A"),
            ("/g/assets/song/mid.uge", b"M"),
        ]),
    )
    .unwrap();
    let got: Vec<_> = r
        .songs
        .iter()
        .map(|s| (s.name.as_str(), s.file.as_str(), s.bytes.as_slice()))
        .collect();
    assert_eq!(
        got,
        [
            ("zed", "/g/assets/song/zed.song", &b"Z"[..]),
            ("amp", "/g/music/amp.txt", &b"A"[..]),
            ("mid", "/g/assets/song/mid.uge", &b"M"[..]),
        ]
    );
}

#[test]
fn a_song_with_no_file_or_two_is_refused_by_name() {
    let mut plan = plan_of(Vec::new());
    plan.songs = vec![conventional_song("tune")];
    let e = request(&plan, files(&[])).unwrap_err();
    assert_eq!(
        e,
        RequestError::SongMissing {
            song: "tune".into(),
            file: "/g/assets/song/tune.uge".into()
        }
    );
    let e = request(
        &plan,
        files(&[
            ("/g/assets/song/tune.uge", b"U"),
            ("/g/assets/song/tune.song", b"S"),
        ]),
    )
    .unwrap_err();
    assert_eq!(
        e,
        RequestError::SongAmbiguous {
            song: "tune".into(),
            files: [
                "/g/assets/song/tune.uge".into(),
                "/g/assets/song/tune.song".into()
            ]
        }
    );
    plan.songs = vec![named_song("tune", "/g/music/tune.uge")];
    let e = request(&plan, files(&[])).unwrap_err();
    assert!(
        matches!(e, RequestError::Unread { ref file, .. } if file == "/g/music/tune.uge"),
        "{e:?}"
    );
}
