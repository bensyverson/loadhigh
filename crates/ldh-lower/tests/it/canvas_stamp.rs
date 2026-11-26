//! `stamp(c, s, frame, x, y)` on the cartridge (04 §7 ▸ Canvases,
//! Revision 1860; leaf bclJUH): the lowering makes it `CanvasDraw::Stamp`
//! with the sprite's index among the program's sprites (the typed AST's
//! order, by name) as the first
//! argument, and bakes each stamped sprite's frames from the art the host
//! gave (ldh-ir `bake_frame`), cut at the declared frame. A program that
//! stamps nothing carries none of it.

use ldh_ir::ast::{Arg, ExprKind, StmtKind};
use ldh_ir::lir::{ArtObject, CanvasDraw, Op, Operand, SheetArt};

const HEAD: &str = "game G { target: dmg, edition: 1 }\ncanvas pad 32x16\nsprite other 8x8 (a)\nsprite brush 8x8 (tip, wide)\n";

fn art() -> Vec<SheetArt> {
    let object = |dx, tile, flip_x| ArtObject {
        dx,
        dy: 0,
        tile,
        flip_x,
        flip_y: false,
    };
    vec![
        SheetArt {
            name: "other".into(),
            tiles: vec![0xFF; 32],
            width: 8,
            height: 16,
            frames: vec![vec![object(0, 0, false)]],
        },
        SheetArt {
            name: "brush".into(),
            // Row r of the top tile is lit by its low plane at bit 7 - r.
            tiles: (0..32)
                .map(|i| {
                    if i % 2 == 0 {
                        0x80u8 >> ((i / 2) % 8)
                    } else {
                        0
                    }
                })
                .collect(),
            width: 8,
            height: 16,
            frames: vec![vec![object(0, 0, false)], vec![object(0, 0, true)]],
        },
    ]
}

fn lowered(src: &str, art: &[SheetArt]) -> Result<ldh_ir::lir::Program, ldh_lower::LowerError> {
    let parses = vec![ldh_syntax::check("stamp.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "does not check: {:?} {:?}",
        parses[0]
            .errors()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>(),
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    ldh_lower::lower_with_art(&checked, art)
}

fn scene(body: &str) -> String {
    format!("{HEAD}scene S {{\n  {body}\n  loop {{ yield }}\n}}\nstart S\n")
}

fn ops(p: &ldh_ir::lir::Program) -> Vec<Op> {
    (p.scripts.iter().flat_map(|s| &s.blocks))
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| b.ops.clone())
        .collect()
}

#[test]
fn a_stamp_lowers_to_a_canvas_op_naming_its_sprite_by_index() {
    let p = lowered(&scene("stamp(pad, brush, 1, 3, 4)"), &art()).unwrap();
    let stamps: Vec<_> = ops(&p)
        .into_iter()
        .filter_map(|op| match op {
            Op::CanvasDraw {
                draw: CanvasDraw::Stamp,
                args,
                ..
            } => Some(args),
            _ => None,
        })
        .collect();
    assert_eq!(stamps.len(), 1);
    assert_eq!(stamps[0].len(), 4, "sprite, frame, x, y");
    // The typed AST lists sprites by name: `brush` is before `other`.
    assert!(matches!(stamps[0][0], Operand::Imm { value: 0, .. }));
    assert_eq!(CanvasDraw::Stamp.arity(), 4);
}

#[test]
fn only_a_stamped_sprite_is_baked_and_cut_at_its_declared_frame() {
    let p = lowered(&scene("stamp(pad, brush, 0, 0, 0)"), &art()).unwrap();
    assert_eq!(p.stamps.len(), 2, "one entry a sprite");
    assert!(p.stamps[1].is_none(), "`other` is never stamped");
    let brush = p.stamps[0].as_ref().expect("brush");
    assert_eq!(brush.name, "brush");
    assert_eq!(brush.frames.len(), 2);
    // Declared 8x8 (the sheet's frame is padded to 8x16): the object keeps
    // 8 of its 16 rows.
    assert_eq!(brush.frames[0][0].rows.len(), 16);
    // Frame 1's object is mirrored: row 0's pixel is at bit 0.
    assert_eq!(&brush.frames[1][0].rows[..2], &[0x01, 0]);
}

#[test]
fn a_program_that_stamps_nothing_has_no_stamps_and_the_same_bytes() {
    let plain = lowered(&scene("plot(pad, 1, 2, 3)"), &art()).unwrap();
    assert!(plain.stamps.is_empty());
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("stamps"), "{json}");
}

#[test]
fn a_stamp_of_a_sprite_with_no_art_is_refused_by_name() {
    // Some art was given, but not brush's.
    let e = lowered(&scene("stamp(pad, brush, 0, 0, 0)"), &art()[..1]).unwrap_err();
    let e = e.to_string();
    assert!(e.contains("stamp") && e.contains("brush"), "{e}");
}

/// `ldh build` lowers once with no art, to refuse what the backend cannot
/// lower before it converts any: that pass must not refuse a stamp.
#[test]
fn with_no_art_at_all_a_stamp_lowers_to_a_sheet_of_no_frames() {
    let p = lowered(&scene("stamp(pad, brush, 0, 0, 0)"), &[]).unwrap();
    let brush = p.stamps[0].as_ref().expect("brush");
    assert!(brush.frames.is_empty());
}

/// D-STAMP-SPRITE-HANDLE (08 Revision 1923) refuses a held sprite in the
/// checker, so a checked program never reaches the lowering's refusal; a
/// typed AST built any other way does: here a checked stamp of `brush`
/// whose sprite operand is rewritten to a value no declaration names.
#[test]
fn a_stamp_of_a_sprite_held_in_a_place_is_refused_by_the_checker_and_the_lowering() {
    let held = scene("let s = brush\n  stamp(pad, s, 0, 0, 0)");
    let parses = vec![ldh_syntax::check("stamp.ldh", &held)];
    let refused = ldh_check::check(&parses);
    assert!(refused.runnable().is_none());
    assert!(
        refused
            .diagnostics
            .iter()
            .any(|d| d.code == ldh_diag::Code::StampSpriteHandle),
        "{:?}",
        refused.diagnostics
    );

    let src = scene("stamp(pad, brush, 0, 0, 0)");
    let parses = vec![ldh_syntax::check("stamp.ldh", &src)];
    let mut checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some());
    let mut rewritten = 0;
    for s in &mut checked.typed.scenes {
        for stmt in &mut s.script.block {
            if let StmtKind::Call(c) = &mut stmt.kind
                && let Some(Arg::Value(sprite)) = c.args.get_mut(1)
            {
                sprite.kind = ExprKind::None;
                rewritten += 1;
            }
        }
    }
    assert_eq!(rewritten, 1);
    let e = ldh_lower::lower_with_art(&checked, &art())
        .unwrap_err()
        .to_string();
    assert!(e.contains("stamp") && e.contains("name the sprite"), "{e}");
}

#[test]
fn a_stamp_of_a_parted_sprite_is_refused() {
    let src = "game G { target: dmg, edition: 1 }\ncanvas pad 32x16\nsprite lead 16x16 (rest) part hat (bare, narrow)\nscene S {\n  stamp(pad, lead, 0, 0, 0)\n  loop { yield }\n}\nstart S\n";
    let e = lowered(src, &art()).unwrap_err().to_string();
    assert!(e.contains("stamp") && e.contains("parted"), "{e}");
}

#[test]
fn a_stamp_reaches_through_a_proc_and_a_kind() {
    // The sprite is found wherever the stamp is written, not only in a scene.
    let src = format!(
        "{HEAD}proc mark(c: canvas) {{\n  stamp(c, brush, 0, 1, 1)\n}}\nscene S {{\n  mark(pad)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let p = lowered(&src, &art()).unwrap();
    assert!(p.stamps[0].is_some());
    assert!(p.stamps[1].is_none());
}
