//! Review rv241's probes of commit 21e01b3b: the shade listing names a
//! palette's hex entry only when a `bg.pal` write puts that palette's byte
//! in the ROM (`shade_listing.rs ▸ palette_hexes`, `written_palettes`), so
//! a listed line is a pin that changes a byte and the pasted lines leave
//! the ROM as it was (the shade table ▸ 4).
//!
//! The module's claim is "the hex entries of the palettes some `Op::BgPal`
//! site names, scripts and routines alike"; rv236's probes cover a scene's
//! script, so these cover a `proc`'s body, which is a LIR *routine* and not
//! a script (a proc with a parameter is K1's, lowered once), and a
//! `bg.pal` write no code reaches (a proc nothing calls), which puts no
//! byte in the ROM. Each probe lowers the program itself and pins which
//! list holds the write, so a change to the inlining rule cannot leave the
//! probe passing over a shape it no longer has.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh_ir::lir::{Block, Program};

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv241")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The ldh binary, handed the gbcli this test found.
fn ldh(args: &[&str]) -> Output {
    let gbcli = gbcli().map(|p| p.display().to_string()).unwrap_or_default();
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("runs ldh")
}

/// A background of four bright colors, none of the four DMG grays: the
/// stretched rule, so the palette's hex entry is a guess the text lists.
fn bright() -> String {
    let mut rows = String::new();
    for y in 0..144 {
        for x in 0..160 {
            rows.push(
                "..112233"[((x / 8) + (y / 8)) % 8..][..1]
                    .chars()
                    .next()
                    .unwrap(),
            );
        }
        rows.push('\n');
    }
    format!(
        "format gbcli-pixels 1\nsize 160 144\ncolor . #eeeeee\ncolor 1 #dddddd\ncolor 2 #cccccc\ncolor 3 #bbbbbb\nrows 0 0\n{rows}"
    )
}

/// Write `src` as the game in `dir`, with `pixels` as its `pic.pixels`.
fn game(dir: &Path, name: &str, src: &str, pixels: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("pic.pixels"), pixels).unwrap();
    let path = dir.join(name);
    fs::write(&path, src).unwrap();
    path
}

/// `ldh build --passes none`: the LIR this build emits is the lowering's
/// own, which the premise assertions below read, so an inlined routine
/// cannot quietly turn the shape under test into a script's.
fn build(path: &Path, rom: &Path) -> String {
    let out = ldh(&[
        "build",
        &path.display().to_string(),
        "--out",
        &rom.display().to_string(),
        "--passes",
        "none",
    ]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

/// The `shade …` lines of a build's text, as lines to paste back.
fn listed(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.trim_start().starts_with("shade "))
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The `shades` rows of a `--json` build, each (color, shade).
fn json_rows(path: &Path, rom: &Path) -> Vec<(String, String)> {
    let out = ldh(&[
        "build",
        &path.display().to_string(),
        "--out",
        &rom.display().to_string(),
        "--json",
        "--passes",
        "none",
    ]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json");
    v["result"]["shades"]
        .as_array()
        .expect("shades")
        .iter()
        .map(|r| {
            (
                r["color"].as_str().expect("color").to_owned(),
                r["shade"].as_str().expect("shade").to_owned(),
            )
        })
        .collect()
}

/// The color `ldh build` prints for the palette's hex entry.
fn hexed_color() -> String {
    ldh_assets::color_hex(gbcli_protocol::Rgb555::from_rgb888(0xff, 0x88, 0x00))
}

/// A shade that is not `shade`, of the four a `shade` item names.
fn other_shade(shade: &str) -> &'static str {
    const GRAYS: [&str; 4] = ldh_ir::ast::GRAY_NAMES;
    GRAYS
        .iter()
        .copied()
        .find(|g| *g != shade)
        .expect("another shade")
}

/// The game: `palette hexed` of one hex entry, set with `bg.pal` inside
/// `flash`, a `proc` with a parameter (so it is no proc inlined in place,
/// but a K1 routine's own code), called by the scene when `called` is true.
fn source(called: bool, pins: &str) -> String {
    let call = if called { "  flash(1)\n" } else { "" };
    format!(
        "game G {{ target: dmg, edition: 1 }}
var n: u8 = 0
{pins}palette hexed (white, #ff8800, darkgray, black)
picture pic 160x144 from \"pic.pixels\"
proc flash(k: u8) {{
  bg.pal = hexed
  n +%= k
}}
scene S {{
{call}  wait 1
}}
start S
"
    )
}

fn bg_pal(blocks: &[Block]) -> bool {
    blocks
        .iter()
        .flat_map(|b| &b.ops)
        .any(|o| matches!(o, ldh_ir::lir::Op::BgPal(_)))
}

fn lowered(src: &str) -> Program {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{:?}",
        checked
            .diagnostics
            .iter()
            .map(|d| (d.code.name(), d.message.clone()))
            .collect::<Vec<_>>()
    );
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

/// A palette a `proc`'s `bg.pal` names has its byte in the ROM (ldh-gb's
/// `bg_pal::write` embeds it at the site, which is in the routine's code),
/// so its hex entry is a color a pin moves and the listing carries it —
/// with the byte's own shade, since pasting every listed line back leaves
/// the ROM byte-identical, and a different shade moves it.
#[test]
fn rv241_a_procs_palette_is_listed_with_the_shades_the_rom_draws() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("proc-listed");
    let src = source(true, "");
    // The premise: the write is a routine's op, and no script holds one.
    let p = lowered(&src);
    assert!(
        p.routines.iter().any(|r| bg_pal(&r.blocks)),
        "the write is in a routine: {:?}",
        p.routines.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    assert!(
        !p.scripts.iter().any(|s| bg_pal(&s.blocks)),
        "and no script holds it: {:?}",
        p.scripts.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let plain = game(&dir, "plain.ldh", &src, &bright());
    let text = build(&plain, &dir.join("plain.gb"));
    assert!(
        text.contains("shades chosen automatically"),
        "the art's stretch is a guess the text lists: {text}"
    );
    let rows = json_rows(&plain, &dir.join("plain-json.gb"));
    let shade = rows
        .iter()
        .find(|(c, _)| *c == hexed_color())
        .map(|(_, s)| s.clone())
        .unwrap_or_else(|| {
            panic!(
                "the proc's palette is carried in --json: {} missing from {rows:?}",
                hexed_color()
            )
        });
    let lines = listed(&text);
    assert!(
        lines.iter().any(|l| l.contains(&hexed_color())),
        "the text lists the proc's palette entry: {text}"
    );
    // Pasting every listed line back leaves the ROM as it was.
    let pin_lines: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let pinned = game(
        &dir,
        "pinned.ldh",
        &format!("{pin_lines}{}", source(true, "")),
        &bright(),
    );
    build(&pinned, &dir.join("pinned.gb"));
    assert_eq!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("pinned.gb")).unwrap(),
        "a listed line pasted back moves no ROM byte"
    );
    // And a shade that is not the listing's move the byte, so the row is
    // a color a pin can move and not a no-op.
    let control = game(
        &dir,
        "control.ldh",
        &source(
            true,
            &format!("shade {} {}\n", hexed_color(), other_shade(&shade)),
        ),
        &bright(),
    );
    build(&control, &dir.join("control.gb"));
    assert_ne!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("control.gb")).unwrap(),
        "a pin of {} to a shade other than {shade} moves the ROM",
        hexed_color()
    );
}

/// A `bg.pal` write in a `proc` no code calls is lowered nowhere, so the
/// palette's byte is in no ROM: a pin on its hex entry moves nothing, and
/// neither the text nor `--json` may carry it (review rv236 F1's rule,
/// arrived at from a `proc` rather than a scene).
#[test]
fn rv241_a_palette_no_reachable_write_names_is_not_listed() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("uncalled");
    let src = source(false, "");
    // The premise: no lowered code writes `bg.pal` at all.
    let p = lowered(&src);
    assert!(
        !p.routines.iter().any(|r| bg_pal(&r.blocks))
            && !p.scripts.iter().any(|s| bg_pal(&s.blocks)),
        "nothing lowers the write"
    );
    let plain = game(&dir, "plain.ldh", &src, &bright());
    let text = build(&plain, &dir.join("plain.gb"));
    let rows = json_rows(&plain, &dir.join("plain-json.gb"));
    let pin = format!("shade {} lightgray\n", hexed_color());
    let pinned = game(&dir, "pinned.ldh", &source(false, &pin), &bright());
    build(&pinned, &dir.join("pinned.gb"));
    assert_eq!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("pinned.gb")).unwrap(),
        "the unreached palette's pin moves no ROM byte"
    );
    assert!(
        !rows.iter().any(|(c, _)| *c == hexed_color())
            && !listed(&text).iter().any(|l| l.contains(&hexed_color())),
        "only a color a pin can move is carried: json {rows:?}, text {text}"
    );
}
