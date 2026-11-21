//! Leaf zfeQSz (patterns.md Errata 402): every kernel's HRAM words fit
//! HRAM's 127 bytes at once. The music app's kernels took 122 of them and
//! the scroller's 123, so a program reaching both sets failed at link
//! (`Unable to place … (HRAM section)`): this one's took 188 by the sum
//! of its emitted HRAM sections. The kernels whose words no hot path leans
//! on keep them in WRAM, placed by the lowering (ldh-ir lir::Kernel), and
//! its measuring build's `.map` says 123.
//!
//! The program is the scroller (maps, a `cut` with its fade, the camera,
//! streaming, the points, the HUD and a `u16` hole, sprites, sound
//! effects, multiplication) with a band beside its HUD (raster.asm), and
//! the music app's words besides: a voice, a saved var, division and
//! four-byte arithmetic, a fixed-point hole, a stored text said (the text
//! waits and the stored text) and an `emit` in an `allow tear` scene. The
//! build needs gbcli: without one it says so and passes.

use std::fs;
use std::path::{Path, PathBuf};

use crate::rv102_probes::gbcli;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Replaces `from` with `to` once, asserting the scroller still holds it.
fn swap(src: &str, from: &str, to: &str) -> String {
    assert!(src.contains(from), "the scroller no longer holds {from:?}");
    src.replacen(from, to, 1)
}

/// The scroller reaching every kernel that keeps words of its own.
fn every_kernel() -> String {
    let src = fs::read_to_string(repo().join("examples/scroller/scroller.ldh")).unwrap();
    let src = swap(
        &src,
        "game Scroller { target: dmg, edition: 1 }\n",
        "game Scroller { target: dmg, edition: 1, sram: 8192 }\nuse std.sound\n\
         var best: u8 = 1 saved\nvar q: u16 = 1000\nvar w: u32 = 70000\nvar f: fx = 1.5\n\
         var n: u8 = 3\nlet NAMES: text[2] = [\"AB\", \"CD\"]\nevent ping\n",
    );
    let src = swap(&src, "  hud top 1\n", "  hud top 1\n  raster sky\n");
    let src = swap(
        &src,
        "text \"♥{lives}  ●{coins}\" at (0, 0) on fixed",
        "text \"♥{lives} ●{coins} {f:.1}{NAMES[n % 2]}\" at (0, 0) on fixed",
    );
    let src = swap(
        &src,
        "scene Play {",
        "raster sky scroll.x {\n  lines 0..24: line & 3\n}\n\nscene Play {",
    );
    swap(
        &src,
        "scene GameOver {\n",
        "scene GameOver {\n  voices all\n  every frame {\n    \
         q = q / (n as u16)\n    w = w * (n as u32) / (q as u32)\n    f = f * f\n    \
         n +%= 1\n    sound.pulse(.one, sound.Tone(), sound.pitch(36))\n    allow tear { emit ping }\n  }\n  \
         on ping { best +%= 1 }\n  messages rows 4 at row 14\n  await say NAMES[n % 2]\n  save(0)\n",
    )
}

/// Its measuring build links: the banked layout `ldh build` measures a
/// game past 32 KB with, which links every kernel's words and banks.asm's
/// besides, the build that showed HRAM's overflow. (Its placed build does
/// not fit: ROM0 cannot hold every kernel's code beside the scroller's
/// walks, a limit of ROM0's, not HRAM's.)
#[test]
fn a_program_using_every_kernel_at_once_links() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let work = repo().join("target/tmp/ldh-hram-kernels");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();
    std::os::unix::fs::symlink(repo().join("examples/scroller/assets"), work.join("assets"))
        .unwrap();
    let file = work.join("kernels.ldh");
    fs::write(&file, every_kernel()).unwrap();
    let path = file.to_str().unwrap();
    let g = ldh::game::load(path, None).expect("loads");
    let checked = ldh::game::check(path, &g).expect("checks");
    let passes = ldh_opt::Passes::all();
    let (lir, _) = ldh::build::lower_and_emit(&bin, path, &checked, &passes).expect("emits");
    let measuring = ldh_gb::emit_measuring(&lir).expect("measuring assembly");
    let rom = work.join("measure/kernels.gb");
    let made = ldh_gbcli::build_asm(&bin, &work.join("measure"), &measuring.asm, &rom);
    assert!(made.is_ok(), "{made:?}");
    // Each kernel that keeps words is linked: a routine of its, or a word,
    // is in the `.sym`.
    let sym = fs::read_to_string(rom.with_extension("sym")).unwrap();
    let has = |label: &str| sym.lines().any(|l| l.ends_with(&format!(" {label}")));
    for label in [
        "TextFixed",
        "TextU16",
        "Mul32",
        "Div32",
        "CutBetween",
        "MapPropsAt",
        "TextShowTop",
        "TwStart",
        "HudShow",
        "FadeStep",
        "SaveSlot",
        "FarRead",
        "DivU16",
        "StreamColumn",
        "PointsAdvance",
        "QTickBegin",
        "hSndLatch",
        "hRasterNX",
        "hCurBank",
        "hMapX",
        "hDivN",
        "hMulA",
        "hM32T",
        "hM32H",
        "hEmitTear",
    ] {
        assert!(has(label), "{label} is not linked");
    }
}
