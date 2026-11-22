//! Review rv245's probes of 15783f45 (the song seam and hUGEDriver) and
//! 764f7427 (D-PALETTE-LABEL). They need gbcli (`LDH_GBCLI`, else a
//! sibling checkout's debug build); without one they say so and pass.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const TUNE: &str = include_str!("song/tune.song");

/// A game folder of its own under `rv245/NAME`, holding `files`.
fn game(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv245")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    for (path, text) in files {
        let p = d.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    d
}

fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

fn with_songs(decls: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{decls}var n: u8 = 0\n\
         scene S {{\n  loop {{\n    n +%= 1\n    yield\n  }}\n}}\nstart S\n"
    )
}

/// F1: gbcli's song source EXPORTs `<descriptor>_TIMER` and `_TMA` beside
/// the descriptor `song_NAME::` (gbcli crates/music/src/asm.rs ▸
/// rgbds_asm), so song `a` defines `song_a_TIMER`, which is song
/// `a_TIMER`'s descriptor. Both names check clean, and the build must
/// either link both songs or refuse one by name before assembling; a
/// link error from rgblink is neither. Fixed (leaf `RHib5L`): `ldh
/// check` refuses `a_TIMER` as D-SONG-SYMBOL.
#[test]
fn rv245_two_songs_whose_symbols_meet_build_or_are_refused_by_name() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = with_songs("song a\nsong a_TIMER\n");
    let d = game(
        "song-clash",
        &[
            ("g.ldh", &src),
            ("assets/song/a.song", TUNE),
            ("assets/song/a_TIMER.song", TUNE),
        ],
    );
    let (check, out) = ldh(&d, &bin, &["check", "g.ldh"]);
    if check != Some(0) {
        assert!(out.contains("a_TIMER"), "refused, but not by name:\n{out}");
        return;
    }
    let (code, out) = ldh(&d, &bin, &["build", "g.ldh"]);
    assert_eq!(
        code,
        Some(0),
        "`ldh check` passed, the build did not:\n{out}"
    );
}

/// The control for F1: two songs whose symbols do not meet build.
#[test]
fn rv245_two_songs_of_distinct_symbols_build() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = with_songs("song a\nsong b_TIMER\n");
    let d = game(
        "song-apart",
        &[
            ("g.ldh", &src),
            ("assets/song/a.song", TUNE),
            ("assets/song/b_TIMER.song", TUNE),
        ],
    );
    let (code, out) = ldh(&d, &bin, &["build", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}

/// What a song's `from` may name: a path above the game's folder, or an
/// absolute one, is read as given (as an image's `from` is, 09 Revision
/// 28: "resolved against the game's folder"). Pinned green as observed,
/// so a containment rule, if one is ruled, shows here.
#[test]
fn rv245_a_songs_from_outside_the_game_folder_is_read() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let outside = game("song-outside-file", &[("tune.song", TUNE)]);
    let abs = outside.join("tune.song").display().to_string();
    let src = with_songs(&format!(
        "song up from \"../song-outside-file/tune.song\"\nsong far from \"{abs}\"\n"
    ));
    let d = game("song-outside", &[("g.ldh", &src)]);
    let (code, out) = ldh(&d, &bin, &["build", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
}

const GRAYS: &str = "(white, lightgray, darkgray, black)";

/// F2, ruled (leaf `VrzSjS`, 08 D-PALETTE-LABEL ▸ Corrected 2026-11-22):
/// gbcli runs `palette_collision` only when the conversion has an image
/// (gbcli crates/build/src/images/pipeline.rs: `if sources.is_empty()`
/// returns before it), so palettes `x2` and `x_2` in a program with no
/// sprite, tiles or picture convert. `ldh check` refuses them anyway, on
/// purpose, so that adding a first sprite never breaks a program that
/// checked clean: this guards that ruling.
#[test]
fn rv245_palettes_of_one_label_are_refused_with_no_image_too() {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         palette x2 {GRAYS}\npalette x_2 {GRAYS}\n\
         scene S {{\n  bg.pal = x2\n  wait 1\n  bg.pal = x_2\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parses = vec![ldh_syntax::check("g.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let labels: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::PaletteLabel)
        .map(|d| d.message.clone())
        .collect();
    assert_eq!(
        labels,
        ["palette x_2 would define PaletteX2 for gbcli, as palette x2 does"]
    );
}

/// F2's evidence from gbcli itself: the plan of that program (the check
/// set aside) converts, while the same palettes beside a sprite sheet are
/// refused, as the rule's comments say.
#[test]
fn rv245_gbcli_takes_palettes_of_one_label_without_an_image_only() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game("palettes", &[]);
    let sheet = d.join("dot.png");
    std::fs::write(&sheet, ldh_assets::png::encode(8, 16, &[3u8; 128])).unwrap();
    let convert = |decls: &str, work: &str| {
        let src = format!(
            "game G {{ target: dmg, edition: 1 }}\n{decls}\
             palette x2 {GRAYS}\npalette x_2 {GRAYS}\n\
             scene S {{\n  bg.pal = x2\n  wait 1\n  bg.pal = x_2\n  loop {{ yield }}\n}}\nstart S\n"
        );
        let parses = vec![ldh_syntax::check("g.ldh", &src)];
        let mut checked = ldh_check::check(&parses);
        checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
        let plan = ldh_assets::plan(checked.runnable().expect("set aside"), &d);
        ldh_assets::convert(&bin, &plan, &d.join(work))
    };
    assert!(convert("", "none").is_ok(), "no image: gbcli takes them");
    let with = convert(
        &format!("sprite dot 8x16 from \"{}\"\n", sheet.display()),
        "sheet",
    );
    let err = with.expect_err("beside a sheet gbcli refuses them");
    assert!(format!("{err:?}").contains("PaletteX2"), "{err:?}");
}

/// Song text of `n` distinct patterns, four to an order row: each pattern
/// is 64 rows of 3 bytes in the source gbcli writes, so 120 of them are
/// more than one 16 KB bank holds.
pub(crate) fn big_song(n: usize) -> String {
    let notes = ["C-", "D-", "E-", "F-", "G-", "A-", "B-"];
    let mut s = String::from(
        "format gbcli-song 1\nname \"Big\"\nartist \"rv245\"\nticks_per_row 6\n\n\
         instrument square 1 \"Lead\"\n  envelope 12 down 3\n  duty 50%\n\norders\n",
    );
    for o in 0..n / 4 {
        let p = 4 * o;
        s.push_str(&format!("{o:02} P{p} P{} P{} P{}\n", p + 1, p + 2, p + 3));
    }
    s.push('\n');
    for p in 0..n {
        s.push_str(&format!(
            "pattern P{p}\n{:02} {}{} 01 ... ...\n\n",
            p % 64,
            notes[p % 7],
            3 + (p / 7) % 4
        ));
    }
    s
}

/// F5: a song too big for one bank stops the build as a backend gap
/// (`unsupported`, exit 5) whose remedy names "scripts, routines and
/// tables": the song's own section is named, but not the song, and no
/// remedy says to shorten it. A song file problem must be a named refusal
/// with a remedy (the brief's bar (2)). Fixed (leaf `954F04`): `song big:
/// its data takes …`, `build_failed`.
#[test]
fn rv245_a_song_past_one_bank_is_refused_naming_the_song() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = with_songs("song big\n");
    let song = big_song(120);
    let d = game(
        "song-big",
        &[("g.ldh", &src), ("assets/song/big.song", &song)],
    );
    let (code, out) = ldh(&d, &bin, &["build", "g.ldh"]);
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("song big"), "the song is not named:\n{out}");
    assert!(
        !out.contains("scripts, routines and tables"),
        "the remedy is the program's:\n{out}"
    );
}
