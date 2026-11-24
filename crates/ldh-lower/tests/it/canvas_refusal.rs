//! A canvas on the cartridge (06 ▸ Memory layout ▸ Canvases; leaf
//! rGCEBO): the lowering no longer refuses one. It places a canvas one
//! scene owns in that scene's arm of the union and any other with the
//! statics, numbers its tiles past the other tiles, makes a canvas value
//! its index in declaration order, and lowers the built-ins to
//! `CanvasDraw` and `CanvasRead`. (This file held the refusal the leaf
//! replaced, so its name stays.)

use ldh_ir::lir::{CanvasDraw, CanvasRead, Op, Operand, VarSeg};

use crate::support::lower_text;

fn ops(p: &ldh_ir::lir::Program) -> Vec<Op> {
    (p.scripts.iter().flat_map(|s| &s.blocks))
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| b.ops.clone())
        .collect()
}

#[test]
fn a_scenes_own_canvas_is_in_its_arm_and_a_saved_one_with_the_statics() {
    let p = lower_text(
        "p",
        "game P { target: dmg, edition: 1, sram: 8192 }\ncanvas keep 8x8 saved\nscene Easel {\n  plot(pad, 1, 2, 3)\n  plot(keep, 0, 0, 1)\n  loop { yield }\n}\ncanvas pad 128x96\nstart Easel\n",
    )
    .unwrap();
    let names: Vec<&str> = p.canvases.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["keep", "pad"], "declaration order");
    let (keep, pad) = (&p.canvases[0], &p.canvases[1]);
    assert_eq!(keep.scene, None);
    assert_eq!(pad.scene, Some(0));
    assert_eq!(pad.named_by, [0]);
    assert!(keep.buffer < p.memory.union_start, "{:#06x}", keep.buffer);
    assert!(pad.buffer >= p.memory.union_start, "{:#06x}", pad.buffer);
    assert_eq!(pad.buffer % 256, 0, "page-aligned");
    assert_eq!(pad.dirty, pad.buffer + 192 * 16);
    assert_eq!(pad.first_tile, keep.first_tile + 1);
    assert!(p.queue.is_some(), "a canvas's tiles go through the queue");
}

/// Paint DX: two canvases of two scenes each fit the background (128 tiles
/// of 256) and pass the checker, but the lowering places every canvas
/// after the last, across scenes, so the second runs past tile 255. The
/// refusal says so with the arithmetic, so the author knows to shrink a
/// canvas or share one, not that the backend lacks a construct.
#[test]
fn canvases_of_two_scenes_past_the_background_say_where_the_tiles_run_out() {
    let err = lower_text(
        "p",
        "game P { target: dmg, edition: 1 }\ncanvas a 128x64\ncanvas b 128x64\nscene A {\n  plot(a, 0, 0, 1)\n  wait 1\n  goto B\n}\nscene B {\n  plot(b, 0, 0, 1)\n  loop { yield }\n}\nstart A\n",
    )
    .expect_err("the second canvas runs past tile 255");
    let ldh_lower::LowerError::Limit { what, remedy } = err else {
        panic!("{err:?}");
    };
    assert_eq!(
        remedy,
        "make a canvas smaller, or draw into one canvas from both scenes"
    );
    assert_eq!(
        what,
        "canvas `b`'s 128 tiles, from tile 129, run past the 256 tiles one background map indexes: every canvas of every scene is placed at once, after the 1 tile the blank tile, font glyphs, maps, sprites and pictures take, so all the canvases together must fit in 255"
    );
}

/// Review rv264 F1 (04 §7 ▸ Canvases, Revision 1660): a canvas one scene
/// names whose handle is stored elsewhere is program state, with the
/// statics, so another scene drawing it through the handle never writes
/// that scene's arm; a canvas every mention of which is a built-in's
/// direct argument stays in its arm.
#[test]
fn a_canvas_whose_handle_is_stored_is_with_the_statics() {
    let p = lower_text(
        "p",
        "canvas pad 16x16\ncanvas mine 16x16\nvar h: canvas = mine\nscene A {\n  h = pad\n  plot(pad, 0, 0, 3)\n  wait 1\n  goto B\n}\nscene B {\n  fill(h, 2)\n  plot(mine, 5, 5, 1)\n  loop { yield }\n}\nstart A\n",
    )
    .unwrap();
    let (pad, mine) = (&p.canvases[0], &p.canvases[1]);
    assert_eq!((pad.scene, pad.named_by.as_slice()), (None, &[0][..]));
    assert!(pad.buffer < p.memory.union_start, "{:#06x}", pad.buffer);
    assert_eq!(mine.scene, None, "`var h: canvas = mine` stores it");
    let q = lower_text(
        "q",
        "canvas pad 16x16\ncanvas mine 16x16\nscene A {\n  blit(pad, 0, 0)\n  plot(pad, 0, 0, 3)\n  wait 1\n  goto B\n}\nscene B {\n  plot(mine, 5, 5, 1)\n  loop { yield }\n}\nstart A\n",
    )
    .unwrap();
    let (pad, mine) = (&q.canvases[0], &q.canvases[1]);
    assert_eq!((pad.scene, mine.scene), (Some(0), Some(1)));
    assert!(pad.buffer >= q.memory.union_start, "{:#06x}", pad.buffer);
}

#[test]
fn the_built_ins_lower_to_canvas_ops_of_the_handle() {
    let p = lower_text(
        "p",
        "canvas a 8x8\ncanvas pad 16x16\nvar k: u8 = 0\nvar busy: bool = false\nscene S {\n  hline(pad, 1, 5, 2, 3)\n  k = ink_at(pad, 1, 2)\n  busy = pad.pending\n  fill(a, 1)\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let ops = ops(&p);
    let handle = |o: &Operand| match o {
        Operand::Imm { value, .. } => *value,
        other => panic!("{other:?}"),
    };
    let draws: Vec<(CanvasDraw, i64, usize)> = (ops.iter())
        .filter_map(|op| match op {
            Op::CanvasDraw { draw, canvas, args } => Some((*draw, handle(canvas), args.len())),
            _ => None,
        })
        .collect();
    assert_eq!(draws, [(CanvasDraw::Hline, 1, 4), (CanvasDraw::Fill, 0, 1)]);
    let reads: Vec<CanvasRead> = (ops.iter())
        .filter_map(|op| match op {
            Op::CanvasRead { read, .. } => Some(*read),
            _ => None,
        })
        .collect();
    assert_eq!(reads, [CanvasRead::InkAt, CanvasRead::Pending]);
}

#[test]
fn a_program_without_a_canvas_lays_out_none() {
    let p = lower_text("p", "scene S {\n  loop { yield }\n}\nstart S\n").unwrap();
    assert!(p.canvases.is_empty());
    assert!(
        p.memory
            .symbols
            .iter()
            .all(|s| !s.name.starts_with("wCanvas"))
    );
    assert!(p.memory.symbols.iter().all(|s| !s.name.starts_with("wCv")));
}

#[test]
fn a_saved_canvas_is_a_record_after_every_saved_var_in_declaration_order() {
    // 05 ▸ Save/SRAM Revision 1626: the canvases' records follow every
    // saved var's, in the canvases' declaration order, each tagged by its
    // name and size; a canvas that is not `saved` has none.
    let p = lower_text(
        "p",
        "game P { target: dmg, edition: 1, sram: 8192 }\ncanvas b 16x8 saved\nvar hp: u8 = 3 saved\ncanvas plain 8x8\ncanvas a 8x16 saved\nvar lv: u16 = 1 saved\nscene S {\n  plot(plain, 0, 0, 1)\n  save(0)\n  restore(0)\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let s = p.saves.as_ref().expect("a save record");
    let tag = |name: &str, form: &str| ldh_ir::sav::tag(name, form);
    let got: Vec<(u16, u16, Vec<VarSeg>)> = (s.vars.iter())
        .map(|v| (v.tag, v.bytes, v.segs.clone()))
        .collect();
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(&got[0].2, &[] as &[VarSeg], "hp, a var");
    assert_eq!(&got[1].2, &[] as &[VarSeg], "lv, a var");
    let (b, a) = (&p.canvases[0], &p.canvases[2]);
    assert_eq!((b.name.as_str(), a.name.as_str()), ("b", "a"));
    assert_eq!(
        got[2],
        (
            tag("b", "canvas16x8"),
            32,
            vec![VarSeg::Canvas { handle: 0, len: 32 }]
        )
    );
    assert_eq!(
        got[3],
        (
            tag("a", "canvas8x16"),
            32,
            vec![VarSeg::Canvas { handle: 2, len: 32 }]
        )
    );
    assert_eq!(s.vars[2].address, b.buffer);
    assert_eq!(s.vars[3].address, a.buffer);
    assert!(!s.holds_text());
    let lens: Vec<u16> = s.vars.iter().map(|v| v.bytes).collect();
    assert_eq!(
        s.layout(),
        ldh_ir::sav::Layout::of(8192, None, &lens).unwrap()
    );
}
