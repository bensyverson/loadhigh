//! Rulings ▸ Seventieth round 1 and 3, in both checkers.
//!
//! 1. `use` is per file: a file that names a std module, or a name a
//!    `use m { x }` brings, without its own `use` is D-UNKNOWN-NAME, fixed
//!    by adding the `use`, even when another file of the game has it.
//! 3. A read of a write-only register (NR13, NR23, NR33, NR31, NR41, which
//!    read back $FF) is D-REGISTER-WRITE-ONLY; writes stay legal, and a
//!    compound assignment, which reads, is refused.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};
use ldh_diag::Diagnostic;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors.
fn today(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    ldh_check::check(&parses(files))
        .diagnostics
        .into_iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .collect()
}

/// Each as `file:line CODE message | remedy`.
fn shown(d: &[Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.file,
                d.primary.line,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn probe(files: &[(&str, &str)]) -> ProgramProbe {
    elaborated(&parses(files))
}

/// The elaborator's own errors and the resolver's, each `CODE message`
/// (with ` | remedy` where the elaborator's own carries one), and its
/// defects marked `DEFECT`.
fn core(files: &[(&str, &str)]) -> Vec<String> {
    let p = probe(files);
    p.diags
        .iter()
        .map(|d| match d.split_once(" [") {
            Some((code, rest)) => {
                let rest = rest.split_once("] ").map_or(rest, |(_, r)| r);
                format!("{code} {rest}")
            }
            None => d.clone(),
        })
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

#[track_caller]
fn clean(files: &[(&str, &str)]) {
    assert_eq!(
        shown(&today(files)),
        Vec::<String>::new(),
        "today: {files:?}"
    );
    assert_eq!(core(files), Vec::<String>::new(), "core: {files:?}");
}

// ---- 1. `use` is per file ------------------------------------------------

const REG_USED: &str = "use std.hw.gb.reg\nproc p() {\n  reg.scx = 1\n}\n";

/// `b`, beside a file that uses std.hw.gb.reg: one D-UNKNOWN-NAME at `b`'s
/// `name`, whose fix inserts `line` at `b`'s start, in today's checker; one
/// D-UNKNOWN-NAME and no defect in the elaborator.
#[track_caller]
fn missing_use(a: &str, b: &str, name: &str, line: &str) {
    let files = [("a.ldh", a), ("b.ldh", b)];
    let d = today(&files);
    assert_eq!(
        shown(&d),
        [format!(
            "b.ldh:2 D-UNKNOWN-NAME {name} is not declared \
             | add {line} to this file: a use reaches only its own file"
        )],
        "{b}"
    );
    assert_eq!(d[0].fixes.len(), 1, "{:?}", d[0].fixes);
    let fix = &d[0].fixes[0];
    assert_eq!(
        (fix.span.file.as_str(), fix.span.start, fix.span.end),
        ("b.ldh", 0, 0)
    );
    assert_eq!(fix.replacement, format!("{line}\n"));
    assert_eq!(
        core(&files),
        [format!("D-UNKNOWN-NAME {name} is not declared")],
        "{b}"
    );
}

#[test]
fn a_register_in_a_file_without_its_use_is_unknown() {
    for stmt in ["reg.scx = 1", "reg.scx += 1", "let x: u8 = reg.ly"] {
        missing_use(
            REG_USED,
            &format!("proc q() {{\n  {stmt}\n}}\n"),
            "reg",
            "use std.hw.gb.reg",
        );
    }
}

#[test]
fn a_module_constant_in_a_file_without_its_use_is_unknown() {
    missing_use(
        "use std.sound\nvar k: u8 = sound.P1\n",
        "proc q() {\n  let x = sound.P2\n}\n",
        "sound",
        "use std.sound",
    );
}

#[test]
fn a_module_call_in_a_file_without_its_use_is_unknown() {
    missing_use(
        "use std.sound\nvar k: u16 = sound.pitch(1)\n",
        "proc q() {\n  let x = sound.pitch(2)\n}\n",
        "sound",
        "use std.sound",
    );
}

#[test]
fn an_imported_name_in_a_file_without_its_use_is_unknown() {
    missing_use(
        "use std.hw.gb.reg { scx }\nproc p() {\n  scx = 1\n}\n",
        "proc q() {\n  scx = 2\n}\n",
        "scx",
        "use std.hw.gb.reg { scx }",
    );
}

#[test]
fn a_file_with_no_use_anywhere_gets_the_same_fix() {
    let files = [("t.ldh", "proc q() {\n  reg.scx = 1\n}\n")];
    let d = today(&files);
    assert_eq!(
        shown(&d),
        ["t.ldh:2 D-UNKNOWN-NAME reg is not declared \
          | add use std.hw.gb.reg to this file: a use reaches only its own file"]
    );
    assert_eq!(d[0].fixes[0].replacement, "use std.hw.gb.reg\n");
}

#[test]
fn each_file_with_its_own_use_checks() {
    clean(&[
        ("a.ldh", REG_USED),
        (
            "b.ldh",
            "use std.hw.gb.reg\nproc q() {\n  reg.scy = reg.scx\n}\n",
        ),
    ]);
    clean(&[
        (
            "a.ldh",
            "use std.hw.gb.reg { scx }\nproc p() {\n  scx = 1\n}\n",
        ),
        (
            "b.ldh",
            "use std.hw.gb.reg { scx }\nproc q() {\n  scx = 2\n}\n",
        ),
    ]);
}

#[test]
fn a_file_that_names_no_module_needs_no_use() {
    clean(&[
        ("a.ldh", REG_USED),
        ("b.ldh", "var k: u8 = 0\nproc q() {\n  k = 1\n}\n"),
    ]);
}

#[test]
fn a_programs_own_name_needs_no_use_in_any_file() {
    // `reg` declared by the program is the program's, in every file.
    clean(&[
        ("a.ldh", "var reg: u8 = 0\n"),
        ("b.ldh", "proc q() {\n  reg = 1\n}\n"),
    ]);
}

#[test]
fn the_fix_followed_checks() {
    clean(&[
        ("a.ldh", REG_USED),
        (
            "b.ldh",
            "use std.hw.gb.reg\nproc q() {\n  reg.scx += 1\n}\n",
        ),
    ]);
}

#[test]
fn a_module_type_in_a_file_without_its_use_is_unknown() {
    let files = [
        (
            "a.ldh",
            "use std.platformer\nvar k: u8 = platformer.TILE_SHIFT\n",
        ),
        ("b.ldh", "proc q(s: platformer.State) { }\n"),
    ];
    let d = shown(&today(&files));
    assert!(
        d.len() == 1 && d[0].starts_with("b.ldh:1 D-UNKNOWN-NAME"),
        "{d:?}"
    );
}

// ---- 3. Write-only registers ---------------------------------------------

const WRITE_ONLY: [&str; 5] = ["nr13", "nr23", "nr33", "nr31", "nr41"];

fn read_back(r: &str) -> String {
    format!(
        "D-REGISTER-WRITE-ONLY reg.{r} reads back $FF \
         | keep the value you wrote in a var of its own"
    )
}

#[track_caller]
fn refused_read(src: &str, r: &str) {
    let files = [("t.ldh", src)];
    let t: Vec<String> = today(&files)
        .iter()
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect();
    assert_eq!(t, [read_back(r)], "today:\n{src}");
    assert_eq!(core(&files), [read_back(r)], "elaborator:\n{src}");
}

#[test]
fn reading_a_write_only_register_is_refused() {
    for r in WRITE_ONLY {
        refused_read(
            &format!("use std.hw.gb.reg\nvar k: u8 = 0\nproc p() {{\n  k = reg.{r}\n}}\n"),
            r,
        );
    }
}

#[test]
fn a_write_only_register_read_anywhere_is_refused() {
    for body in [
        "let x = reg.nr13",
        "if reg.nr13 == 0 { }",
        "reg.scx = reg.nr13 +% 1",
    ] {
        refused_read(
            &format!("use std.hw.gb.reg\nproc p() {{\n  {body}\n}}\n"),
            "nr13",
        );
    }
}

#[test]
fn a_compound_assignment_reads_the_register_and_is_refused() {
    refused_read(
        "use std.hw.gb.reg\nproc p() {\n  reg.nr13 += 1\n}\n",
        "nr13",
    );
}

#[test]
fn lending_a_write_only_register_inout_is_refused() {
    // The callee reads what it is lent.
    refused_read(
        "use std.hw.gb.reg\nproc bump(inout x: u8) {\n  x += 1\n}\nproc p() {\n  bump(&reg.nr13)\n}\n",
        "nr13",
    );
}

#[test]
fn a_write_only_register_brought_by_name_and_read_is_refused() {
    refused_read(
        "use std.hw.gb.reg { nr13 }\nvar k: u8 = 0\nproc p() {\n  k = nr13\n}\n",
        "nr13",
    );
}

#[test]
fn writing_a_write_only_register_is_legal() {
    for r in WRITE_ONLY {
        clean(&[(
            "t.ldh",
            &format!("use std.hw.gb.reg\nproc p() {{\n  reg.{r} = 0x80\n}}\n"),
        )]);
    }
    clean(&[(
        "t.ldh",
        "use std.hw.gb.reg { nr23 }\nproc p() {\n  nr23 = 1\n}\n",
    )]);
}
