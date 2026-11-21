//! Leaf JyB5G2: `bg.pal = NAME` on the ROM (04 §7 ▸ The background's
//! palette; 05 ▸ Fades and flicker): [`Op::BgPal`] stores the palette's
//! BGP byte, the host's from gbcli ([`lir::PaletteArt`]), in the work-RAM
//! word `wBgPal`, which ldh-gb publishes with the tick's frame and resets
//! to `$E4` at each scene start. The lowering reads no byte itself: a
//! palette whose byte the host did not give is lowered with none, and
//! ldh-gb refuses to emit it.

use ldh_ir::lir::{self, Op, PaletteArt};
use ldh_lower::LowerError;

const FLASH: &str = "game Flash { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette inverted (black, darkgray, lightgray, white)
palette unused (white, white, black, black)
task flash(times: u8) {
  repeat times { bg.pal = inverted; wait 4; bg.pal = normal; wait 4 }
}
scene Battle {
  center(\"A FOE APPEARS\", 8)
  wait press a
  await flash(3)
  wait press start
  goto Battle
}
start Battle
";

fn checked(text: &str) -> ldh_check::Checked<'static> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    c
}

fn ops(p: &lir::Program) -> Vec<&Op> {
    let scripts = p.scripts.iter().flat_map(|s| &s.blocks);
    let routines = p.routines.iter().flat_map(|r| &r.blocks);
    scripts.chain(routines).flat_map(|b| &b.ops).collect()
}

fn bg_pals(p: &lir::Program) -> Vec<String> {
    ops(p)
        .into_iter()
        .filter_map(|op| match op {
            Op::BgPal(i) => Some(p.palettes[*i].name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn each_write_stores_its_palettes_byte_from_the_host() {
    let host = [
        PaletteArt {
            name: "normal".into(),
            byte: 0xE4,
        },
        PaletteArt {
            name: "inverted".into(),
            byte: 0x1B,
        },
    ];
    let c = checked(FLASH);
    let p = ldh_lower::lower_with_host(
        &c,
        &ldh_lower::HostArt {
            palettes: &host,
            ..Default::default()
        },
    )
    .expect("lowers");
    let mut written = bg_pals(&p);
    written.sort();
    assert_eq!(written, ["inverted", "normal"]);
    let byte = |n: &str| p.palettes.iter().find(|x| x.name == n).and_then(|x| x.byte);
    assert_eq!(byte("inverted"), Some(0x1B));
    assert_eq!(byte("normal"), Some(0xE4));
    assert_eq!(byte("unused"), None, "no byte given");
    assert!(
        p.memory
            .symbols
            .iter()
            .any(|s| s.name == "wBgPal" && s.bytes == 1),
        "{:?}",
        p.memory.symbols
    );
}

#[test]
fn without_the_hosts_bytes_it_lowers_with_none() {
    let p = ldh_lower::lower(&checked(FLASH)).expect("lowers, for ldh build's first pass");
    assert!(!bg_pals(&p).is_empty());
    assert!(p.palettes.iter().all(|x| x.byte.is_none()));
}

/// A program that never sets `bg.pal` lays out no word for it and lists
/// no palettes, so its addresses and its LIR are what they were.
#[test]
fn a_program_that_never_sets_it_keeps_its_layout() {
    let text = FLASH
        .replace("bg.pal = inverted; ", "")
        .replace("bg.pal = normal; ", "");
    let p = ldh_lower::lower(&checked(&text)).expect("lowers");
    assert!(p.palettes.is_empty());
    assert!(!p.memory.symbols.iter().any(|s| s.name.starts_with("wBg")));
}

/// A palette value that is not a palette's name (a parameter, a `var`)
/// is refused; the real programs write names. (A `var` of a palette has
/// no layout, so the refusal names that before the write.)
#[test]
fn a_palette_value_other_than_a_name_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
palette inverted (black, darkgray, lightgray, white)
var p: palette = inverted
scene S {
  center(\"HI\", 8)
  bg.pal = p
  loop { yield }
}
start S
";
    match ldh_lower::lower(&checked(text)) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("palette"), "{what}");
        }
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
}
