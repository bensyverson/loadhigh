//! Background tile animation on the ROM (animtiles.asm; 04 §7 ▸
//! Background tile animation): `ANIMTILES`, each scene's set of
//! declarations as ROM data, the table of which set each scene runs, and
//! the scene start's note to the step. A program whose LIR has no
//! `anim_tiles` emits none of it, so its bytes are what they were.

use ldh_ir::lir::{AnimSource, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};

/// animtiles.asm, embedded after the write queue's layer.
pub(crate) const ANIMTILES: &str = include_str!("animtiles.asm");

/// Whether the program animates tiles.
pub(crate) fn any(p: &Program) -> bool {
    p.anim_tiles.is_some()
}

/// `ANIMTILES`, and `ANIM_BANKED` where a frame's pixels may be in a
/// switchable bank, before the hardware layer. A step goes through the
/// write queue, so a program with one and no queue is the lowering's bug.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir(
            "a tile animation with no write queue's layer".into(),
        ));
    }
    a.op("DEF ANIMTILES EQU 1");
    if a.bank.banked() {
        a.op("DEF ANIM_BANKED EQU 1");
    }
    Ok(())
}

/// A scene start (ldh-interp animtiles.rs ▸ scene_start): the scene's
/// number plus one pending, and the tick marked as one that started a
/// scene. Every register but DE dies.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    if !any(p) {
        return;
    }
    a.op(format!("ld a, {}", si + 1));
    a.op("ld [wAnimPend], a");
    a.op("ld a, 1");
    a.op("ld [wAnimFresh], a");
}

fn set_label(i: usize) -> String {
    format!("AnimSet{i}")
}

fn source(a: &Asm, s: &AnimSource) -> (String, String) {
    match s {
        AnimSource::Run { run, offset } => {
            let label = format!("TilesetTiles{run}");
            let bank = if a.bank.banked() {
                format!("BANK({label})")
            } else {
                "0".to_owned()
            };
            (format!("{label} + {offset}"), bank)
        }
        AnimSource::Blank => ("AnimBlank".to_owned(), "0".to_owned()),
    }
}

/// Each set's records and the table of each scene's set, in ROM0, and a
/// blank for a frame of art the host did not give.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    let Some(anim) = &p.anim_tiles else {
        return;
    };
    a.section(file, 1, "tile animation", "ROM0");
    a.label("AnimScenes");
    for set in &anim.scenes {
        match set {
            Some(i) => a.op(format!("dw {}", set_label(*i))),
            None => a.op("dw 0"),
        }
    }
    for (i, set) in anim.sets.iter().enumerate() {
        a.label(set_label(i));
        a.op(format!("db {}", set.decls.len()));
        for d in &set.decls {
            a.op(format!(
                "db {}, {}, {}, {}",
                d.every,
                d.first,
                d.frames(),
                d.bases.len()
            ));
            for b in &d.bases {
                // The bank of a base's frames: all of one run.
                let bank = b
                    .frames
                    .first()
                    .map_or_else(|| "0".to_owned(), |f| source(a, f).1);
                a.op(format!("dw {}", hex(b.dest)));
                a.op(format!("db {}, {bank}", b.bytes));
                let srcs: Vec<String> = b.frames.iter().map(|f| source(a, f).0).collect();
                a.op(format!("dw {}", srcs.join(", ")));
            }
        }
    }
    if anim
        .sets
        .iter()
        .flat_map(|s| &s.decls)
        .flat_map(|d| &d.bases)
        .flat_map(|b| &b.frames)
        .any(|f| matches!(f, AnimSource::Blank))
    {
        a.label("AnimBlank");
        for _ in 0..4 {
            a.op("ds 16, 0");
        }
    }
}
