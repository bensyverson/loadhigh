//! Reviewer probes of 7458834c (the forward solver under the register
//! tracker, ldh-gb track/walk.rs; sm83 dataflow.rs).

use ldh_gb::{TrackSwitches as Switches, track_code, track_with};

fn section(body: &str) -> String {
    format!("\nSECTION \"t\", ROMX, BANK[1]\nS0_B0:\n{body}")
}

/// A chain of joins `Pj`, each reached by a forward jump from `Pj-1` and by
/// the fall from `Tj`, where depth-first search meets the chain from its far
/// end (region 0 jumps to the last `P`, and each `P` jumps back to the `T`
/// before the one before it). Reverse postorder then visits the chain
/// backwards, so what `P0` learns (B is not 5) reaches `Pj` only in sweep
/// j + 1. With loops on that needs more than SWEEPS sweeps; the fallback
/// (loops off) has the same chain, since every `P` is reached only by
/// earlier jumps, and walk.rs's `expect("an acyclic graph settles")`
/// panics: a compiler crash on a legal, acyclic-for-the-meet program.
fn chain(n: usize) -> String {
    let mut body = format!("\tjp z, P{n}\nT0:\n\tld b, 5\nP0:\n\tld b, 6\n\tjp nz, P1\n");
    for j in 1..=n {
        body += &format!("T{j}:\n\tld b, 5\nP{j}:\n\tjp nz, T{}\n", j - 1);
        if j < n {
            body += &format!("\tjp nz, P{}\n", j + 1);
        }
    }
    body += "\tld a, b\n\tld [$C020], a\n\tret\n";
    section(&body)
}

#[test]
fn a_short_chain_settles() {
    let out = track_code(&chain(20));
    assert!(out.contains("P20:"), "{out}");
}

#[test]
fn a_chain_longer_than_the_sweep_cap_does_not_panic() {
    let code = chain(80);
    let r = std::panic::catch_unwind(|| track_code(&code));
    assert!(r.is_ok(), "the tracker panicked on an 80-join chain");
    let r = std::panic::catch_unwind(|| {
        track_with(
            Switches {
                meet: true,
                loops: false,
                relations: false,
                hl_steps: false,
                reoffset: false,
                live_flow: false,
                ..Switches::OFF
            },
            || track_code(&code),
        )
    });
    assert!(r.is_ok(), "the tracker panicked with loops off");
}

/// Two copies of one loop, the blocks laid out differently. In `misordered`
/// the region `Ww` (an unconditional `jp`) comes just before the loop's
/// back edge `Pp`, and walk.rs's `successors` gives every region an edge
/// to the next one whether or not it may fall into it, so depth-first
/// search reaches `Pp` from `Ww` before `Qq`, its one real predecessor.
/// `Pp` is then visited before `Qq` every sweep, the head meets a fact a
/// sweep old, and the head's value numbers flip between two namings of
/// the same facts every sweep: no fixpoint in 64 sweeps, and the section
/// is solved again with loops off. The byte `[$C020]` is 1 (and B is 1) on
/// every way into `Hd`, so with loops on its load is `ld a, b`; in
/// `ordered` it is.
fn loop_layout(misordered: bool) -> String {
    let (pp, qq) = (
        "Pp:\n\tld a, [$C012]\n\tjp Hd\n",
        "Qq:\n\tld a, [$C013]\n\tand a\n\tjp z, Pp\nRr:\n\tjp Ww\n",
    );
    let tail = if misordered {
        format!("{pp}{qq}")
    } else {
        format!("{qq}{pp}")
    };
    section(&format!(
        "\tld a, 1\n\tld b, a\n\tld [$C020], a\nHd:\n\tld a, [$C020]\n\tld [$C021], a\n\tld a, [$C010]\n\tand a\n\tjp z, Xx\nYy:\n\tld a, [$C011]\n\tand a\n\tjp z, Qq\n\tjp Ww\nXx:\n\tjp Zz\nWw:\n\tjp Zz\n{tail}Zz:\n\tret\n"
    ))
}

#[test]
fn a_loop_head_meets_its_way_round_whatever_the_block_order() {
    let ordered = track_code(&loop_layout(false));
    assert!(ordered.contains("Hd:\n\tld a, b\n"), "{ordered}");
    let misordered = track_code(&loop_layout(true));
    assert!(misordered.contains("Hd:\n\tld a, b\n"), "{misordered}");
}

fn of_liveness(line: &str, a: bool) -> u8 {
    use ldh_gb::sm83::{Code, Liveness, parse_text};
    let at = |text: String| {
        let c = Code::build(parse_text(&text).0, &std::collections::HashMap::new());
        let i = c
            .items
            .iter()
            .position(|it| it.to_string() == line)
            .expect("the line");
        Liveness::of(&c).live(i, a)
    };
    let to_label = at(format!("S0_B0:\n{line}\nS1_B1:\n\tret\n"));
    let reader = if a { "\tld b, a" } else { "\tadc 1" };
    let to_reader = at(format!(
        "S0_B0:\n{line}\n{reader}\n\tld a, 0\n\tadd 0\nS1_B1:\n\tret\n"
    ));
    match (to_label, to_reader) {
        (true, _) => 2,
        (false, true) => 1,
        (false, false) => 0,
    }
}

/// The backward solver's exact uses against flow.rs's reading, over every
/// mnemonic and operand pair: lists every form the solver calls less live.
#[test]
#[ignore = "pre-release: enumerates every form, 1.8 s"]
fn prerelease_liveness_exact_uses_against_flow_rs() {
    use ldh_gb::sm83::{Item, Use, parse_line};
    let mnemonics = [
        "ld", "ldh", "push", "pop", "add", "adc", "sub", "sbc", "and", "or", "xor", "cp", "inc",
        "dec", "rlca", "rrca", "rla", "rra", "rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl",
        "bit", "res", "set", "jp", "jr", "call", "ret", "reti", "rst", "nop", "halt", "stop", "di",
        "ei", "daa", "cpl", "scf", "ccf",
    ];
    let operands = [
        "a",
        "b",
        "c",
        "d",
        "e",
        "h",
        "l",
        "bc",
        "de",
        "hl",
        "sp",
        "af",
        "[hl]",
        "[hl+]",
        "[hl-]",
        "[bc]",
        "[de]",
        "[c]",
        "[$C123]",
        "[$FF80]",
        "[hT0 + 1]",
        "5",
        "$1234",
        "L_1",
        "sp + 2",
        "nz",
        "z",
        "nc",
        "c",
        "@+3",
        "@",
    ];
    let rank = |u: Use| match u {
        Use::Kills => 0,
        Use::Passes => 1,
        Use::Reads => 2,
    };
    let mut worse = Vec::new();
    for m in mnemonics {
        let mut lines = vec![format!("\t{m}")];
        for x in operands {
            lines.push(format!("\t{m} {x}"));
            for y in operands {
                lines.push(format!("\t{m} {x}, {y}"));
            }
        }
        for line in lines {
            let Item::Insn(_) = parse_line(&line) else {
                continue;
            };
            let Some((fa, ff, _)) = ldh_gb::flow_probe(&line) else {
                continue;
            };
            for (a, flow) in [(true, fa), (false, ff)] {
                let new = of_liveness(&line, a);
                if new < rank(flow) {
                    worse.push(format!(
                        "{line:?} {}: {new} vs {}",
                        if a { "A" } else { "F" },
                        rank(flow)
                    ));
                }
            }
        }
    }
    // Each of these is right by the SM83: `ld hl, sp + e` and `add sp, e`
    // set every flag; `sub a`, `sbc a`, `xor a` do not read A, `cp a`
    // leaves it; a relative jump is followed to its landing (`jp @+3` is
    // the next line, `jr @` never leaves); `halt` and `stop` read neither.
    let sound = |w: &String| {
        w.contains("sp")
            || w.contains('@')
            || w.contains("halt")
            || w.contains("stop")
            || [
                "sub a, a", "sbc a", "sbc a, a", "xor a, a", "cp a", "cp a, a",
            ]
            .iter()
            .any(|f| w.contains(&format!("\\t{f}\"")))
    };
    worse.retain(|w| !sound(w));
    assert!(
        worse.is_empty(),
        "{} forms:\n{}",
        worse.len(),
        worse.join("\n")
    );
}

/// Liveness resolves a jump to a local label by the last label of that
/// name in the section (blocks.rs ▸ `at`), but `.next` under `Fa` and
/// `.next` under `Fb` are two labels. The jump from `Fa` reaches the
/// `.next` that stores A; liveness reads the other, which kills A, so the
/// second A1's shortcut leaves out `ld a, l` and A is stored one short.
/// (No bank-1 section the compiler emits has a local label today.)
#[test]
fn a_jump_to_a_local_label_is_read_at_its_own_scope() {
    let a1 = |k: u8| format!("\tld h, d\n\tld a, e\n\tadd {k}\n\tld l, a\n");
    let body = format!(
        "Fa:\n{}\tld [hl], b\n{}\tjr .next\n\tret\n.next:\n\tld [$C020], a\n\tret\nFb:\n.next:\n\txor a\n\tld [$C021], a\n\tret\n",
        a1(2),
        a1(3)
    );
    let look_ahead = Switches {
        live_flow: false,
        ..Switches::DEFAULT
    };
    let off = track_with(look_ahead, || track_code(&section(&body)));
    assert!(off.contains("\tadd 3\n\tld l, a\n\tjr .next\n"), "{off}");
    // A holds E + 3 at the jump, by A1 or by its shortcut.
    let out = track_code(&section(&body));
    assert!(
        out.contains("\tadd 3\n\tld l, a\n\tjr .next\n")
            || out.contains("\tinc l\n\tld a, l\n\tjr .next\n"),
        "{out}"
    );
}
