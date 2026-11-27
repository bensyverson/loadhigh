//! The typed SM83 table (ldh-gb sm83; leaf OOalPV): its bytes, M-cycles and
//! flag effects against `gbcli opcode`, gbdev's opcode table checked
//! against rgbasm, over every form of every mnemonic; and its A and flag
//! uses and branch classification against flow.rs's hand-written
//! `a_use`, `f_use` and `branches`. The cost figures are checked here and
//! consumed nowhere yet. Skipped, saying so, without gbcli (LDH_GBCLI).

use std::process::Command;

use ldh_gb::sm83::{
    Effects, FLOW_DIVERGENCES, FlagEffect, Insn, Item, Mnemonic, Use, Which, parse_line,
};

fn gbcli() -> Option<std::path::PathBuf> {
    std::env::var_os("LDH_GBCLI").map(Into::into)
}

/// The instruction on `line`, which must parse as one.
pub fn insn(line: &str) -> Insn {
    match parse_line(line) {
        Item::Insn(i) => i,
        other => panic!("{line:?} did not parse as an instruction: {other:?}"),
    }
}

/// Where the table and flow.rs disagree on the instruction on `line`:
/// which answer, and each side's. A branch classification that differs is
/// never allowed, so it panics.
pub fn flow_disagreements(line: &str) -> Vec<Which> {
    let i = insn(line);
    let e = Effects::of(&i).unwrap_or_else(|| panic!("no table row for {line:?}"));
    let (a, f, branches) = ldh_gb::flow_probe(line).expect("an instruction");
    assert_eq!(e.flow.branches(), branches, "branches: {line:?}");
    let mut out = Vec::new();
    if e.a_use() != a {
        out.push(Which::AUse);
    }
    if e.f_use() != f {
        out.push(Which::FUse);
    }
    out
}

/// Whether the allowlist explains the disagreement `which` on `i`.
pub fn explained(which: Which, i: &Insn) -> bool {
    FLOW_DIVERGENCES
        .iter()
        .any(|d| d.which == which && (d.applies)(i))
}

fn flag_string(e: &Effects) -> String {
    e.flags
        .iter()
        .zip("ZNHC".chars())
        .map(|(f, c)| match f {
            FlagEffect::Keep => '-',
            FlagEffect::Result => c,
            FlagEffect::Zero => '0',
            FlagEffect::One => '1',
        })
        .collect()
}

/// gbdev's form text with each placeholder replaced by a value an
/// emitted line could hold, or None for a form that is no instruction
/// (`illegal_d3`, `prefix`).
fn concrete(asm: &str) -> Option<String> {
    if asm.starts_with("illegal") || asm == "prefix" {
        return None;
    }
    let (op, rest) = asm.split_once(' ').unwrap_or((asm, ""));
    if op == "stop" {
        return Some("\tstop".to_owned());
    }
    let rest = rest
        .replace("sp+", "sp + ")
        .replace("[a16]", "[$C123]")
        .replace("[a8]", "[$FF80]")
        .replace("n16", "$1234")
        .replace("n8", "5")
        .replace("e8", if op == "jr" { "L_1" } else { "5" })
        .replace("a16", "L_1");
    Some(format!("\t{op} {rest}").trim_end().to_owned())
}

struct Form {
    asm: String,
    bytes: u64,
    taken: u64,
    not_taken: u64,
    flags: String,
}

fn forms_of(gbcli: &std::path::Path, mnemonic: &str) -> Vec<Form> {
    let out = Command::new(gbcli)
        .args(["opcode", mnemonic, "--json"])
        .output()
        .expect("gbcli opcode");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("gbcli's JSON");
    v["result"]["opcodes"]
        .as_array()
        .unwrap_or_else(|| panic!("no forms of {mnemonic}: {v}"))
        .iter()
        .map(|o| {
            let t = o["t"].as_u64().expect("t");
            let nt = o["t_not_taken"].as_u64().unwrap_or(t);
            Form {
                asm: o["asm"].as_str().expect("asm").to_owned(),
                bytes: o["bytes"].as_u64().expect("bytes"),
                taken: t / 4,
                not_taken: nt / 4,
                flags: o["flags"].as_str().expect("flags").to_owned(),
            }
        })
        .collect()
}

/// Every form gbcli knows, text, bytes, M-cycles taken and not, and flags,
/// is the table's; and the table and flow.rs disagree exactly where the
/// table says why.
#[test]
fn the_table_agrees_with_gbcli_on_every_forms_bytes_cycles_and_flags() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let mut seen = 0;
    let mut used = vec![false; FLOW_DIVERGENCES.len()];
    for m in Mnemonic::ALL {
        for form in forms_of(&gbcli, m.name()) {
            let Some(line) = concrete(&form.asm) else {
                continue;
            };
            let i = insn(&line);
            let e = Effects::of(&i).unwrap_or_else(|| panic!("no row for {:?}", form.asm));
            let at = format!("{:?} as {line:?}", form.asm);
            assert_eq!(u64::from(e.cost.bytes), form.bytes, "bytes: {at}");
            assert_eq!(u64::from(e.cost.taken), form.taken, "taken M: {at}");
            assert_eq!(
                u64::from(e.cost.not_taken),
                form.not_taken,
                "not-taken M: {at}"
            );
            assert_eq!(flag_string(&e), form.flags, "flags: {at}");
            for which in flow_disagreements(&line) {
                let hit = FLOW_DIVERGENCES
                    .iter()
                    .position(|d| d.which == which && (d.applies)(&i));
                let n = hit.unwrap_or_else(|| panic!("unexplained {which:?} disagreement: {at}"));
                used[n] = true;
            }
            seen += 1;
        }
    }
    assert!(seen > 450, "only {seen} forms were checked");
    for (n, u) in used.iter().enumerate() {
        assert!(
            u,
            "divergence {n} ({}) explains nothing",
            FLOW_DIVERGENCES[n].why
        );
    }
}

fn effects(line: &str) -> Effects {
    Effects::of(&insn(line)).expect("a row")
}

fn regs(s: ldh_gb::sm83::RegSet) -> String {
    let mut out: String = ldh_gb::sm83::R8::ALL
        .iter()
        .filter(|r| s.contains(**r))
        .map(|r| r.name())
        .collect();
    if s.has_sp() {
        out.push_str("sp");
    }
    out
}

/// The register reads and writes, which gbcli has no figures for, on
/// hand-checked forms: each is a claim about the hardware.
#[test]
fn the_tables_register_and_memory_effects_hold_on_hand_checked_forms() {
    use ldh_gb::sm83::MemClass::{Abs, High, Hl, Stack};
    let cases: &[(&str, &str, &str, Option<_>, Option<_>)] = &[
        ("\tld a, [hl+]", "hl", "ahl", Some(Hl), None),
        ("\tld [hl-], a", "ahl", "hl", None, Some(Hl)),
        ("\tld [hl], b", "bhl", "", None, Some(Hl)),
        ("\tld h, [hl]", "hl", "h", Some(Hl), None),
        ("\tld a, [$C123]", "", "a", Some(Abs), None),
        ("\tldh [hT0 + 1], a", "a", "", None, Some(High)),
        ("\txor a", "", "a", None, None),
        ("\txor c", "ac", "a", None, None),
        ("\tcp 5", "a", "", None, None),
        ("\tadd a, 5", "a", "a", None, None),
        ("\tadd hl, de", "dehl", "hl", None, None),
        ("\tinc [hl]", "hl", "", Some(Hl), Some(Hl)),
        ("\tinc hl", "hl", "hl", None, None),
        ("\tbit 3, a", "a", "", None, None),
        ("\tset 3, [hl]", "hl", "", Some(Hl), Some(Hl)),
        ("\tpush bc", "bcsp", "sp", None, Some(Stack)),
        ("\tpop af", "sp", "asp", Some(Stack), None),
        ("\tcall z, Foo", "sp", "sp", None, Some(Stack)),
        ("\tjp hl", "hl", "", None, None),
        ("\tld sp, hl", "hl", "sp", None, None),
    ];
    for (line, reads, writes, mr, mw) in cases {
        let e = effects(line);
        assert_eq!(regs(e.reads), *reads, "reads: {line}");
        assert_eq!(regs(e.writes), *writes, "writes: {line}");
        assert_eq!(e.mem_read, *mr, "memory read: {line}");
        assert_eq!(e.mem_write, *mw, "memory write: {line}");
    }
}

/// `xor a` and `sub a` overwrite `A` without reading it, which `a_use`
/// must see as a kill, and `adc`, `sbc`, `rl` and `daa` read the carry.
#[test]
fn kills_and_flag_reads_follow_the_forms() {
    assert_eq!(effects("\txor a").a_use(), Use::Kills);
    assert_eq!(effects("\tsub a").a_use(), Use::Kills);
    assert_eq!(effects("\tsbc a").a_use(), Use::Kills);
    assert_eq!(effects("\tsbc b").a_use(), Use::Reads);
    assert_eq!(effects("\txor c").a_use(), Use::Reads);
    assert_eq!(effects("\tld a, 5").a_use(), Use::Kills);
    assert_eq!(effects("\tld b, a").a_use(), Use::Reads);
    assert_eq!(effects("\tadc 1").f_use(), Use::Reads);
    assert_eq!(effects("\trl b").f_use(), Use::Reads);
    assert_eq!(effects("\trlc b").f_use(), Use::Kills);
    assert_eq!(effects("\tinc b").f_use(), Use::Passes);
    assert_eq!(effects("\tjr z, L_1").f_use(), Use::Reads);
    assert_eq!(effects("\tcp 5").f_use(), Use::Kills);
}

/// A branch condition reads its flag; the cost of a conditional branch
/// differs by whether it is taken.
#[test]
fn a_conditional_branch_reads_its_flag_and_costs_less_not_taken() {
    let e = effects("\tjp nz, L_1");
    assert_eq!(e.flags_read, ldh_gb::sm83::Flags::Z);
    assert_eq!((e.cost.bytes, e.cost.taken, e.cost.not_taken), (3, 4, 3));
    let e = effects("\tret c");
    assert_eq!(e.flags_read, ldh_gb::sm83::Flags::C);
    assert_eq!((e.cost.taken, e.cost.not_taken), (5, 2));
    let e = effects("\tjp L_1");
    assert!(e.flags_read.is_empty() && e.flow.ends_line());
}
