//! Canvases on the ROM (canvas.asm; 04 §7 ▸ Canvases): `CANVASES`, the
//! descriptors and per-scene lists canvas.asm reads, the built-ins' calls,
//! and the scene start's reset and marks, in a program whose LIR lists a
//! canvas. A program with none emits none of it, so its bytes are what
//! they were.

use ldh_ir::lir::{CanvasDraw, CanvasRead, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};

/// The canvas kernel's assembly.
pub(crate) const CANVAS: &str = include_str!("canvas.asm");

/// Whether the program has a canvas.
pub(crate) fn any(p: &Program) -> bool {
    !p.canvases.is_empty()
}

/// `CANVASES`, before the hardware layer. A canvas's tiles go through the
/// write queue, so a program with one and no queue is the lowering's bug.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir(
            "a canvas with no write queue's layer".into(),
        ));
    }
    a.op("DEF CANVASES EQU 1");
    Ok(())
}

/// A drawing built-in: its arguments into `wCvArgs`, the handle into A.
pub(crate) fn draw(a: &mut Asm, draw: CanvasDraw, canvas: &Operand, args: &[Operand]) {
    let routine = match draw {
        CanvasDraw::Plot => "CanvasPlot",
        CanvasDraw::Hline => "CanvasHline",
        CanvasDraw::Vline => "CanvasVline",
        CanvasDraw::Fill => "CanvasFill",
    };
    call(a, routine, canvas, args);
}

/// A reading built-in or field, its result from A into `dst`.
pub(crate) fn read(
    a: &mut Asm,
    read: CanvasRead,
    canvas: &Operand,
    args: &[Operand],
    dst: &Operand,
) -> Result<(), EmitError> {
    let routine = match read {
        CanvasRead::InkAt => "CanvasInkAt",
        CanvasRead::Extent => "CanvasExtent",
        CanvasRead::Width => "CanvasWidth",
        CanvasRead::Height => "CanvasHeight",
        CanvasRead::Pending => "CanvasPending",
    };
    call(a, routine, canvas, args);
    store_byte(a, dst, 0)
}

fn call(a: &mut Asm, routine: &str, canvas: &Operand, args: &[Operand]) {
    for (i, o) in args.iter().enumerate() {
        load_byte(a, o, 0);
        a.op(format!("ld [wCvArgs + {i}], a"));
    }
    load_byte(a, canvas, 0);
    a.op(format!("call {routine}"));
}

/// A scene start (ldh-interp canvas.rs ▸ scene_start): each canvas scene
/// `si` owns back to ink 0, then every tile of each canvas it names
/// dirty. DE is kept.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    for (i, c) in p.canvases.iter().enumerate() {
        if c.scene == Some(si) {
            a.op(format!("ld a, {i}"));
            a.op("call CanvasClear");
        }
    }
    for (i, c) in p.canvases.iter().enumerate() {
        if c.named_by.contains(&si) {
            a.op(format!("ld a, {i}"));
            a.op("call CanvasMarkAll");
        }
    }
}

/// Each canvas's descriptor (canvas.asm's `CV_` offsets), the table of
/// them by handle, and each scene's list of the canvases it names.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    a.section(file, 1, "canvases", "ROM0");
    a.label("CanvasDescs");
    for i in 0..p.canvases.len() {
        a.op(format!("dw CanvasDesc_{i}"));
    }
    for (i, c) in p.canvases.iter().enumerate() {
        let tiles = c.tiles();
        let last = match tiles % 8 {
            0 => 0xFF,
            n => (1u16 << n) - 1,
        };
        a.label(format!("CanvasDesc_{i}"));
        a.op(format!("dw {}, {}", hex(c.buffer), hex(c.dirty)));
        a.op(format!("db {}, {}", c.cols, c.rows));
        a.op(format!("dw {tiles}"));
        a.op(format!("db {}, ${last:02X}", c.dirty_bytes()));
        a.op(format!("dw {}", hex(0x8000 + c.first_tile * 16)));
    }
    a.label("CanvasScenes");
    for si in 0..p.scenes.len() {
        a.op(format!("dw CanvasScene_{si}"));
    }
    for si in 0..p.scenes.len() {
        let named: Vec<String> = (p.canvases.iter().enumerate())
            .filter(|(_, c)| c.named_by.contains(&si))
            .map(|(i, _)| i.to_string())
            .collect();
        a.label(format!("CanvasScene_{si}"));
        a.op(format!("db {}", named.len()));
        if !named.is_empty() {
            a.op(format!("db {}", named.join(", ")));
        }
    }
}
