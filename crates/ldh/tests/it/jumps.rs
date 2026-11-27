//! Step 4.5's jump rewrites (project/2026-11-27-typed-backend-design.md
//! ▸ Step 4.5; leaf Y0tol5), each behind its own switch: a not-taken
//! `jp cc, A` before `jp B` becomes one `jp !cc, B` with A's code laid
//! out after it (`layout`), a jump to a jump goes where that one goes
//! (`thread`), and a `jp` within reach of a label of its own section is
//! a `jr` (`relax`). Each choice reads only its own section's text.

use std::collections::BTreeMap;
use std::path::Path;

use ldh_gb::{TrackSwitches as Switches, jumps_code, track_with};

use crate::rv102_probes::gbcli;
use crate::same_bank_calls::placed;

const RELAX: Switches = Switches {
    relax: true,
    ..Switches::OFF
};

const LAYOUT: Switches = Switches {
    layout: true,
    ..Switches::OFF
};

const THREAD: Switches = Switches {
    thread: true,
    ..Switches::OFF
};

const HEAD: &str = "\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n";

fn section(body: &str) -> String {
    format!("{HEAD}{body}")
}

fn jumped(body: &str, sw: Switches) -> String {
    let code = section(body);
    track_with(sw, || jumps_code(&code))
}

/// The section's body after its first label, as rewritten.
fn body_of(body: &str, sw: Switches) -> String {
    jumped(body, sw)
        .strip_prefix(HEAD)
        .expect("the head stays")
        .to_owned()
}

fn nops(n: usize) -> String {
    "\tnop\n".repeat(n)
}

/// A site the switches on in `sw` rewrite, and what it becomes: appended
/// to a body the pass must leave alone, it shows the pass ran there.
fn control(sw: Switches) -> (&'static str, &'static str) {
    if sw.layout {
        (
            "S0_C0:\n\tcp 1\n\tjp z, S0_C1\n\tjp S0_C2\nS0_C1:\n\tinc a\nS0_C2:\n\tret\n",
            "S0_C0:\n\tcp 1\n\tjp nz, S0_C2\nS0_C1:\n\tinc a\nS0_C2:\n\tret\n",
        )
    } else if sw.thread {
        (
            "S0_C0:\n\tjp z, S0_C1\nS0_C1:\n\tjp S0_C2\nS0_C2:\n\tret\n",
            "S0_C0:\n\tjp z, S0_C2\nS0_C1:\n\tjp S0_C2\nS0_C2:\n\tret\n",
        )
    } else {
        ("S0_C0:\n\tjp S0_C0\n", "S0_C0:\n\tjr S0_C0\n")
    }
}

/// `body` is left as it is, while a site appended to it is rewritten.
fn unchanged(body: &str, sw: Switches) {
    let (site, done) = control(sw);
    assert_eq!(
        body_of(&format!("{body}{site}"), sw),
        format!("{body}{done}"),
        "{sw:?}"
    );
}

/// The section of `body` is left as it is, while a site in a section
/// after it is rewritten.
fn section_unchanged(body: &str, sw: Switches) {
    let (site, done) = control(sw);
    let after = "\nSECTION \"c\", ROMX, BANK[1]\n";
    let out = jumped(&format!("{body}{after}{site}"), sw);
    assert_eq!(out, format!("{HEAD}{body}{after}{done}"), "{sw:?}");
}

// --- relax ---

#[test]
fn a_forward_jp_at_most_127_bytes_short_of_its_label_is_a_jr() {
    let body = format!("\tcp 1\n\tjp z, S0_B1\n{}S0_B1:\n\tret\n", nops(127));
    let on = body_of(&body, RELAX);
    assert!(on.starts_with("\tcp 1\n\tjr z, S0_B1\n"), "{on}");
    let far = format!("\tcp 1\n\tjp z, S0_B1\n{}S0_B1:\n\tret\n", nops(128));
    unchanged(&far, RELAX);
}

#[test]
fn a_backward_jp_at_most_128_bytes_past_its_label_is_a_jr() {
    let body = format!("\tcp 1\nS0_B1:\n{}\tjp nz, S0_B1\n\tret\n", nops(126));
    let on = body_of(&body, RELAX);
    assert!(on.contains("\tjr nz, S0_B1\n"), "{on}");
    let far = format!("\tcp 1\nS0_B1:\n{}\tjp nz, S0_B1\n\tret\n", nops(127));
    unchanged(&far, RELAX);
}

/// The first jump is 128 bytes short until the second, between, is
/// relaxed: sizes only shrink, so relaxing again until nothing changes
/// reaches both.
#[test]
fn relaxing_runs_until_no_jump_changes() {
    let body = format!(
        "\tjp S0_B2\n\tjp S0_B1\nS0_B1:\n{}S0_B2:\n\tret\n",
        nops(125)
    );
    let on = body_of(&body, RELAX);
    assert!(on.starts_with("\tjr S0_B2\n\tjr S0_B1\n"), "{on}");
}

/// Another section's distance is the linker's, and differs between the
/// measuring and the placed build.
#[test]
fn a_jump_to_another_sections_label_stays_jp() {
    unchanged("\tjp U0\n\tret\n", RELAX);
}

/// A `jp` inside an `@`-relative jump's reach keeps its size, so the
/// landing stays where it was; one outside it is relaxed.
#[test]
fn a_jp_in_a_relative_jumps_reach_stays() {
    let body = "\tjp S0_B1\n\tcp 1\n\tjr z, @+5\n\tjp S0_B1\n\tinc a\nS0_B1:\n\tret\n";
    let on = body_of(body, RELAX);
    assert_eq!(
        on,
        "\tjr S0_B1\n\tcp 1\n\tjr z, @+5\n\tjp S0_B1\n\tinc a\nS0_B1:\n\tret\n"
    );
}

/// `@+4` lands inside the `jp`: no size in the section may change.
#[test]
fn a_section_with_an_unplaced_landing_changes_no_size() {
    section_unchanged(
        "\tjp S0_B2\n\tjr z, @+4\n\tjp S0_B1\nS0_B1:\n\tret\nS0_B2:\n\tret\n",
        RELAX,
    );
}

#[test]
fn a_jp_over_a_line_of_unknown_size_stays() {
    unchanged("\tjp S0_B1\n\tdb 1, 2\nS0_B1:\n\tret\n", RELAX);
}

#[test]
fn with_its_switch_off_no_jp_is_relaxed() {
    let body = "\tcp 1\n\tjp z, S0_B1\n\tnop\nS0_B1:\n\tret\n";
    assert_eq!(body_of(body, Switches::OFF), body);
    assert_ne!(body_of(body, RELAX), body);
}

#[test]
fn code_outside_the_scripts_bank_is_left_alone() {
    let rom0 = "\nSECTION \"r\", ROM0\nR0:\n\tjp R1\nR1:\n\tret\n";
    let code = format!("{rom0}{HEAD}\tjp S0_B0\n");
    assert_eq!(
        track_with(RELAX, || jumps_code(&code)),
        format!("{rom0}{HEAD}\tjr S0_B0\n")
    );
}

// --- layout ---

#[test]
fn a_conditional_jump_over_a_jump_is_inverted_onto_the_fall_through() {
    for (cc, not) in [("z", "nz"), ("nz", "z"), ("c", "nc"), ("nc", "c")] {
        let body =
            format!("\tcp 1\n\tjp {cc}, S0_B1\n\tjp S0_B2\nS0_B1:\n\tinc a\nS0_B2:\n\tret\n");
        assert_eq!(
            body_of(&body, LAYOUT),
            format!("\tcp 1\n\tjp {not}, S0_B2\nS0_B1:\n\tinc a\nS0_B2:\n\tret\n")
        );
    }
}

#[test]
fn a_jr_over_a_jump_is_inverted_as_a_jp() {
    let body = "\tcp 1\n\tjr z, S0_B1\n\tjp U0\nS0_B1:\n\tinc a\n\tret\n";
    assert_eq!(
        body_of(body, LAYOUT),
        "\tcp 1\n\tjp nz, U0\nS0_B1:\n\tinc a\n\tret\n"
    );
}

/// A's run, which nothing falls into and which ends in a jump, moves to
/// after the pair, and the pair inverts; the run's jump to the label now
/// after it goes.
const ELSEWHERE: &str = "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tld a, 3\n\tret\nS0_B1:\n\tld a, 1\n\tjp S0_B3\nS0_B2:\n\tret\n";

#[test]
fn a_run_nothing_falls_into_is_laid_out_after_the_pair() {
    assert_eq!(
        body_of(ELSEWHERE, LAYOUT),
        "\tcp 1\n\tjp nz, S0_B2\nS0_B1:\n\tld a, 1\nS0_B3:\n\tld a, 3\n\tret\nS0_B2:\n\tret\n"
    );
}

#[test]
fn all_three_together_make_the_pair_one_jr() {
    assert_eq!(
        body_of(ELSEWHERE, Switches::DEFAULT),
        "\tcp 1\n\tjr nz, S0_B2\nS0_B1:\n\tld a, 1\nS0_B3:\n\tld a, 3\n\tret\nS0_B2:\n\tret\n"
    );
}

#[test]
fn a_run_something_falls_into_stays() {
    unchanged(
        "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tld a, 3\nS0_B1:\n\tld a, 1\n\tret\nS0_B2:\n\tret\n",
        LAYOUT,
    );
}

/// A's run reaches the pair itself (a loop's head): there is nowhere to
/// move it.
#[test]
fn a_run_holding_the_pair_stays() {
    unchanged(
        "\tjp S0_B1\n\tret\nS0_B1:\n\tdec a\n\tjp nz, S0_B1\n\tjp S0_B2\nS0_B3:\n\tret\nS0_B2:\n\tret\n",
        LAYOUT,
    );
}

/// `jp B` under a label of its own is a block something may jump to,
/// from anywhere in the program: it stays, out of line after A's run,
/// which nothing falls out of.
#[test]
fn a_labeled_jump_after_the_condition_moves_out_of_line() {
    assert_eq!(
        body_of(
            "\tcp 1\n\tjp z, S0_B1\nS0_B3:\n\tjp S0_B2\nS0_B1:\n\tinc a\nS0_B2:\n\tret\n",
            LAYOUT
        ),
        "\tcp 1\n\tjp nz, S0_B2\nS0_B1:\n\tinc a\nS0_B2:\n\tret\nS0_B3:\n\tjp S0_B2\n"
    );
    assert_eq!(
        body_of(
            "\tcp 1\n\tjp z, S0_B1\nS0_B3:\n\tjp S0_B2\nS0_B4:\n\tret\nS0_B1:\n\tld a, 1\n\tret\nS0_B2:\n\tret\n",
            LAYOUT
        ),
        "\tcp 1\n\tjp nz, S0_B2\nS0_B1:\n\tld a, 1\n\tret\nS0_B3:\n\tjp S0_B2\nS0_B4:\n\tret\nS0_B2:\n\tret\n"
    );
}

/// Threading runs first, so a pair whose A is a jump to the label after
/// it is inverted.
#[test]
fn a_pair_threading_puts_next_to_its_label_is_inverted() {
    let both = Switches {
        thread: true,
        layout: true,
        ..Switches::OFF
    };
    assert_eq!(
        body_of(
            "\tcp 1\n\tjp z, S0_B8\n\tjp S0_B7\nS0_B4:\n\tinc a\nS0_B7:\n\tret\nS0_B8:\n\tjp S0_B4\n",
            both
        ),
        "\tcp 1\n\tjp nz, S0_B7\nS0_B4:\n\tinc a\nS0_B7:\n\tret\nS0_B8:\n\tjp S0_B4\n"
    );
}

/// A label just before A's is entered by falling into A: it moves with
/// it.
#[test]
fn the_labels_just_before_a_move_with_it() {
    assert_eq!(
        body_of(
            "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tret\nS0_B4:\nS0_B1:\n\tld a, 1\n\tret\nS0_B2:\n\tret\n",
            LAYOUT
        ),
        "\tcp 1\n\tjp nz, S0_B2\nS0_B4:\nS0_B1:\n\tld a, 1\n\tret\nS0_B3:\n\tret\nS0_B2:\n\tret\n"
    );
}

/// The `@+3` before A's label lands on A's first instruction, so the run
/// cannot move away from it.
#[test]
fn a_run_a_relative_jump_lands_in_from_outside_stays() {
    unchanged(
        "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tjr nc, @+3\n\tret\nS0_B1:\n\tld a, 1\n\tret\nS0_B2:\n\tret\n",
        LAYOUT,
    );
}

/// A relative jump wholly inside the run moves with it.
#[test]
fn a_relative_jump_inside_the_run_moves_with_it() {
    assert_eq!(
        body_of(
            "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B3:\n\tret\nS0_B1:\n\tjr nc, @+3\n\tinc h\n\tret\nS0_B2:\n\tret\n",
            LAYOUT
        ),
        "\tcp 1\n\tjp nz, S0_B2\nS0_B1:\n\tjr nc, @+3\n\tinc h\n\tret\nS0_B3:\n\tret\nS0_B2:\n\tret\n"
    );
}

/// Moving 126 bytes between `jr c` and its label would put it out of
/// reach.
#[test]
fn a_move_that_puts_a_jr_out_of_reach_is_not_made() {
    let body = format!(
        "\tcp 1\n\tjr c, S0_B5\n\tjp z, S0_B1\n\tjp S0_B2\nS0_B5:\n\tret\nS0_B1:\n{}\tret\nS0_B2:\n\tret\n",
        nops(125)
    );
    unchanged(&body, LAYOUT);
}

/// RGBDS reads a local label in the scope of the last plain one, which a
/// move would change.
#[test]
fn a_section_with_a_local_label_is_not_laid_out() {
    section_unchanged(
        "\tcp 1\n\tjp z, S0_B1\n\tjp S0_B2\n.x:\n\tret\nS0_B1:\n\tld a, 1\n\tret\nS0_B2:\n\tret\n",
        LAYOUT,
    );
}

#[test]
fn a_jump_to_the_next_label_is_dropped() {
    assert_eq!(
        body_of(
            "\tcp 1\n\tjp z, S0_B1\nS0_B1:\n\tjp S0_B2\n\t; a\nS0_B2:\n\tret\n",
            LAYOUT
        ),
        "\tcp 1\nS0_B1:\n\t; a\nS0_B2:\n\tret\n"
    );
}

#[test]
fn with_its_switch_off_nothing_is_laid_out() {
    assert_eq!(body_of(ELSEWHERE, Switches::OFF), ELSEWHERE);
    assert_ne!(body_of(ELSEWHERE, LAYOUT), ELSEWHERE);
}

// --- thread ---

#[test]
fn a_jump_to_a_jump_goes_where_the_last_of_them_goes() {
    let body = "\tcp 1\n\tjp z, S0_B1\n\tret\nS0_B1:\n\t; on\nS0_B4:\n\tjp S0_B2\nS0_B2:\n\tjr S0_B3\nS0_B3:\n\tret\n";
    assert_eq!(
        body_of(body, THREAD),
        "\tcp 1\n\tjp z, S0_B3\n\tret\nS0_B1:\n\t; on\nS0_B4:\n\tjp S0_B3\nS0_B2:\n\tjr S0_B3\nS0_B3:\n\tret\n"
    );
}

#[test]
fn a_cycle_of_jumps_is_not_threaded() {
    unchanged(
        "\tcp 1\n\tjp z, S0_B1\n\tret\nS0_B1:\n\tjp S0_B2\nS0_B2:\n\tjp S0_B1\n",
        THREAD,
    );
    unchanged("\tcp 1\n\tjp z, S0_B1\n\tret\nS0_B1:\n\tjp S0_B1\n", THREAD);
}

#[test]
fn a_jp_threads_out_of_its_section_and_a_jr_does_not() {
    assert_eq!(
        body_of("\tcp 1\n\tjp z, S0_B1\n\tret\nS0_B1:\n\tjp U0\n", THREAD),
        "\tcp 1\n\tjp z, U0\n\tret\nS0_B1:\n\tjp U0\n"
    );
    unchanged("\tcp 1\n\tjr z, S0_B1\n\tret\nS0_B1:\n\tjp U0\n", THREAD);
}

#[test]
fn a_label_whose_first_instruction_is_no_plain_jump_is_not_threaded() {
    for first in ["\tjp nz, S0_B2\n", "\tjp hl\n", "\tjr @+2\n", "\tld a, 1\n"] {
        unchanged(
            &format!("\tcp 1\n\tjp z, S0_B1\n\tret\nS0_B1:\n{first}S0_B2:\n\tret\n"),
            THREAD,
        );
    }
}

#[test]
fn a_jr_threads_only_to_a_label_in_reach() {
    let near = "\tcp 1\n\tjr z, S0_B1\n\tret\nS0_B1:\n\tjp S0_B2\nS0_B2:\n\tret\n";
    assert!(body_of(near, THREAD).contains("\tjr z, S0_B2\n"));
    let far = format!(
        "\tcp 1\n\tjr z, S0_B1\n\tret\nS0_B1:\n\tjp S0_B2\n{}S0_B2:\n\tret\n",
        nops(200)
    );
    unchanged(&far, THREAD);
}

#[test]
fn with_its_switch_off_nothing_is_threaded() {
    let body = "\tcp 1\n\tjp z, S0_B1\n\tret\nS0_B1:\n\tjp S0_B2\nS0_B2:\n\tret\n";
    assert_eq!(body_of(body, Switches::OFF), body);
    assert_ne!(body_of(body, THREAD), body);
}

// --- the bank plan ---

/// Every ROM section an rgblink `.map` lists, by name: (bank, bytes).
fn sections(map: &str) -> BTreeMap<String, (String, u32)> {
    let mut out = BTreeMap::new();
    let mut bank = String::new();
    for line in map.lines() {
        let line = line.trim();
        if line.ends_with(':') && line.contains(" bank #") {
            bank = line.trim_end_matches(':').to_owned();
            continue;
        }
        let Some(rest) = line.strip_prefix("SECTION: ") else {
            continue;
        };
        if !(bank.starts_with("ROM0") || bank.starts_with("ROMX")) {
            continue;
        }
        let bytes = rest
            .split_once("($")
            .and_then(|(_, r)| r.split_once(' '))
            .and_then(|(hex, _)| u32::from_str_radix(hex, 16).ok())
            .unwrap_or_else(|| panic!("{line}"));
        let name = rest.split('"').nth(1).unwrap_or_else(|| panic!("{line}"));
        out.insert(name.to_owned(), (bank.clone(), bytes));
    }
    out
}

/// The music app's, the rogue's and the rpg's placed builds link (so fit,
/// and every `jr` reaches), and give every section the plan places the
/// size the measuring build gave it: the rewrites read only their
/// section's text, which both builds emit alike. (The trampolines'
/// section is not one: the placed build has none for a routine in ROM0.)
#[test]
#[ignore = "pre-release: three banked games built twice, about 8 s"]
fn prerelease_every_placed_section_keeps_its_measured_size() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("jump_sizes");
    for (name, at) in [
        ("music", "../ldh-interp/tests/it/music_app"),
        ("rogue", "../../examples/rogue"),
        ("rpg", "../../examples/rpg"),
    ] {
        let work = tmp.join(name);
        let (p, banked, plan, sources) = placed(&bin, at, &work);
        let measured = sections(&std::fs::read_to_string(work.join("measure.map")).unwrap());
        let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
        assert!(
            asm.contains("\tjr nz, S") || asm.contains("\tjr z, S"),
            "{name}: no jr to check"
        );
        let sources = ldh_gb::hugedriver::placed_sources(&p, &sources, &plan).unwrap();
        let rom = work.join("placed").join("placed.gb");
        ldh_gbcli::build_asm_with(&bin, &work.join("placed"), &asm, &sources, &rom)
            .unwrap_or_else(|e| panic!("{name}: the placed build: {e:?}"));
        let linked = sections(&std::fs::read_to_string(rom.with_extension("map")).unwrap());
        let mut checked = 0;
        for (section, _) in &banked.units {
            let (Some((_, bytes)), Some((_, placed))) =
                (measured.get(section), linked.get(section))
            else {
                continue;
            };
            assert_eq!(placed, bytes, "{name}: {section}");
            checked += 1;
        }
        assert!(checked > 10, "{name}: {checked} sections compared");
    }
}
