//! Dead stores to the expression temporaries (ldh-gb sm83/temps.rs; leaf
//! Ed4VPL): a store to a byte of hT0..hT7 or hWide that no way on reads
//! before it is overwritten is deleted, behind `Switches::dead_temps`.
//! Every reader must be seen or assumed: a call, a restart, a return,
//! `jp hl`, a jump out of the section, its end and anything not
//! understood read every temporary, and so does any access through a
//! register pair or `[c]`, or by an address that may be one.
//!
//! Each test of a store kept has a control, the same code less what keeps
//! it, that loses the store: so it sees the deletion it guards against.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

// Every way out reads every temporary here, as it did before leaf
// hcT1Nr: these tests end their bodies in `ret` to pin the pass's own
// rules. The contract at returns and jumps between sections
// (`temps_die_at_exits`, on by default) is track_temps_exits.rs's. And
// without Switches::hold_bytes, which would serve the reads that keep a
// store from a copy in B or C, so that the store goes
// (track_hold_bytes.rs).
const ON: Switches = Switches {
    dead_temps: true,
    temps_die_at_exits: false,
    hold_bytes: false,
    ..Switches::DEFAULT
};

const OFF: Switches = Switches {
    dead_temps: false,
    temps_die_at_exits: false,
    hold_bytes: false,
    ..Switches::DEFAULT
};

fn tracked(body: &str, sw: Switches) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    track_with(sw, || track_code(&code))
}

fn count(code: &str, line: &str) -> usize {
    code.lines().filter(|l| *l == line).count()
}

/// The body tracked with the switch on, and how many lines it deleted
/// that the tracker alone keeps. The switch only deletes.
fn run(body: &str) -> (String, usize) {
    let off = tracked(body, OFF);
    let on = tracked(body, ON);
    let n = off.lines().count() - on.lines().count();
    (on, n)
}

/// How many stores the switch deletes from `body`.
fn deleted(body: &str) -> usize {
    run(body).1
}

/// `body` keeps every store, and `control` loses at least one.
fn kept(body: &str, control: &str) {
    assert_eq!(deleted(body), 0, "a store was deleted:\n{}", run(body).0);
    assert!(
        deleted(control) > 0,
        "the control lost no store:\n{}",
        run(control).0
    );
}

/// A store to `hT0 + 1`, `mid`, then another: `mid` must keep the first.
fn kept_across(mid: &str) {
    let with = |m: &str| format!("\tldh [hT0 + 1], a\n{m}\n\tld a, 1\n\tldh [hT0 + 1], a\n\tret\n");
    kept(&with(mid), &with("\tnop"));
}

#[test]
fn a_store_overwritten_before_any_read_is_deleted() {
    // settle's shape: the first store is never read.
    let body = "\tld a, [$C010]\n\tldh [hWide], a\n\tadd 1\n\tldh [hWide], a\n\tret\n";
    let (on, n) = run(body);
    assert_eq!(n, 1, "{on}");
    assert!(
        on.contains("\tld a, [$C010]\n\tadd 1\n\tldh [hWide], a\n\tret"),
        "{on}"
    );
}

#[test]
fn the_default_deletes_dead_temporary_stores() {
    // `jp hl`, not `ret`: by default nothing is live at a return
    // (track_temps_exits.rs), which would take the second store too.
    let code = "\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n\tldh [hT0 + 3], a\n\tld a, 1\n\tldh [hT0 + 3], a\n\tjp hl\n";
    let on = track_code(code);
    assert_eq!(count(&on, "\tldh [hT0 + 3], a"), 1, "{on}");
}

#[test]
fn a_read_between_keeps_the_store() {
    kept_across("\tld a, 2\n\tldh a, [hT0 + 1]\n\tld b, a");
    kept_across("\tld a, 2\n\tld a, [hT0 + 1]\n\tld b, a");
}

#[test]
fn a_16_bit_temporarys_two_bytes_are_separate_places() {
    // The low byte is overwritten unread; the high byte is not.
    let (on, n) =
        run("\tld a, 1\n\tldh [hT0], a\n\tldh [hT0 + 1], a\n\tld a, 2\n\tldh [hT0], a\n\tret\n");
    assert_eq!(n, 1, "{on}");
    assert!(
        on.ends_with("S0_B0:\n\tld a, 1\n\tldh [hT0 + 1], a\n\tld a, 2\n\tldh [hT0], a\n\tret\n"),
        "{on}"
    );
    // Reading the high byte does not keep the low byte's store, and reading
    // the low byte does not keep the high byte's.
    let (on, n) = run(
        "\tldh [hT0], a\n\tld a, 5\n\tldh a, [hT0 + 1]\n\tld b, a\n\tld a, 3\n\tldh [hT0], a\n\tret\n",
    );
    assert_eq!(n, 1, "{on}");
    assert!(on.contains("S0_B0:\n\tld a, 5\n"), "{on}");
    let (on, n) = run(
        "\tldh [hT0 + 1], a\n\tld a, 5\n\tldh a, [hT0]\n\tld b, a\n\tld a, 3\n\tldh [hT0 + 1], a\n\tret\n",
    );
    assert_eq!(n, 1, "{on}");
    assert!(on.contains("S0_B0:\n\tld a, 5\n"), "{on}");
}

#[test]
fn hwide_is_the_ninth_byte_of_ht0_and_hwide_plus_0_is_hwide() {
    assert_eq!(
        deleted("\tldh [hT0 + 8], a\n\tld a, 1\n\tldh [hWide], a\n\tret\n"),
        1
    );
    assert_eq!(
        deleted("\tldh [hWide + 0], a\n\tld a, 1\n\tldh [hWide], a\n\tret\n"),
        1
    );
    assert_eq!(
        deleted("\tldh [hT0 + 11], a\n\tld a, 1\n\tldh [hWide + 3], a\n\tret\n"),
        1
    );
    kept(
        "\tldh [hWide], a\n\tld a, 2\n\tldh a, [hT0 + 8]\n\tld b, a\n\tld a, 1\n\tldh [hWide], a\n\tret\n",
        "\tldh [hWide], a\n\tld a, 2\n\tldh a, [hT0 + 7]\n\tld b, a\n\tld a, 1\n\tldh [hWide], a\n\tret\n",
    );
    kept(
        "\tldh [hT0 + 9], a\n\tld a, 2\n\tldh a, [hWide + 1]\n\tld b, a\n\tld a, 1\n\tldh [hT0 + 9], a\n\tret\n",
        "\tldh [hT0 + 9], a\n\tld a, 2\n\tldh a, [hWide + 2]\n\tld b, a\n\tld a, 1\n\tldh [hT0 + 9], a\n\tret\n",
    );
}

#[test]
fn the_absolute_spelling_is_a_temporary_store_too() {
    let (on, n) = run("\tld [hT0 + 2], a\n\tld a, 1\n\tldh [hT0 + 2], a\n\tret\n");
    assert_eq!(n, 1, "{on}");
    assert_eq!(count(&on, "\tld [hT0 + 2], a"), 0, "{on}");
}

#[test]
fn a_call_or_restart_between_reads_every_temporary() {
    // The callee may read it: an `on hit` handler, a wide compare's or a
    // division's routine.
    let with = |m: &str| format!("\tldh [hT0 + 6], a\n{m}\n\tld a, 1\n\tldh [hT0 + 6], a\n\tret\n");
    kept(&with("\tcall Hit"), &with("\tnop"));
    kept(&with("\tcall z, Far12"), &with("\tnop"));
    kept(&with("\trst $08"), &with("\tnop"));
}

#[test]
fn every_way_out_reads_every_temporary() {
    // A return, `jp hl`, a jump out of the section and the section's end:
    // the runtime and other sections are not seen. The control overwrites
    // the store before the way out.
    let over = "\tld a, 9\n\tldh [hT0], a\n";
    for out in [
        "\tret\n",
        "\treti\n",
        "\tjp hl\n",
        "\tjp MainLoop\n",
        "\tld a, 1\n",
    ] {
        kept(
            &format!("\tldh [hT0], a\n{out}"),
            &format!("\tldh [hT0], a\n{over}{out}"),
        );
    }
    for out in ["\tret z\n", "\tjr nz, Elsewhere\n", "\tjp c, Elsewhere\n"] {
        kept(
            &format!("\tldh [hT0], a\n{out}\tld a, 1\n\tldh [hT0], a\n\tret\n"),
            "\tldh [hT0], a\n\tnop\n\tld a, 1\n\tldh [hT0], a\n\tret\n",
        );
    }
}

#[test]
fn a_store_the_runtime_reads_is_kept() {
    // sprites.asm reads hT0..hT5 after its own stores; a section's store
    // before a jump or call into the runtime is the runtime's to read.
    kept(
        "\tldh [hT0 + 4], a\n\tjp ObjActor\n",
        "\tldh [hT0 + 4], a\n\tld a, 1\n\tldh [hT0 + 4], a\n\tjp ObjActor\n",
    );
    kept(
        "\tld a, 3\n\tldh [hT0 + 4], a\n\tcall ObjAxis\n\tld a, 0\n\tldh [hT0 + 4], a\n\tret\n",
        "\tld a, 3\n\tldh [hT0 + 4], a\n\tnop\n\tld a, 0\n\tldh [hT0 + 4], a\n\tret\n",
    );
}

#[test]
fn an_access_through_a_register_pair_or_c_may_read_every_temporary() {
    for mid in [
        "\tld a, [hl]",
        "\tld [hl], a",
        "\tld b, [hl]",
        "\tld a, [hl+]",
        "\tld [hl-], a",
        "\tinc [hl]",
        "\tsrl [hl]",
        "\tld [hl], 3",
        "\tld a, [de]",
        "\tld [bc], a",
        "\tldh a, [c]",
        "\tldh [c], a",
        // HL at a temporary's address, then a store through it.
        "\tld hl, hT0 + 1\n\tld [hl], b",
    ] {
        kept_across(mid);
    }
}

#[test]
fn an_address_that_may_be_a_temporary_reads_every_one() {
    for mid in [
        // A number in the high page.
        "\tldh a, [$FF91]",
        "\tld a, [$FF91]",
        "\tldh a, [$91]",
        // A temporary past its bytes, or written another way.
        "\tldh a, [hT0 + 12]",
        "\tldh a, [hWide + 4]",
        "\tldh a, [hT0+1]",
        "\tldh a, [hT0 + 1 + 0]",
        "\tldh a, [LOW(hT0)]",
        // Another label stepped past its own storage may reach one.
        "\tldh a, [hTickReady + 1]",
        "\tld a, [hMapX + 2]",
        // Two bytes of `sp` to a temporary.
        "\tld [hT0], sp",
    ] {
        kept_across(mid);
    }
}

#[test]
fn an_address_that_is_no_temporary_does_not_keep_the_store() {
    for mid in [
        "\tld a, [$C010]",
        "\tld [$C011], a",
        "\tldh a, [$44]",
        "\tldh a, [rLY]",
        "\tldh a, [hHeld]",
        "\tld a, [wNextScene]",
        "\tpush bc",
        "\tpop bc",
    ] {
        let body = format!("\tldh [hT0 + 1], a\n{mid}\n\tld a, 1\n\tldh [hT0 + 1], a\n\tret\n");
        assert_eq!(deleted(&body), 1, "{mid}");
    }
}

#[test]
fn anything_not_understood_reads_every_temporary() {
    for mid in ["\tdb $76", "\tSOME_MACRO 3", "\tld  a, 3"] {
        kept_across(mid);
    }
}

#[test]
fn a_read_on_one_branch_keeps_the_store() {
    // On the fall-through only.
    kept(
        "\tldh [hT0], a\n\tcp 1\n\tjr z, S0_B2\n\tld a, 4\n\tldh a, [hT0]\n\tld b, a\nS0_B2:\n\tld a, 2\n\tldh [hT0], a\n\tret\n",
        "\tldh [hT0], a\n\tcp 1\n\tjr z, S0_B2\n\tld a, 4\n\tld a, [$C030]\n\tld b, a\nS0_B2:\n\tld a, 2\n\tldh [hT0], a\n\tret\n",
    );
    // On the jump's way only.
    kept(
        "\tldh [hT0], a\n\tcp 1\n\tjp nz, S0_B2\n\tld a, 2\n\tldh [hT0], a\n\tret\nS0_B2:\n\tld a, 4\n\tldh a, [hT0]\n\tld b, a\n\tld a, 2\n\tldh [hT0], a\n\tret\n",
        "\tldh [hT0], a\n\tcp 1\n\tjp nz, S0_B2\n\tld a, 2\n\tldh [hT0], a\n\tret\nS0_B2:\n\tld a, 4\n\tld b, a\n\tld a, 2\n\tldh [hT0], a\n\tret\n",
    );
}

#[test]
fn an_overwrite_on_one_branch_only_keeps_the_store() {
    kept(
        "\tldh [hT0], a\n\tcp 1\n\tjr z, S0_B2\n\tld a, 2\n\tldh [hT0], a\nS0_B2:\n\tret\n",
        "\tldh [hT0], a\n\tcp 1\n\tjr z, S0_B2\n\tld a, 2\nS0_B2:\n\tld a, 2\n\tldh [hT0], a\n\tret\n",
    );
}

#[test]
fn an_overwrite_on_every_branch_deletes_the_store() {
    let (on, n) = run(
        "\tldh [hT0], a\n\tcp 1\n\tjr z, S0_B2\n\tld a, 2\n\tldh [hT0], a\n\tret\nS0_B2:\n\tld a, 3\n\tldh [hT0], a\n\tret\n",
    );
    assert_eq!(n, 1, "{on}");
    assert!(on.contains("S0_B0:\n\tcp 1\n"), "{on}");
}

#[test]
fn a_read_round_a_loop_keeps_the_store() {
    // The store before the loop and the one inside it are both read at the
    // loop's head, the second a turn later. The control reads nothing at
    // the head, so the first store is dead.
    for head in ["S0_B1", "Lp1"] {
        kept(
            &format!(
                "\tldh [hT0], a\n\tld c, 3\n{head}:\n\tldh a, [hT0]\n\tadd 1\n\tldh [hT0], a\n\tdec c\n\tjr nz, {head}\n\tld a, 0\n\tldh [hT0], a\n\tret\n"
            ),
            &format!(
                "\tldh [hT0], a\n\tld c, 3\n{head}:\n\tld a, c\n\tadd 1\n\tldh [hT0], a\n\tdec c\n\tjr nz, {head}\n\tld a, 0\n\tldh [hT0], a\n\tret\n"
            ),
        );
    }
}

#[test]
fn a_read_after_the_loop_keeps_the_store_a_turn_may_skip() {
    // The loop's store is on one branch of its body, so the store before
    // the loop may reach the read after it.
    kept(
        "\tldh [hT0], a\n\tld c, 3\nS0_B1:\n\tld a, c\n\tcp 2\n\tjr z, S0_B2\n\tldh [hT0], a\nS0_B2:\n\tdec c\n\tjr nz, S0_B1\n\tld a, 0\n\tldh a, [hT0]\n\tld b, a\n\tld a, 0\n\tldh [hT0], a\n\tret\n",
        "\tldh [hT0], a\n\tld c, 3\nS0_B1:\n\tld a, c\n\tcp 2\n\tnop\n\tldh [hT0], a\nS0_B2:\n\tdec c\n\tjr nz, S0_B1\n\tld a, 0\n\tldh a, [hT0]\n\tld b, a\n\tld a, 0\n\tldh [hT0], a\n\tret\n",
    );
}

#[test]
fn a_store_a_relative_jump_reaches_over_is_kept() {
    // Deleting it would move the jump's landing; one before the jump is
    // not in its reach.
    kept(
        "\tcp 1\n\tjr z, @+4\n\tldh [hT0], a\n\tld a, 1\n\tldh [hT0], a\n\tret\n",
        "\tldh [hT0], a\n\tcp 1\n\tjr z, @+4\n\tld a, 1\n\tldh [hT0], a\n\tret\n",
    );
}

#[test]
fn only_the_scripts_and_routines_sections_change() {
    let code = "\nSECTION \"r\", ROM0\nX:\n\tldh [hT0], a\n\tld a, 1\n\tldh [hT0], a\n\tret\n";
    assert_eq!(track_with(ON, || track_code(code)), code);
    // The control: the same in bank 1 loses the store.
    let bank1 = code.replace("ROM0", "ROMX, BANK[1]");
    assert_ne!(track_with(ON, || track_code(&bank1)), bank1);
}

/// What the rules above rest on in the runtime's text: hWide follows
/// hT0's eight bytes in one section, and no constant names a
/// temporary's address, so a bare symbol other than hT0 and hWide is
/// never one. A store only the runtime's code reads would be kept anyway
/// (every way into the runtime reads every temporary).
#[test]
fn the_runtime_lays_out_the_temporaries_and_aliases_none() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ldh-gb/src");
    let runtime = std::fs::read_to_string(src.join("runtime.asm")).unwrap();
    assert!(
        runtime.contains("\nhT0:: ds 8 ") && runtime.contains("\nhWide:: ds 4 "),
        "runtime.asm's temporaries changed shape"
    );
    let at = runtime.find("\nhT0:: ds 8 ").unwrap();
    let next = runtime[at + 1..].find('\n').unwrap() + at + 2;
    assert!(
        runtime[next..].starts_with("hWide:: ds 4 "),
        "hWide no longer follows hT0"
    );
    let mut files = Vec::new();
    let mut dirs = vec![src];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "asm" || x == "inc") {
                files.push(p);
            }
        }
    }
    assert!(files.len() > 40, "{files:?}");
    for f in files {
        for line in std::fs::read_to_string(&f).unwrap().lines() {
            let code = line.split(';').next().unwrap_or_default();
            let lower = code.to_ascii_lowercase();
            if !(lower.contains(" equ ") || lower.contains(" = ") || lower.contains("equs")) {
                continue;
            }
            let high = lower
                .split(|c: char| !c.is_ascii_hexdigit() && c != '$')
                .any(|w| {
                    w.strip_prefix("$ff")
                        .and_then(|h| u8::from_str_radix(h, 16).ok())
                        .is_some_and(|b| (0x80..0xFF).contains(&b) && w.len() == 5)
                });
            assert!(
                !high && !code.contains("hT0") && !code.contains("hWide"),
                "{}: {line}",
                f.display()
            );
        }
    }
}
