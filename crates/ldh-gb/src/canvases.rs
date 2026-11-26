//! Canvases on the ROM (canvas.asm and the canvas_*.asm beside it; 04 §7
//! ▸ Canvases): `CANVASES`, the descriptors, column tables and per-scene
//! lists canvas.asm reads, the built-ins' calls, and the scene start's
//! marks, in a program whose LIR lists a canvas. A program with none
//! emits none of it, so its bytes are what they were.

use ldh_ir::lir::{CanvasDraw, CanvasRead, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};

/// The canvas kernel's assembly, canvas.asm (the descriptor and the
/// helpers the others call) first.
pub(crate) const CANVAS: [&str; 4] = [
    include_str!("canvas.asm"),
    include_str!("canvas_draw.asm"),
    include_str!("canvas_extent.asm"),
    include_str!("canvas_trickle.asm"),
];

/// `stamp`'s assembly, canvas_stamp.asm, linked in a program that stamps.
pub(crate) const STAMP: &str = include_str!("canvas_stamp.asm");

/// Whether the program has a `stamp`.
pub(crate) fn stamps(p: &Program) -> bool {
    !p.stamps.is_empty()
}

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
        CanvasDraw::Stamp => "CanvasStamp",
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

/// A scene start (ldh-interp canvas.rs ▸ scene_start): every tile of each
/// canvas scene `si` names dirty. The canvases it owns are ink 0 again
/// already: each is in its arm of the union (ldh-lower memory.rs ▸
/// union), which the start zeroes whole (lifecycle.rs). DE is kept.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    for (i, c) in p.canvases.iter().enumerate() {
        if c.named_by.contains(&si) {
            a.op(format!("ld a, {i}"));
            a.op("call CanvasMarkAll");
        }
    }
}

/// Each canvas's descriptor (canvas.asm's `CV_` offsets) and column table
/// (each column of tiles' first byte in the buffer, by column), the table
/// of descriptors by handle, and each scene's list of the canvases it
/// names.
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
        let (last, start) = match tiles % 8 {
            0 => (0xFF, 1),
            n => ((1u16 << n) - 1, 1u16 << (8 - n)),
        };
        let stride = u16::from(c.rows) * 16;
        a.label(format!("CanvasDesc_{i}"));
        a.op(format!("dw {}, {}", hex(c.buffer), hex(c.dirty)));
        a.op(format!("db {}, {}", c.cols, c.rows));
        a.op(format!("dw {tiles}"));
        a.op(format!("db {}, ${last:02X}", c.dirty_bytes()));
        a.op(format!("dw {}", hex(0x8000 + c.first_tile * 16)));
        a.op(format!(
            "db {}, {}",
            u16::from(c.cols) * 8,
            u16::from(c.rows) * 8
        ));
        a.op(format!("dw {stride}, CanvasCols_{i}"));
        a.op(format!("db ${start:02X}"));
        a.label(format!("CanvasCols_{i}"));
        let cols: Vec<String> = (0..u16::from(c.cols))
            .map(|tx| hex(c.buffer + tx * stride))
            .collect();
        a.op(format!("dw {}", cols.join(", ")));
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
    stamp_data(a, p);
}

/// canvas_stamp.asm's table: each sprite's sheet by its number, a word (0
/// for a sprite no `stamp` names), then each sheet's frames and each
/// frame's objects as that file describes them.
fn stamp_data(a: &mut Asm, p: &Program) {
    if !stamps(p) {
        return;
    }
    a.label("StampSheets");
    for (i, s) in p.stamps.iter().enumerate() {
        match s {
            Some(_) => a.op(format!("dw StampSheet_{i}")),
            None => a.op("dw 0"),
        }
    }
    for (i, s) in p.stamps.iter().enumerate() {
        let Some(s) = s else {
            continue;
        };
        a.label(format!("StampSheet_{i}"));
        a.op(format!("db {}", s.frames.len()));
        for f in 0..s.frames.len() {
            a.op(format!("dw StampFrame_{i}_{f}"));
        }
        for (f, objects) in s.frames.iter().enumerate() {
            a.label(format!("StampFrame_{i}_{f}"));
            a.op(format!("db {}", objects.len()));
            for o in objects {
                a.op(format!("db {}, {}, {}", o.dx, o.dy, o.rows.len() / 2));
                for row in o.rows.chunks(16) {
                    let bytes: Vec<String> = row.iter().map(|b| format!("${b:02X}")).collect();
                    a.op(format!("db {}", bytes.join(", ")));
                }
            }
        }
    }
}
