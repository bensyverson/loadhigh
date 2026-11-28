//! Step 4.6b (leaf xtKc8F; ldh-gb track/bytes.rs): with
//! `Switches::hold_bytes`, a frame byte or temporary loaded or stored and
//! loaded again is copied to `B` or `C` where that register is dead, the
//! tracker serves the reload from it, and a copy nothing reads is swept.
//! Each case also runs with the switch off.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

const ON: Switches = Switches {
    hold_bytes: true,
    ..Switches::DEFAULT
};
const OFF: Switches = Switches {
    hold_bytes: false,
    ..Switches::DEFAULT
};

fn tracked(body: &str, sw: Switches) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    track_with(sw, || track_code(&code))
}

fn count(code: &str, line: &str) -> usize {
    code.matches(&format!("\t{line}\n")).count()
}

/// Two branches that each load `$C010` and store something else, then a
/// join that loads it again; `left` is the first branch's load.
fn branches(left: &str) -> String {
    format!(
        "\tld a, [$C030]\n\tcp 1\n\tjp z, S0_B2\nS0_B1:\n{left}\tadd 1\n\tld [$C011], a\n\tjp S0_B3\n\
         S0_B2:\n\tld a, [$C010]\n\tsub 1\n\tld [$C012], a\n\
         S0_B3:\n\tld a, [$C010]\n\tld [$C013], a\n\txor a\n\tret\n"
    )
}

#[test]
fn a_reload_after_both_branches_loaded_the_byte_comes_from_b() {
    let body = branches("\tld a, [$C010]\n");
    let on = tracked(&body, ON);
    assert!(on.contains("S0_B3:\n\tld a, b\n"), "{on}");
    assert_eq!(count(&on, "ld b, a"), 2, "{on}");
    assert_eq!(count(&on, "ld a, [$C010]"), 2, "{on}");
    let off = tracked(&body, OFF);
    assert_eq!(count(&off, "ld a, [$C010]"), 3, "{off}");
    assert_eq!(count(&off, "ld b, a"), 0, "{off}");
}

#[test]
fn a_reload_where_one_branch_did_not_load_the_byte_stays() {
    let body = branches("\tld a, [$C011]\n");
    let on = tracked(&body, ON);
    assert_eq!(count(&on, "ld a, [$C010]"), 2, "{on}");
    // The copy the second branch made is swept.
    assert_eq!(count(&on, "ld b, a"), 0, "{on}");
    assert_eq!(count(&on, "ld a, b"), 0, "{on}");
    assert_eq!(on, tracked(&body, OFF));
}

#[test]
fn no_copy_goes_to_a_live_b() {
    let body = "\tld b, 7\n\tld a, [$C010]\n\tld [$C011], a\n\tld a, 2\n\tld [$C012], a\n\
                \tld a, [$C010]\n\tadd b\n\tld [$C013], a\nS0_B1:\n\tret\n";
    let on = tracked(body, ON);
    assert!(on.contains("\tld a, [$C010]\n\tld c, a\n"), "{on}");
    assert!(on.contains("\tld a, c\n\tadd b\n"), "{on}");
    assert_eq!(count(&on, "ld b, a"), 0, "{on}");
    // With C live too, nothing holds it.
    let both = body.replace("\tadd b\n", "\tadd b\n\tadd c\n");
    let both = format!("\tld c, 3\n{both}");
    let on = tracked(&both, ON);
    assert_eq!(count(&on, "ld a, [$C010]"), 2, "{on}");
    assert_eq!(on, tracked(&both, OFF));
}

#[test]
fn the_copy_goes_to_the_register_the_text_does_not_write_before_the_reload() {
    let body = "\tld a, [$C010]\n\tld [$C011], a\n\tld b, 2\n\tld a, b\n\tld [$C012], a\n\
                \tld a, [$C010]\n\tld [$C013], a\nS0_B1:\n\tret\n";
    let on = tracked(body, ON);
    assert!(on.contains("\tld a, [$C010]\n\tld c, a\n"), "{on}");
    assert!(on.contains("\tld a, c\n\tld [$C013], a\n"), "{on}");
    assert_eq!(count(&tracked(body, OFF), "ld a, [$C010]"), 2);
}

#[test]
fn a_copy_the_tracker_could_not_use_is_swept() {
    // The store through an unknown `HL` may change `$C010`, so the reload
    // stays and the copy is taken out again.
    let body = "\tld a, [$C010]\n\tld [$C011], a\n\tld a, 5\n\tld [hl], a\n\
                \tld a, [$C010]\n\tld [$C012], a\nS0_B1:\n\tret\n";
    let on = tracked(body, ON);
    assert_eq!(count(&on, "ld b, a"), 0, "{on}");
    assert_eq!(on, tracked(body, OFF));
}

#[test]
fn a_temporary_held_in_b_loses_its_dead_store() {
    let body = "\tld a, [$C010]\n\tadd 3\n\tldh [hT0 + 0], a\n\tld a, [$C011]\n\tld [$C012], a\n\
                \tldh a, [hT0 + 0]\n\tld [$C013], a\n\txor a\n\tldh [hT0 + 0], a\nS0_B1:\n\tret\n";
    let on = tracked(body, ON);
    assert!(on.contains("\tadd 3\n\tld b, a\n"), "{on}");
    assert!(on.contains("\tld a, b\n\tld [$C013], a\n"), "{on}");
    // The last store is dead at the return either way (Switches::
    // temps_die_at_exits); the first goes only where its read comes from B.
    assert_eq!(count(&on, "ldh [hT0 + 0], a"), 0, "{on}");
    let off = tracked(body, OFF);
    assert_eq!(count(&off, "ldh [hT0 + 0], a"), 1, "{off}");
}

#[test]
fn no_copy_goes_inside_a_relative_jump_s_reach() {
    let tail = "\tld [$C011], a\n\tld a, 2\n\tld [$C012], a\n\
                \tldh a, [hT0 + 1]\n\tld [$C013], a\nS0_B1:\n\tret\n";
    // `@+7` lands past the `ldh` and the store after it.
    let body = format!("\tld a, [$C030]\n\tcp 1\n\tjr z, @+7\n\tldh a, [hT0 + 1]\n{tail}");
    let on = tracked(&body, ON);
    assert_eq!(count(&on, "ld b, a"), 0, "{on}");
    assert_eq!(on, tracked(&body, OFF));
    // Without the jump the reload comes from B.
    let body = format!("\tld a, [$C030]\n\tcp 1\n\tnop\n\tldh a, [hT0 + 1]\n{tail}");
    let on = tracked(&body, ON);
    assert!(on.contains("\tldh a, [hT0 + 1]\n\tld b, a\n"), "{on}");
    assert!(on.contains("\tld a, b\n\tld [$C013], a\n"), "{on}");
}

/// The contract the liveness of `B` and `C` rests on (patterns.md §1:
/// BC dies at every op boundary): from every LIR block label of every
/// fixture program and example game, on every way, the first instruction
/// that touches `B` or `C` before a call, a return or a jump out writes
/// it. Checked on the rows' text, before the tracker.
#[test]
fn every_lir_label_s_code_writes_b_and_c_before_reading_them() {
    assert!(!crate::asm_corpus::fixture_programs().is_empty());
    let reads = crate::asm_corpus::label_reads();
    assert!(reads.is_empty(), "{}", reads.join("\n"));
}

/// The same of the music app (a folder of files, which the corpus does
/// not build), the program step 4.6 aims at. One shape is allowed:
/// calls.rs ▸ `save_temps` keeps a live temporary across a call as
/// `ld c, a` / `push bc` / `call` / `pop bc`, so `push bc` reads a `B`
/// nothing wrote. That is harmless: the liveness counts the push as a
/// read, so `B` stays live back to the label and no copy feeding it is
/// swept, and the `pop bc` gives back the same `B`, which nothing reads.
#[test]
fn the_music_app_s_lir_labels_write_b_and_c_before_reading_them() {
    let Some(gbcli) = std::env::var_os("LDH_GBCLI").map(std::path::PathBuf::from) else {
        eprintln!("skipped the music app: no gbcli (set LDH_GBCLI)");
        return;
    };
    let at = "../ldh-interp/tests/it/music_app";
    let loaded = ldh::game::load(at, None).unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let checked = ldh::game::check(at, &loaded).unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let (built, reads) = ldh_gb::track_label_reads(|| {
        ldh::build::lower_and_emit(&gbcli, at, &checked, &ldh_opt::Passes::all())
    });
    built.unwrap_or_else(|e| panic!("{at}: {}", e.message));
    let save_temps = |r: &String| r.ends_with(" reads B at `push bc`");
    let (saves, other): (Vec<&String>, Vec<&String>) = reads.iter().partition(|r| save_temps(r));
    assert!(other.is_empty(), "{}", reads.join("\n"));
    // The known shape is still there, so the allowance is not dead.
    assert!(
        !saves.is_empty(),
        "no save_temps break left: drop the allowance"
    );
}

/// The corpus test's check finds a break where one is.
#[test]
fn a_label_whose_code_reads_c_first_breaks_the_contract() {
    let code =
        "\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n\tld a, c\n\tret\nS0_B1:\n\tld c, 1\n\tret\n";
    let (_, reads) = ldh_gb::track_label_reads(|| track_code(code));
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert!(reads[0].contains("S0_B0 reads C"), "{reads:?}");
}

/// `hWide` is `hT0 + 8` (runtime.asm): a store under one name changes the
/// byte the other names, so a register holding it no longer does.
#[test]
fn a_store_to_hwide_forgets_what_ht0_plus_8_held() {
    let body = "\tldh a, [hT0 + 8]\n\tld b, a\n\tld a, 5\n\tldh [hWide + 0], a\n\tld a, 1\n\
                \tld [$C011], a\n\tldh a, [hT0 + 8]\n\tld [$C012], a\n\tret\n";
    for sw in [ON, OFF] {
        let out = tracked(body, sw);
        assert_eq!(count(&out, "ldh a, [hT0 + 8]"), 2, "{out}");
    }
}
