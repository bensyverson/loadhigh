//! Review rv220 probes of the interpreter's half of the bg.pal story
//! (c6eee6b1, 7a4c81a4): a write from a `var` or a parameter runs here
//! (the lowering refuses it, 04 Revision 1252's not-built), and a test's
//! `set bg.pal` is refused for the ROM side by name, never run silently
//! on the interpreter alone (rom_reads.rs).

use std::collections::BTreeMap;

use ldh_interp::{Art, Interp};

use crate::support::{check, parse_clean};

const HEAD: &str = "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
";

fn art() -> Art {
    Art {
        shades: Vec::new(),
        images: BTreeMap::new(),
        fonts: BTreeMap::new(),
        palettes: BTreeMap::from([("normal".to_owned(), 0xE4), ("inverted".to_owned(), 0x1B)]),
    }
}

/// A write whose value is a `var` or a parameter — the checker's
/// `writes_stay_legal` accepts it — runs here: the interpreter's store
/// takes the palette value whatever expression made it.
#[test]
fn a_write_from_a_var_or_parameter_runs() {
    let src = format!(
        "{HEAD}var keep: palette = inverted\nproc set(p: palette) {{\n  bg.pal = p\n}}\nscene S {{\n  bg.pal = keep\n  wait 1\n  set(normal)\n  wait 1\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    assert!(
        checked.diagnostics.is_empty(),
        "{:?}\n{src}",
        checked.diagnostics
    );
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(interp.bgp(&art()), Some(0x1B), "the var's palette");
    interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(interp.bgp(&art()), Some(0xE4), "the parameter's palette");
}

/// A test's `set bg.pal` is legal (08 Revision 1331: "a write stays legal,
/// a test's `set` included"), and the ROM side refuses it by name before
/// the run — it never judges the interpreter's state alone.
#[test]
fn a_tests_set_of_bg_pal_is_refused_for_the_rom_side() {
    let src = format!(
        "{HEAD}var n: u8 = 0\nscene S {{\n  bg.pal = inverted\n  wait 1\n}}\nstart S\ntest T \"t\" {{\n  set bg.pal = normal\n  tick 1\n  expect n == 0\n}}\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    assert!(
        checked.diagnostics.is_empty(),
        "{:?}\n{src}",
        checked.diagnostics
    );
    let layout = ldh_ir::Layout::from_json("{}").expect("the layout");
    let test = &checked.runnable().expect("runnable").tests[0];
    let refusal = ldh_interp::rom_refusal(&checked, test, &layout);
    let why = refusal.map(|(_, why)| why).unwrap_or_default();
    eprintln!("the ROM side's refusal: {why:?}");
    assert!(
        why.contains("the trace does not carry"),
        "a `set bg.pal` in a test must be refused for the ROM side, not run on the interpreter alone: {why:?}"
    );
}
