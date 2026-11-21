//! Question 768 (b) (rulings ▸ Hundred-eighth round 6; leaf 2l8O6Q):
//! `ldh budget`'s WRAM contributors are the LIR's memory symbols, each
//! with its bytes, a pool's slots as one, from `Program::memory`; with
//! the scene union's bytes as linked and the state's alignment, they sum
//! to the WRAM the assembly's sections hold, which is the map's figure.
//! No gbcli: the sections are read from the emitted assembly
//! (cli_budget.rs checks the same sum against rgblink's map).

use std::collections::HashMap;

use ldh_gb::wram_symbols;

fn lowered(path: &str) -> ldh_ir::lir::Program {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let source = std::fs::read_to_string(&file).expect("the program");
    let parses = vec![ldh_syntax::check(path, &source)];
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The bytes the assembly's WRAM sections hold, as rgblink links them:
/// a section's `ds` lines summed, and a `SECTION UNION`'s pieces each so
/// summed, the union its largest piece.
fn wram_sections(asm: &str) -> u32 {
    let mut plain: HashMap<String, u32> = HashMap::new();
    let mut unions: HashMap<String, u32> = HashMap::new();
    // The section being read, whether it is a union, and its piece's bytes.
    let mut at: Option<(String, bool)> = None;
    let mut piece = 0u32;
    let mut close = |at: &Option<(String, bool)>, piece: u32| {
        if let Some((name, union)) = at {
            let slot = if *union {
                unions.entry(name.clone()).or_default()
            } else {
                plain.entry(name.clone()).or_default()
            };
            *slot = if *union {
                (*slot).max(piece)
            } else {
                *slot + piece
            };
        }
    };
    for line in asm.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("SECTION ") {
            close(&at, piece);
            piece = 0;
            let union = rest.starts_with("UNION ");
            let name = rest.split('"').nth(1).unwrap_or_default().to_owned();
            at = rest.contains("WRAM").then_some((name, union));
            continue;
        }
        if at.is_some()
            && let Some(n) = line.strip_prefix("ds ")
        {
            piece += n.trim().parse::<u32>().expect("a ds count");
        }
    }
    close(&at, piece);
    plain.values().sum::<u32>() + unions.values().sum::<u32>()
}

#[test]
fn pongs_wram_symbols_sum_to_its_wram_sections() {
    let lir = lowered("fixtures/programs/pong.ldh");
    let w = wram_symbols(&lir);
    let asm = ldh_gb::emit(&lir).expect("pong emits");
    assert_eq!(w.total(), wram_sections(&asm), "{w:#?}");
    // Largest first.
    assert!(
        w.symbols.windows(2).all(|p| p[0].bytes >= p[1].bytes),
        "{w:#?}"
    );
    let find = |name: &str| {
        w.symbols
            .iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("{name}: {w:#?}"))
    };
    assert_eq!(w.symbols[0].name, "wQueue");
    assert_eq!(find("wQueue").bytes, 1024);
    assert!(!find("wQueue").in_union);
    assert_eq!(find("wVar_p1").bytes, 1);
    // A pool is one contributor, its slots' bytes together; a single
    // actor's slot is its own symbol.
    let paddles = find("pool paddles");
    assert_eq!(
        (paddles.bytes, paddles.slots, paddles.in_union),
        (30, Some(2), true)
    );
    assert!(
        w.symbols
            .iter()
            .all(|s| !s.name.starts_with("wSlot_Paddle"))
    );
    assert_eq!(find("wSlot_Ball_0").slots, None);
    // Each scene's fields, overlaid in the union.
    assert!(find("wScene_Play").in_union);
    assert_eq!(find("wScene_Play").bytes, 5);
    // The union's bytes as linked: its largest arm's extent.
    assert_eq!(w.union, u32::from(lir.memory.union_len));
}

/// Every symbol outside the union counts once, the union its linked
/// bytes, and the state's gaps are its alignment: the identity holds on
/// a game with maps, frames and a camera too.
#[test]
fn every_reference_programs_wram_symbols_sum_to_its_sections() {
    for path in [
        "fixtures/programs/plat.ldh",
        "examples/platformer/platformer.ldh",
        "examples/sokoban/sokoban.ldh",
        "examples/scroller/scroller.ldh",
        "examples/adventure/adventure.ldh",
    ] {
        let lir = lowered(path);
        let w = wram_symbols(&lir);
        let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(w.total(), wram_sections(&asm), "{path}: {w:#?}");
        let outside: u32 = w
            .symbols
            .iter()
            .filter(|s| !s.in_union)
            .map(|s| s.bytes)
            .sum();
        assert_eq!(w.total(), outside + w.union + w.alignment, "{path}");
    }
}
