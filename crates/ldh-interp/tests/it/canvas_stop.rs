//! A canvas on the interpreter, before it runs one (04 §7 ▸ Canvases; the
//! interpreter's canvas is leaf 562IbZ): a program that declares a canvas
//! checks clean, and the interpreter stops it before power-on as
//! Unsupported, naming the canvas, never a crash or a run that ignores the
//! pixels. A run that never draws stops the same way: a canvas is state
//! from power-on (ink 0), traced and compared (06 ▸ Trace format).

use ldh_interp::RunError;

use crate::support::{check, input, parse_clean, run};

const DRAWS: &str = "canvas pad 128x96\nscene Easel {\n  blit(pad, 2, 1)\n  plot(pad, 1, 2, 3)\n  loop { yield }\n}\nstart Easel\n";

#[track_caller]
fn stopped(src: &str) -> ldh_interp::Unsupported {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    match run(&files, &input(2, &[])) {
        Err(RunError::Unsupported(u)) => u,
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

#[test]
fn a_program_that_draws_on_a_canvas_stops_naming_it() {
    let u = stopped(DRAWS);
    assert_eq!(u.what, "a canvas");
    assert_eq!(u.at, "canvas pad 128x96");
    assert!(!u.is_checker_defect(), "{u:?}");
}

#[test]
fn a_canvas_nothing_draws_on_stops_the_run_too() {
    let u = stopped(
        "canvas idle 8x8 saved\ngame G { target: dmg, edition: 1, sram: 8192 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(
        (u.what, u.at.as_str()),
        ("a canvas", "canvas idle 8x8 saved")
    );
}

#[test]
fn the_first_canvas_declared_is_the_one_named() {
    let u = stopped(
        "canvas b 8x8\ncanvas a 16x16\nscene S {\n  fill(a, 1)\n  fill(b, 2)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(u.at, "canvas b 8x8");
}
