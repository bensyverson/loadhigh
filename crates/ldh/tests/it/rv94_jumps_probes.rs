//! Review rv94-jumps probes for the jump rewrites (crates/ldh-gb/src/jumps*,
//! commit 18b063ca): shapes the review traced as safe, pinned.

use ldh_gb::{TrackSwitches as Switches, jumps_code, track_with};

const HEAD: &str = "\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n";

fn run(body: &str) -> String {
    let code = format!("{HEAD}{body}");
    track_with(Switches::DEFAULT, || jumps_code(&code))
        .strip_prefix(HEAD)
        .unwrap()
        .to_owned()
}

/// A section with a `dw` list (a line of unknown size) moves no run.
#[test]
fn rv94_layout_moves_nothing_in_a_section_with_data() {
    let body = "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tld a, 3\n\tret\nTab:\n\tdw S0_B3, S0_B1\nS0_B1:\n\tld a, 1\n\tjp S0_B3\nS0_B2:\n\tret\n";
    let out = run(body);
    assert!(
        out.contains("\tjr z, S0_B1\n\tjr S0_B2\n") || out.contains("\tjp z, S0_B1\n\tjp S0_B2\n"),
        "{out}"
    );
    assert!(
        out.find("S0_B3:").unwrap() < out.find("S0_B1:").unwrap(),
        "{out}"
    );
}

/// Local labels in two scopes relax to their own scope's label.
#[test]
fn rv94_relax_resolves_local_labels_per_scope() {
    let body = "\tjp nz, .x\n\tnop\n.x:\n\tret\nS0_B1:\n\tjp nz, .x\n\tinc a\n.x:\n\tret\n";
    let out = run(body);
    assert_eq!(
        out,
        "\tjr nz, .x\n\tnop\n.x:\n\tret\nS0_B1:\n\tjr nz, .x\n\tinc a\n.x:\n\tret\n"
    );
}

/// A run ending in a conditional return is not a run's end.
#[test]
fn rv94_a_conditional_return_does_not_end_a_run() {
    let body = "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tret\nS0_B1:\n\tret z\nS0_B4:\n\tld a, 4\n\tret\nS0_B2:\n\tret\n";
    let out = run(body);
    let b1 = out.find("S0_B1:").unwrap();
    assert!(
        out[b1..].starts_with("S0_B1:\n\tret z\nS0_B4:\n\tld a, 4\n\tret\n"),
        "{out}"
    );
}
