//! Step 4.6a (leaf apJsSU; ldh-gb track/region.rs and track/hold.rs): with
//! `Switches::hold_de`, a pointer cell another pointer takes `HL` from is
//! held in `DE` within a call-free region: `push de` / `ld d, h` /
//! `ld e, l` after its first prologue there, `pop de` before every way
//! out, its bytes read as `ld a, [de]` after stepping `DE`, and its other
//! prologues A1s from `DE`. A region whose `DE` nothing reads is swept
//! away. Each test also runs with the switch off.

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

const ON: Switches = Switches {
    hold_de: true,
    ..Switches::DEFAULT
};
const OFF: Switches = Switches {
    hold_de: false,
    ..Switches::DEFAULT
};

/// The source record's pointer cell and the destination's, both of
/// pointees that may cross a page.
const SRC: u16 = 0xCC10;
const DST: u16 = 0xCC00;
/// A source whose pointee stays on its page.
const FLAT: u16 = 0xCC12;

fn tracked(body: &str, sw: Switches) -> String {
    let code = format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}");
    track_with(sw, || track_code(&code))
}

/// `rarg`'s prologue for offset `k` of the pointer in `cell`.
fn prologue(cell: u16, k: u8) -> String {
    let head = format!("\tld hl, ${cell:04X}\n\tld a, [hl+]\n\tld h, [hl]\n");
    match (k, cell == FLAT) {
        (0, _) => format!("{head}\tld l, a\n"),
        (_, true) => format!("{head}\tadd {k}\n\tld l, a\n"),
        (_, false) => format!("{head}\tadd {k}\n\tld l, a\n\tjr nc, @+3\n\tinc h\n"),
    }
}

/// `t.f = inst.f` as the rows write it: the byte at `from` of `src`'s
/// pointee to the byte at `to` of `DST`'s.
fn copy_from(src: u16, from: u8, to: u8) -> String {
    format!(
        "{}\tld a, [hl]\n\tld c, a\n{}\tld [hl], c\n",
        prologue(src, from),
        prologue(DST, to)
    )
}

fn copy(from: u8, to: u8) -> String {
    copy_from(SRC, from, to)
}

/// The end of a routine whose flags and `A` nothing reads.
const END: &str = "\txor a\n\tret\n";

fn count(code: &str, line: &str) -> usize {
    code.matches(&format!("\t{line}\n")).count()
}

/// Every `push de` is matched by a `pop de` before the next stack access,
/// call or return, reading the text in order.
fn balanced(code: &str) -> bool {
    let mut held = false;
    for line in code.lines().map(str::trim) {
        match line {
            "push de" if !held => held = true,
            "pop de" if held => held = false,
            "push de" | "pop de" => return false,
            _ if held
                && (line.starts_with("push")
                    || line.starts_with("pop")
                    || line.starts_with("call")
                    || line.starts_with("ret")) =>
            {
                return false;
            }
            _ => {}
        }
    }
    !held
}

#[test]
fn a_copy_between_two_pointers_reads_its_source_through_de() {
    let body = format!(
        "{}{}{}{}{}{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22),
        copy(5, 23),
        copy(4, 24)
    );
    let on = tracked(&body, ON);
    assert_eq!(count(&on, "push de"), 1, "{on}");
    assert_eq!(count(&on, "pop de"), 1, "{on}");
    assert!(on.contains("\txor a\n\tpop de\n\tret\n"), "{on}");
    assert!(
        on.contains("\tld l, a\n\tpush de\n\tld d, h\n\tld e, l\n\tld a, [hl]\n"),
        "{on}"
    );
    assert_eq!(count(&on, "ld a, [de]"), 4, "{on}");
    assert_eq!(count(&on, &format!("ld hl, ${SRC:04X}")), 1, "{on}");
    assert_eq!(count(&on, &format!("ld hl, ${DST:04X}")), 1, "{on}");
    assert!(
        on.contains("\tinc de\n\tld a, [de]\n\tld c, a\n\tinc hl\n\tld [hl], c\n"),
        "{on}"
    );
    assert!(
        on.contains("\tinc de\n\tinc de\n\tinc de\n\tld a, [de]\n"),
        "{on}"
    );
    assert!(on.contains("\tdec de\n\tld a, [de]\n"), "{on}");
    assert!(balanced(&on), "{on}");
    let off = tracked(&body, OFF);
    assert_eq!(count(&off, "push de"), 0, "{off}");
    assert_eq!(count(&off, &format!("ld hl, ${SRC:04X}")), 5, "{off}");
}

/// A call ends the region: `pop de` before it, and a new region after it.
#[test]
fn a_call_mid_region_pops_before_the_call() {
    let body = format!(
        "{}{}\tcall Foo\n{}{}{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22),
        copy(3, 23)
    );
    let on = tracked(&body, ON);
    assert!(on.contains("\tld [hl], c\n\tpop de\n\tcall Foo\n"), "{on}");
    assert_eq!(count(&on, "push de"), 2, "{on}");
    assert_eq!(count(&on, "pop de"), 2, "{on}");
    assert_eq!(count(&on, "ld a, [de]"), 2, "{on}");
    assert!(balanced(&on), "{on}");
    assert_eq!(count(&tracked(&body, OFF), "push de"), 0);
}

/// F1's saved base (`pop hl` / `push hl`) reads the stack's top, so no
/// pushed `DE` may lie over it: the region ends before it.
#[test]
fn saved_hl_ends_the_region_before_it() {
    let saved =
        "\tpop hl\n\tpush hl\n\tld a, l\n\tadd 3\n\tld l, a\n\tld a, [hl]\n\tld [$C000], a\n";
    let body = format!("{}{}{saved}{}{END}", copy(0, 20), copy(1, 21), copy(2, 22));
    let on = tracked(&body, ON);
    assert!(on.contains("\tld [hl], c\n\tpop de\n\tpop hl\n"), "{on}");
    assert_eq!(count(&on, "push de"), 1, "{on}");
    assert_eq!(count(&on, "ld a, [de]"), 1, "{on}");
    assert!(balanced(&on), "{on}");
    assert_eq!(count(&tracked(&body, OFF), "push de"), 0);
}

/// A label a jump from before the region reaches is a second way in: the
/// region ends with `pop de` where it falls into it, and another may
/// begin after it.
#[test]
fn a_second_way_in_ends_the_region_before_the_join() {
    let body = format!(
        "\tld a, [$C000]\n\tand a\n\tjp z, S0_B2\nS0_B1:\n{}{}{}S0_B2:\n{}{}{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22),
        copy(3, 23),
        copy(4, 24)
    );
    let on = tracked(&body, ON);
    assert!(on.contains("\tld [hl], c\n\tpop de\nS0_B2:\n"), "{on}");
    assert_eq!(count(&on, "push de"), 2, "{on}");
    assert_eq!(count(&on, "pop de"), 2, "{on}");
    assert!(balanced(&on), "{on}");
    assert_eq!(count(&tracked(&body, OFF), "push de"), 0);
}

/// The text from `from` to `to`.
fn between<'a>(code: &'a str, from: &str, to: &str) -> &'a str {
    let at = code.find(from).expect("the start") + from.len();
    let end = at + code[at..].find(to).expect("the end");
    &code[at..end]
}

/// A loop whose back edge returns to the block a region begins in would
/// push again on every pass: a region that begins at the loop's first
/// copy does not form, and one that begins at its second pops before the
/// back edge.
#[test]
fn a_back_edge_to_the_entry_forms_no_region() {
    let body = format!(
        "\tld b, 3\nS0_B1:\n{}{}{}\tdec b\n\tjr nz, S0_B1\n{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22)
    );
    let on = tracked(&body, ON);
    let lp = between(&on, "S0_B1:\n", "\tjr nz, S0_B1\n");
    assert_eq!(count(lp, "push de"), count(lp, "pop de"), "{on}");
    assert!(
        !on.contains(&format!("{}\tpush de\n", prologue(SRC, 0))),
        "{on}"
    );
    assert!(on.contains("\tdec b\n\tpop de\n\tjr nz, S0_B1\n"), "{on}");
    // With the loop's head after the first copy, the region holds the
    // source from before the loop, and pops after it. (A label within
    // three instructions of a `jr nc, @+3` may be where it lands: the
    // count's load keeps the head out of its reach.)
    let ahead = format!(
        "{}\tld b, 3\nS0_B1:\n{}\tdec b\n\tjr nz, S0_B1\n{END}",
        copy(0, 20),
        copy(0, 21)
    );
    let on = tracked(&ahead, ON);
    assert_eq!(count(&on, "push de"), 1, "{on}");
    assert_eq!(count(&on, "ld a, [de]"), 1, "{on}");
    let lp = between(&on, "S0_B1:\n", "\tjr nz, S0_B1\n");
    assert_eq!(count(lp, "push de") + count(lp, "pop de"), 0, "{on}");
    assert!(on.contains("\tjr nz, S0_B1\n\txor a\n\tpop de\n"), "{on}");
    assert!(balanced(&on), "{on}");
    assert_eq!(count(&tracked(&body, OFF), "push de"), 0);
}

/// A1 of the owner's field reads `D`: the region ends before it, so the
/// owner's base is back in `DE` when it is read.
#[test]
fn a_read_of_d_or_e_ends_the_region_before_it() {
    let a1 = "\tld h, d\n\tld a, e\n\tadd 4\n\tld l, a\n\tld a, [hl]\n\tld [$C000], a\n";
    let body = format!(
        "{}{}{}{a1}{}{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22),
        copy(3, 23)
    );
    let on = tracked(&body, ON);
    assert!(on.contains("\tld [hl], c\n\tpop de\n\tld h, d\n"), "{on}");
    assert!(balanced(&on), "{on}");
    let e_read = body.replace(a1, "\tld a, e\n\tld [$C000], a\n");
    let on = tracked(&e_read, ON);
    assert!(on.contains("\tld [hl], c\n\tpop de\n\tld a, e\n"), "{on}");
    assert!(balanced(&on), "{on}");
    assert_eq!(count(&tracked(&body, OFF), "push de"), 0);
}

/// `DE` steps by `inc de` where the pointee may cross a page, and by
/// `inc e` where the flat form promises it stays on one, as far as the
/// prologues have named; a far step adds to `E`.
#[test]
fn de_steps_by_inc_de_for_a_wide_pointer_and_inc_e_for_a_flat_one() {
    let wide = tracked(
        &format!("{}{}{}{END}", copy(2, 20), copy(3, 21), copy(40, 22)),
        ON,
    );
    assert!(wide.contains("\tinc de\n\tld a, [de]\n"), "{wide}");
    assert!(
        wide.contains("\tld a, e\n\tadd 37\n\tld e, a\n\tjr nc, @+3\n\tinc d\n\tld a, [de]\n"),
        "{wide}"
    );
    assert!(!wide.contains("\tinc e\n"), "{wide}");
    let flat = tracked(
        &format!(
            "{}{}{}{}{END}",
            copy_from(FLAT, 2, 20),
            copy_from(FLAT, 3, 21),
            copy_from(FLAT, 1, 22),
            copy_from(FLAT, 30, 23)
        ),
        ON,
    );
    assert!(flat.contains("\tinc e\n\tld a, [de]\n"), "{flat}");
    assert!(flat.contains("\tdec e\n\tdec e\n\tld a, [de]\n"), "{flat}");
    assert!(
        flat.contains("\tld a, e\n\tadd 29\n\tld e, a\n\tld a, [de]\n"),
        "{flat}"
    );
    assert!(!flat.contains("\tinc de\n"), "{flat}");
    assert!(balanced(&flat), "{flat}");
    assert_eq!(
        count(
            &tracked(&format!("{}{}{END}", copy(2, 20), copy(3, 21)), OFF),
            "push de"
        ),
        0
    );
}

/// A store to the held pointer's cell forgets `DE`: the source's next
/// prologues stay.
#[test]
fn a_store_to_the_cell_forgets_de() {
    let body = format!(
        "{}{}\tld a, 7\n\tld [${:04X}], a\n{}{}{END}",
        copy(0, 20),
        copy(1, 21),
        SRC + 1,
        copy(2, 22),
        copy(3, 23)
    );
    let on = tracked(&body, ON);
    assert_eq!(count(&on, "ld a, [de]"), 1, "{on}");
    assert_eq!(count(&on, &format!("ld hl, ${SRC:04X}")), 3, "{on}");
    let after = on.split("\tld [$CC11], a\n").nth(1).expect("the store");
    assert!(after.starts_with(&format!("\tld hl, ${SRC:04X}\n")), "{on}");
    assert!(balanced(&on), "{on}");
    assert_eq!(count(&tracked(&body, OFF), "push de"), 0);
}

/// Where the tracker reads `DE` nowhere, the region goes: with the meet
/// off, every label forgets the pointer, and a store to the cell right
/// after the entry does too.
#[test]
fn a_region_whose_de_nothing_reads_is_swept() {
    let body = format!(
        "{}\tld a, [$C000]\n\tand a\n\tjr z, S0_B1\n\tld [$C001], a\nS0_B1:\n{}{}{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22)
    );
    let met = tracked(&body, ON);
    assert_eq!(count(&met, "push de"), 1, "{met}");
    assert_eq!(count(&met, "ld a, [de]"), 2, "{met}");
    let unmet = tracked(&body, Switches { meet: false, ..ON });
    assert_eq!(count(&unmet, "push de"), 0, "{unmet}");
    assert_eq!(count(&unmet, "pop de"), 0, "{unmet}");
    assert!(!unmet.contains("\tld d, h\n"), "{unmet}");
    assert_eq!(
        unmet,
        tracked(&body, Switches { meet: false, ..OFF }),
        "swept, the text is the tracker's without the switch"
    );
    let stored = format!(
        "{}\tld a, 7\n\tld [${SRC:04X}], a\n{}{}{END}",
        copy(0, 20),
        copy(1, 21),
        copy(2, 22)
    );
    let on = tracked(&stored, ON);
    assert_eq!(count(&on, "push de"), 0, "{on}");
    assert_eq!(on, tracked(&stored, OFF));
}

/// The held pointer's other prologues, where a byte is not just loaded,
/// are A1s from `DE`: exact where `DE` has not moved, so `A` and the
/// flags are the prologue's.
#[test]
fn a_prologue_for_the_held_pointer_is_an_a1_from_de() {
    let body = format!(
        "{}{}\tinc [hl]\n{}\tinc [hl]\n{}{END}",
        copy(0, 20),
        prologue(SRC, 6),
        prologue(DST, 30),
        prologue(SRC, 0)
    );
    let on = tracked(&body, ON);
    assert!(
        on.contains(
            "\tld h, d\n\tld a, e\n\tadd 6\n\tld l, a\n\tjr nc, @+3\n\tinc h\n\tinc [hl]\n"
        ),
        "{on}"
    );
    assert_eq!(count(&on, &format!("ld hl, ${SRC:04X}")), 1, "{on}");
    assert!(balanced(&on), "{on}");
    let off = tracked(&body, OFF);
    assert_eq!(count(&off, &format!("ld hl, ${SRC:04X}")), 3, "{off}");
}

/// The plant guesses that a join loses `HL`'s pointer, where the meet
/// keeps it: the region's one read through `DE`, an A1, saves 5 M
/// against its 9, so it is planted again without it. Two such reads pay.
#[test]
fn a_region_whose_reads_do_not_pay_is_not_planted() {
    let head = format!(
        "{}\tld a, [hl]\n\tld [$C003], a\n\tld a, [$C000]\n\tand a\n\tjr z, S0_B1\n\tld [$C001], a\nS0_B1:\n{}\tld a, [hl]\n\tld [$C002], a\n{}\tld a, [hl]\n\tld c, a\n{}\tinc [hl]\n",
        prologue(SRC, 0),
        prologue(SRC, 1),
        prologue(DST, 21),
        prologue(SRC, 6)
    );
    let one = format!("{head}{END}");
    let on = tracked(&one, ON);
    assert_eq!(count(&on, "push de"), 0, "{on}");
    assert_eq!(on, tracked(&one, OFF));
    let two = format!(
        "{head}{}\tinc [hl]\n{}\tinc [hl]\n{END}",
        prologue(DST, 22),
        prologue(SRC, 7)
    );
    let on = tracked(&two, ON);
    assert_eq!(count(&on, "push de"), 1, "{on}");
    assert_eq!(count(&on, "ld h, d"), 2, "{on}");
    assert!(balanced(&on), "{on}");
}
