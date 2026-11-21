//! Review rv120's probes of 2881da7a: a `text … on fixed` at a row known
//! only at run time, in a scene with no hud or messages, is refused in the
//! scene's own bodies (rulings ▸ Ninety-second round 6; 04 Revision 275),
//! and only there.

use super::rv101_probes::all;

fn refused_once(src: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("D-FIXED-ROW-UNDECLARED"), "{got:?}");
}

/// Every body the scene's script holds: a race branch, its `finally`, a
/// `cut` body, a `for` over a range, a `match` arm.
#[test]
fn rv120_a_run_time_row_on_fixed_is_refused_in_every_nested_body() {
    for body in [
        "  race {\n    text \"X\" at (0, r) on fixed\n    wait 1\n  } with {\n    wait 2\n  }\n",
        "  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    text \"X\" at (0, r) on fixed\n  }\n",
        "  cut {\n    text \"X\" at (0, r) on fixed\n  }\n",
        "  for i in 0..3 {\n    text \"X\" at (0, i) on fixed\n  }\n",
    ] {
        refused_once(&format!(
            "var r: u8 = 3\nscene S {{\n  wait 1\n{body}  wait 1\n}}\nstart S\n"
        ));
    }
}

/// A scene with any fixed layer (a top hud, a bottom hud, a message box)
/// leaves a run-time row to the debug check, an actor's it holds included.
/// An actor held by a scene with no fixed layer is judged there (leaf
/// `WnX6Em`): this probe held it clean while an actor knew no scene.
#[test]
fn rv120_a_run_time_row_the_checker_cannot_place_stays_clean() {
    let actor = all(
        "var r: u8 = 3\nactor A 8x8 {\n  text \"X\" at (0, r) on fixed\n  loop { yield }\n}\nscene S {\n  spawn A()\n  wait 1\n}\nstart S\n",
    );
    assert_eq!(actor.len(), 1, "{actor:?}");
    assert!(
        actor[0].contains("D-FIXED-ROW-UNDECLARED: text at row r"),
        "{actor:?}"
    );
    for src in [
        "var r: u8 = 3\nactor A 8x8 {\n  text \"X\" at (0, r) on fixed\n  loop { yield }\n}\nscene S {\n  hud top 2\n  spawn A()\n  wait 1\n}\nstart S\n",
        "var r: u8 = 3\nscene S {\n  hud top 2\n  text \"X\" at (0, r) on fixed\n  wait 1\n}\nstart S\n",
        "var r: u8 = 3\nscene S {\n  messages rows 4 at row 14\n  text \"X\" at (0, r) on fixed\n  wait 1\n}\nstart S\n",
        "var r: u8 = 3\nscene S {\n  messages rows 4 at row 14\n  text \"X\" at (0, r)\n  wait 1\n}\nstart S\n",
    ] {
        assert_eq!(all(src), Vec::<String>::new(), "{src}");
    }
}

/// A run-time column with a constant row in a scene with no fixed layer is
/// refused at its row, once.
#[test]
fn rv120_a_run_time_column_at_a_constant_row_is_refused_once() {
    refused_once(
        "var c: u8 = 3\nscene S {\n  text \"X\" at (c, 2) on fixed\n  wait 1\n}\nstart S\n",
    );
}
