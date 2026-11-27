//! Reviewer probes (reviewer-track) for the tracker's meet: spellings of a
//! way into a label that the scan might miss. Each must keep the second
//! prologue (the label forgets); all pass at 6f875963.

fn tracked(body: &str, others: &[&str]) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    ldh_gb::track_census(true, || ldh_gb::track_code_in(&code, others)).0
}

fn flat(k: u8) -> String {
    format!("\tld hl, $CC00\n\tld a, [hl+]\n\tld h, [hl]\n\tadd {k}\n\tld l, a\n")
}

fn prologues(code: &str) -> usize {
    code.matches("\tld hl, $CC00\n").count()
}

fn diamond(jump: &str, extra_in_section: &str) -> String {
    format!(
        "{}\tld a, [hl]\n\tcp 0\n{jump}\tld c, 1\nS0_B2:\n{}\tld a, [hl]\n\tcp 5\n\tret\n{extra_in_section}",
        flat(4),
        flat(5)
    )
}

#[test]
fn a_sound_baseline_steps() {
    let on = tracked(&diamond("\tjp z, S0_B2\n", ""), &[]);
    assert_eq!(prologues(&on), 1, "{on}");
}

#[test]
fn spellings_that_name_the_label_keep_the_prologue() {
    for (jump, extra) in [
        // A trailing comment, no space after the comma, an offset, a
        // relative resume address in the same section, an expression.
        ("\tjp z, S0_B2 ; hi\n", ""),
        ("\tjp z,S0_B2\n", ""),
        ("\tjp z, S0_B2 + 0\n", ""),
        ("\tjp z, S0_B2\n", "\tld a, LOW(S0_B2)\n"),
        ("\tjp z, S0_B2\n", "\tdw S0_B2 + 1\n"),
        ("\tjp z, S0_B2\n", "\tcall nz, S0_B2\n"),
        ("\tjp z, S0_B2\n", "\tpush S0_B2\n"),
    ] {
        let on = tracked(&diamond(jump, extra), &[]);
        assert_eq!(prologues(&on), 2, "{jump}{extra}\n{on}");
    }
}

#[test]
fn a_name_in_other_text_keeps_the_prologue() {
    for other in ["\tdb HIGH(S0_B2)\n", "DEF X EQU S0_B2\n", "\tjr S0_B2\n"] {
        let on = tracked(&diamond("\tjp z, S0_B2\n", ""), &[other]);
        assert_eq!(prologues(&on), 2, "{other}\n{on}");
    }
}
