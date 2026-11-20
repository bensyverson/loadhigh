//! Leaf xYDHN2 (rulings ▸ Hundred-eleventh round 2, question 862 (b)):
//! 128 glyphs is the language's limit for a text drawn whole (04 §7), the
//! ROM's one queued write from `wTextBuf`; the interpreter stops past it
//! with the debug check `text_too_long`.

use ldh_interp::{DebugCheck, RunError};

use crate::support::{input, parse_clean, run};

/// A program drawing `{s}{s}` then `tail`, `s` a stored text of 64 glyphs.
fn source(tail: &str) -> String {
    let s = "X".repeat(64);
    format!(
        "game Long {{ target: dmg, edition: 1 }}\nvar s: text = \"{s}\"\nvar t: text = \"{{s}}{{s}}{tail}\"\n\
         var drawn: u8 = 0\nscene S {{\n  text t at (0, 2)\n  drawn = 1\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_stored_text_of_128_glyphs_draws() {
    let r = run(&parse_clean("long.ldh", &source("")), &input(3, &[]));
    let r = r.unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.last().unwrap().vars["drawn"], 1);
}

#[test]
fn a_stored_text_of_129_glyphs_stops_with_text_too_long() {
    let r = run(&parse_clean("long.ldh", &source("Y")), &input(3, &[]));
    assert!(
        matches!(
            r,
            Err(RunError::Debug {
                check: DebugCheck::DrawnTooLong {
                    glyphs: 129,
                    limit: 128
                },
                ..
            })
        ),
        "{r:?}"
    );
    let Err(RunError::Debug { check, .. }) = r else {
        unreachable!("matched above")
    };
    assert_eq!(check.name(), "text_too_long");
}
