//! Leaf xYDHN2 (question 862 (b); 04 Revision 858): a stored text of 128
//! glyphs, the limit for a text drawn whole, draws whole on the ROM as on
//! the interpreter. Names carry the `long66-` prefix: must_agree's work
//! folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// `t` is two copies of a 64-glyph `s`, shown through holes read when
/// shown, so neither executor knows its length before it draws.
fn source() -> String {
    let s = "ABCDEFGHIJKLMNOPQRSTUVWXYZ012345".repeat(2);
    format!(
        "game Long66 {{ target: dmg, edition: 1 }}\nvar s: text = \"{s}\"\nvar t: text = \"{{s}}{{s}}\"\n\
         scene S {{\n  text t at (0, 1)\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_stored_text_of_128_glyphs_draws_whole_on_the_rom() {
    let src = source();
    must_agree("long66-whole", &src, &ticks(3));
    if let Some(d) = cell_differences("long66-wholecells", &src, 3) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
