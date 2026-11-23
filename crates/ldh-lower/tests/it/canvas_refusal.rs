//! A canvas on the cartridge, before the backend builds one (06 ▸ Memory
//! layout ▸ Canvases; the cartridge's canvas is leaf rGCEBO): a program
//! that declares a canvas checks clean and is refused by the lowering at
//! the declaration, naming it, drawn on or not, as a construct the backend
//! does not lower yet: the interpreter runs it (ldh-interp canvas.rs), so
//! `ldh run` is the remedy.

use ldh_lower::LowerError;

use crate::support::lower_text;

#[track_caller]
fn refused_at(text: &str) -> String {
    match lower_text("p", text) {
        // Unsupported, not Unbuilt: the interpreter runs it.
        Err(LowerError::Unsupported { what, at }) => {
            assert_eq!(what, "a canvas `pad`", "{at}");
            at
        }
        other => panic!("not refused for its canvas: {other:?}"),
    }
}

#[test]
fn a_program_that_draws_on_a_canvas_is_refused_at_it() {
    let at = refused_at(
        "scene Easel {\n  blit(pad, 2, 1)\n  plot(pad, 1, 2, 3)\n  loop { yield }\n}\ncanvas pad 128x96\nstart Easel\n",
    );
    assert!(at.ends_with(":6"), "{at}");
}

#[test]
fn a_canvas_nothing_draws_on_is_refused_too() {
    let at = refused_at("canvas pad 8x8\nscene S {\n  loop { yield }\n}\nstart S\n");
    assert!(at.ends_with(":1"), "{at}");
}
