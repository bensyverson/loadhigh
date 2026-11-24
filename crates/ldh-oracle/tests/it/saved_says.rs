//! Leaf KzKKxz: a `say` of a stored text in a program whose saved set
//! holds text. Such a program's first descriptor is the glyphs descriptor
//! (text_statics.rs ▸ register_statics), whose run is the glyphs a
//! `restore` wrote, known only at the `await`; the compile-time wrap
//! (stored_says.rs) lays out literal runs alone, so it refused every such
//! say as "a program that stores a template with holes", which the
//! program does not. The say now wraps on the ROM at its `await`
//! (dyn_says.rs), as in a program with holes, and agrees with the
//! interpreter. Names carry the `ssay-` prefix: work folders are shared by
//! name across modules.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

/// A `saved` text set to a literal, then said: the leaf's repro.
const SET: &str = r#"game SsaySet { target: dmg, edition: 1, sram: 8192 }
var name: text saved
var step: u8 = 0
scene S {
  messages rows 4 at row 14
  name = "HI"
  await say name
  step = 1
  loop { yield }
}
start S
"#;

/// A `saved` text saved, cleared and restored, so the place holds the
/// glyphs descriptor and its run, said over two pages; then a literal
/// stored into it, said again.
const RESTORED: &str = r#"game SsayRestored { target: dmg, edition: 1, sram: 8192 }
var name: text = "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG, AND THEN IT RUNS ALL THE WAY HOME TO TELL ITS FRIENDS." saved
var ok: bool = false
var step: u8 = 0
scene S {
  messages rows 2 at row 14
  save(0)
  name = ""
  ok = restore(0)
  await say name
  step = 1
  name = "BYE NOW."
  await say name
  step = 2
  loop { yield }
}
start S
"#;

fn set_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![(40, &["a"])]
}

fn restored_presses() -> Vec<(u32, &'static [&'static str])> {
    vec![
        (40, &["a"]),
        (80, &["a"]),
        (120, &["a"]),
        (160, &["a"]),
        (200, &["a"]),
    ]
}

#[test]
fn a_say_of_a_saved_text_set_to_a_literal_agrees() {
    must_agree("ssay-set", SET, &input(80, &set_presses()));
    let Some(d) = box_series("ssay-setcells", SET, &set_presses(), &[10, 45], 14) else {
        return;
    };
    assert!(d.is_empty(), "{}", d.join("\n"));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_say_of_a_restored_text_pages_its_glyphs() {
    must_agree("ssay-restored", RESTORED, &input(240, &restored_presses()));
    let at = [30, 70, 110, 150, 190, 230];
    let Some(d) = box_series("ssay-restcells", RESTORED, &restored_presses(), &at, 14) else {
        return;
    };
    assert!(d.is_empty(), "{}", d.join("\n"));
}
