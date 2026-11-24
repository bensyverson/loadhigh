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

/// `pos += vel` of a walked actor (leaf BMbKFl): a `px` plus an `fx`
/// widened into a temporary adds byte by byte through HL, each byte read,
/// added to and written back where it is, so neither the sum's operand nor
/// its result takes the round trip through hWide that cost 150 T-cycles a
/// component. (The ROM's behavior is the oracle tests'.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_position_stepped_by_its_velocity_adds_in_place_without_hwide() {
    let source = r#"game Step { target: dmg, edition: 1 }
actor Shot 8x8 { vel: vel2 = (0, 0) }
pool shots: Shot[4]
scene S {
  every frame {
    for b in shots { b.pos += b.vel }
  }
  spawn Shot(pos: (8, 8), vel: (0.5, 0.25)) in shots
  loop { yield }
}
start S
"#;
    let asm = lowered("step.ldh", source).expect("it emits").1;
    let code = &asm[asm.find("\nS0_B0:").expect("the first script")..];
    assert!(
        !code.contains("hWide"),
        "an add of a position and a velocity went through hWide:\n{code}"
    );
}
