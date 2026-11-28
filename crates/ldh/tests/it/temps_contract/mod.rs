//! The expression temporaries' contract at a routine's exits (06 ▸ LIR,
//! Revision 1938; decision fPnNpj): no temporary is live at a compiled
//! routine's return or across a jump from one compiled section into
//! another. Checked on the emitted text of every fixture program, every
//! example game and the music app: from every place such an exit may
//! continue at, no path reads a temporary before writing it (check.rs).
//! ldh-gb's dead-store pass leans on it behind
//! `Switches::temps_die_at_exits` (sm83/temps.rs).
//!
//! The checker's own tests come first: each feeds it a breach it must
//! find, beside the same text with the breach mended.

mod check;
mod effects;
mod reach;

use check::{Start, check};

use crate::asm_corpus::{example_games, fixture_programs};

const BANK1: &str = "ROMX, BANK[1]";

/// A compiled section of bank 1, named as the emitter names one.
fn sec(name: &str, body: &str) -> String {
    format!("\nSECTION \"game.ldh:1:{name}\", {BANK1}\n{body}")
}

/// The live bytes at each start that breaches the contract in `text`.
fn breaches(text: &str) -> Vec<(Start, u16)> {
    let r = check(text);
    assert!(r.spellings.is_empty(), "{:?}", r.spellings);
    r.breaches.into_iter().map(|b| (b.start, b.live)).collect()
}

#[test]
fn a_read_after_a_call_returns_breaches_it_and_a_write_first_mends_it() {
    let callee = sec("b", "S1_B0:\n\tret\n");
    let bad = sec("a", "S0_B0:\n\tcall S1_B0\n\tldh a, [hT0 + 2]\n\tret\n") + &callee;
    let got = breaches(&bad);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(matches!(&got[0].0, Start::Return { .. }), "{got:?}");
    assert_eq!(got[0].1, 1 << 2);
    let good = sec(
        "a",
        "S0_B0:\n\tcall S1_B0\n\tldh [hT0 + 2], a\n\tldh a, [hT0 + 2]\n\tret\n",
    ) + &callee;
    assert_eq!(breaches(&good), vec![]);
}

#[test]
fn a_read_on_one_branch_after_a_return_breaches_it() {
    let bad = sec(
        "a",
        "S0_B0:\n\tcall S1_B0\n\tcp 1\n\tjr z, S0_B2\n\tldh [hWide], a\nS0_B2:\n\tldh a, [hWide]\n\tret\n",
    ) + &sec("b", "S1_B0:\n\tret\n");
    let got = breaches(&bad);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].1, 1 << 8);
}

#[test]
fn a_callee_that_reads_before_writing_breaches_it_at_the_callers_return_site() {
    let bad = sec("a", "S0_B0:\n\tcall S1_B0\n\tcall S2_B0\n\tret\n")
        + &sec("b", "S1_B0:\n\tret\n")
        + &sec("c", "S2_B0:\n\tldh a, [hT0 + 5]\n\tret\n");
    let got = breaches(&bad);
    assert!(got.iter().any(|(_, live)| *live == 1 << 5), "{got:?}");
    let good = sec(
        "a",
        "S0_B0:\n\tcall S1_B0\n\tldh [hT0 + 5], a\n\tcall S2_B0\n\tret\n",
    ) + &sec("b", "S1_B0:\n\tret\n")
        + &sec("c", "S2_B0:\n\tldh a, [hT0 + 5]\n\tret\n");
    assert_eq!(breaches(&good), vec![]);
}

#[test]
fn a_restart_returns_too() {
    let bad = sec("a", "S0_B0:\n\trst $08\n\tldh a, [hT0]\n\tret\n");
    assert_eq!(breaches(&bad).len(), 1);
}

#[test]
fn a_read_through_hl_at_a_temporary_counts_and_a_store_through_it_writes() {
    let bad = sec(
        "a",
        "S0_B0:\n\tcall S1_B0\n\tld hl, hT0 + 1\n\tsla [hl]\n\tret\n",
    ) + &sec("b", "S1_B0:\n\tret\n");
    assert_eq!(breaches(&bad).first().map(|b| b.1), Some(1 << 1));
    // `[hl+]` steps to the next byte.
    let bad = sec(
        "a",
        "S0_B0:\n\tcall S1_B0\n\tld hl, hT0 + 1\n\tld [hl+], a\n\tld a, [hl]\n\tret\n",
    ) + &sec("b", "S1_B0:\n\tret\n");
    assert_eq!(breaches(&bad).first().map(|b| b.1), Some(1 << 2));
    let good = sec(
        "a",
        "S0_B0:\n\tcall S1_B0\n\tld hl, hT0 + 1\n\tld [hl], a\n\tsla [hl]\n\tret\n",
    ) + &sec("b", "S1_B0:\n\tret\n");
    assert_eq!(breaches(&good), vec![]);
}

#[test]
fn hl_held_at_a_temporary_round_a_loop_reads_it_there() {
    let shift = "\tld hl, hT0 + 0\n\tld b, 4\nL_1:\n\tsla [hl]\n\tdec b\n\tjr nz, L_1\n\tret\n";
    let callee = sec("b", "S1_B0:\n\tret\n");
    let bad = sec("a", &format!("S0_B0:\n\tcall S1_B0\n{shift}")) + &callee;
    assert_eq!(breaches(&bad).first().map(|b| b.1), Some(1));
    let good = sec(
        "a",
        &format!("S0_B0:\n\tcall S1_B0\n\tldh [hT0], a\n{shift}"),
    ) + &callee;
    assert_eq!(breaches(&good), vec![]);
}

#[test]
fn a_temporary_kept_across_a_runtime_routine_is_no_breach_unless_it_may_enter_compiled_code() {
    // TextLit returns to its caller itself; Dispatch's `jp hl` may enter
    // a compiled routine, whose `ret` comes back here.
    let runtime = "\nSECTION \"text.asm:1:text\", ROM0\nTextLit:\n\tld a, 1\n\tret\nDispatch:\n\tjp Tail\nTail:\n\tjp hl\n";
    let body = |callee: &str| {
        sec(
            "a",
            &format!("S0_B0:\n\tldh [hT0], a\n\tcall {callee}\n\tldh a, [hT0]\n\tret\n"),
        ) + runtime
    };
    assert_eq!(breaches(&body("TextLit")), vec![]);
    assert_eq!(breaches(&body("Dispatch")).len(), 1);
    // A call through a vector in work RAM may too.
    let vector = "\nSECTION \"game.ldh:1:state\", WRAM0[$C000]\nwEv_go::\n\tds 3\n";
    assert_eq!(breaches(&(body("wEv_go") + vector)).len(), 1);
}

#[test]
fn a_jump_into_another_compiled_section_breaches_it_where_it_lands() {
    let bad = sec("a", "S0_B0:\n\tcp 1\n\tjp z, S1_B3\n\tret\n")
        + &sec("b", "S1_B3:\n\tldh a, [hT0 + 7]\n\tret\n");
    let got = breaches(&bad);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        matches!(&got[0].0, Start::Jump { to } if to == "S1_B3"),
        "{got:?}"
    );
    let good = sec("a", "S0_B0:\n\tcp 1\n\tjp z, S1_B3\n\tret\n")
        + &sec("b", "S1_B3:\n\tld a, 1\n\tldh [hT0 + 7], a\n\tret\n");
    assert_eq!(breaches(&good), vec![]);
}

#[test]
fn a_label_whose_address_is_taken_is_entered_with_nothing_live() {
    // A script's resume: its address is stored, and a walk jumps to it.
    let bad = sec(
        "a",
        "S0_B0:\n\tld a, LOW(S0_B4)\n\tld [$C100], a\n\tret\nS0_B4:\n\tldh a, [hT0 + 3]\n\tret\n",
    );
    let got = breaches(&bad);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        matches!(&got[0].0, Start::Address { of } if of == "S0_B4"),
        "{got:?}"
    );
}

#[test]
fn hand_written_runtime_code_is_not_held_to_it() {
    // sprites.asm's phase 6 leaves hT0 to hT3 for the code after its
    // calls; a runtime section is no compiled routine.
    let text = "\nSECTION \"sprites.asm:65:phase 6\", ROM0\nObjA:\n\tcall ObjB\n\tldh a, [hT0]\n\tret\nObjB:\n\tldh [hT0], a\n\tret\n";
    let r = check(text);
    assert_eq!(r.breaches.len(), 0);
    assert_eq!(r.runtime_readers, vec!["sprites.asm:65:phase 6".to_owned()]);
}

#[test]
fn a_temporary_spelled_any_other_way_is_reported() {
    let r = check(&sec("a", "S0_B0:\n\tld de, hT0\n\tld a, [de]\n\tret\n"));
    assert_eq!(r.spellings.len(), 1, "{:?}", r.spellings);
}

/// Every fixture program's, example game's and the music app's text,
/// checked; the music app and the games only with gbcli (LDH_GBCLI).
#[test]
fn no_temporary_is_live_at_a_return_or_a_jump_between_compiled_sections() {
    let mut programs: Vec<(String, String)> = fixture_programs().to_vec();
    programs.extend(example_games().iter().cloned());
    if let Some(music) = music_app() {
        programs.push(music);
    }
    let mut failures = Vec::new();
    let mut starts = [0; 3];
    for (name, asm) in &programs {
        let r = check(asm);
        for (all, n) in starts.iter_mut().zip(r.starts) {
            *all += n;
        }
        for b in r.breaches {
            failures.push(format!(
                "{name}: {:?} in {} reads {:012b}, first at {}",
                b.start, b.section, b.live, b.read_at
            ));
        }
        for s in r.spellings {
            failures.push(format!("{name}: a temporary spelled {s:?}"));
        }
        for s in r.runtime_readers {
            if !s.starts_with("sprites.asm:") {
                failures.push(format!("{name}: runtime section {s} names a temporary"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    eprintln!("starts checked (returns, jumps, stored addresses): {starts:?}");
    // No program today jumps from one bank-1 section into another.
    assert!(
        starts[0] > 1000 && starts[2] > 100,
        "only {starts:?} starts checked"
    );
}

/// The music app's emitted text, as `ldh build` makes it; None without
/// gbcli, which converts its art.
fn music_app() -> Option<(String, String)> {
    let gbcli = std::path::PathBuf::from(std::env::var_os("LDH_GBCLI")?);
    let at = "../ldh-interp/tests/it/music_app";
    let loaded = ldh::game::load(at, None).unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let checked = ldh::game::check(at, &loaded).unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let (_, asm) = ldh::build::lower_and_emit(&gbcli, at, &checked, &ldh_opt::Passes::all())
        .unwrap_or_else(|e| panic!("{at}: {}", e.message));
    Some(("music_app".to_owned(), asm))
}
