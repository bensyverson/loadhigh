//! ldh-gb's peephole pass over the emitted code (a research candidate,
//! rulings ▸ Ninety-second round 9; leaf FBSMPU): in the platformer's
//! assembly no row reloads what the row before it stored, no load repeats
//! the one before it, and no jump goes to the label straight after it;
//! and the runtime's own code, which reads I/O registers, is left as
//! written. The ROMs it makes agree with the interpreter in every built-ROM
//! test.

use crate::built_roms::lowered;

fn plat_asm() -> String {
    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/programs/plat.ldh"
    ))
    .expect("plat.ldh");
    lowered("fixtures/programs/plat.ldh", &source)
        .expect("plat emits")
        .1
}

/// The place `line` loads A from, as written.
fn loaded(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("\tld a, [")
        .or_else(|| line.strip_prefix("\tldh a, ["))?;
    rest.strip_suffix(']')
}

#[test]
fn the_platformers_code_reloads_nothing_it_just_stored() {
    let asm = plat_asm();
    let code = &asm[asm.find("\nS0_B0:").expect("the first script")..];
    let lines: Vec<&str> = code.lines().collect();
    let mut found = Vec::new();
    for w in lines.windows(2) {
        let (a, b) = (w[0], w[1]);
        let Some(place) = loaded(b) else {
            continue;
        };
        let scratch = place.starts_with("hT0") || place.starts_with("hWide");
        let wram = place.starts_with("$C") || place.starts_with("$D");
        if !(scratch || wram) {
            continue;
        }
        let stored = a.ends_with(&format!("[{place}], a"));
        if stored || a == b {
            found.push(format!("{a} / {b}"));
        }
    }
    for w in lines.windows(2) {
        if let Some(t) = w[0].strip_prefix("\tjp ")
            && !t.contains(',')
            && w[1].trim_end_matches(':') == t
        {
            found.push(format!("{} / {}", w[0], w[1]));
        }
    }
    assert!(
        found.is_empty(),
        "{} pairs, first {:?}",
        found.len(),
        found.first()
    );
    // The runtime reads the joypad twice in a row to let it settle: left.
    assert!(asm.contains("\tldh a, [rP1]\n\tldh a, [rP1]\n"));
}
