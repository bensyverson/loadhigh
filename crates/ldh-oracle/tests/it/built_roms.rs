//! Criterion 8Wx (leaf emtvDw): each order program, lowered by ldh-lower
//! and emitted by ldh-gb, builds through gbcli, and the built ROM agrees
//! with the interpreter at every tick boundary of each of the program's
//! frozen cases, read through the layout map ldh-lower writes. Skipped,
//! saying why, where gbcli or RGBDS is absent.

use std::path::Path;

use gbcli_protocol::ErrorCode;
use ldh_ir::{Layout, TraceRecord};
use ldh_oracle::gbcli::{HarnessError, Plan, Serve, Symbols, run_rom};
use ldh_oracle::{Scope, compare};

use crate::support::{Case, case, gbcli, interpret, program_source, repo, workdir};

/// The frozen cases of the order programs: every case but Pong's, the
/// platformer's and `numeric` (whose program is no order program).
pub fn order_cases() -> Vec<String> {
    let dir = repo().join("fixtures/traces");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("r13-") || n.starts_with("r19-") || n == "das" || n == "event")
        .collect();
    names.sort();
    names
}

/// `lir` rewritten by every optimization pass, as `ldh build` rewrites
/// it, so a built ROM here is the one `ldh build` makes.
pub fn optimized(mut lir: ldh_ir::lir::Program) -> ldh_ir::lir::Program {
    optimize(&mut lir, &ldh_opt::Passes::all());
    lir
}

/// `ldh_opt::optimize`, each pass run checked: a pass that drops or
/// reorders an effect stops the test, naming the pass, the unit and the
/// event (ldh-opt effects.rs), so every ROM this corpus builds is of
/// LIR whose effects the passes kept. A unit the check was too big to
/// compare is no check, so it stops the test too.
pub fn optimize(lir: &mut ldh_ir::lir::Program, passes: &ldh_opt::Passes) {
    let checked = ldh_opt::optimize_checked(lir, passes)
        .unwrap_or_else(|v| panic!("ldh-opt changed an effect: {v}"));
    assert!(
        checked.skipped.is_empty(),
        "ldh-opt's effect check skipped units too big to compare: {:?}",
        checked.skipped
    );
}

/// The program's LIR, [`optimized`], its layout map and its assembly.
pub fn lowered(name: &str, source: &str) -> Result<(Layout, String), ldh_gb::EmitError> {
    lowered_with(name, source, &ldh_opt::Passes::all())
}

/// [`lowered`] with only `passes` run on the LIR (`--passes`).
pub fn lowered_with(
    name: &str,
    source: &str,
    passes: &ldh_opt::Passes,
) -> Result<(Layout, String), ldh_gb::EmitError> {
    let parses = vec![ldh_syntax::check(name, source)];
    let checked = ldh_check::check(&parses);
    let mut lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    optimize(&mut lir, passes);
    let asm = ldh_gb::emit(&lir)?;
    Ok((ldh_lower::layout_map(&lir), asm))
}

/// Builds `asm` into `work`; None when gbcli has no RGBDS.
pub fn build(bin: &Path, work: &Path, name: &str, asm: &str) -> Option<std::path::PathBuf> {
    let rom = work.join(format!("{name}.gb"));
    match ldh_gbcli::build_asm(bin, work, asm, &rom) {
        Ok(_) => Some(rom),
        Err(ldh_gbcli::BuildError::Harness(HarnessError::Gbcli { error, .. }))
            if error.code == ErrorCode::ToolchainMissing =>
        {
            eprintln!("skipped {name}: gbcli has no RGBDS: {}", error.message);
            None
        }
        Err(e) => panic!("{name}: building: {e}"),
    }
}

/// The built ROM's trace of the case and the scope its layout compares,
/// with the case shaped by the lowered layout; None when the test skips.
pub type Built = Option<(Vec<TraceRecord>, Scope, Case)>;

pub fn built_trace(test: &str, c: &Case) -> Result<Built, ldh_gb::EmitError> {
    built_trace_of(test, c, &program_source(c))
}

/// [`built_trace`] of the ROM built from `source` in place of the case's
/// program.
pub fn built_trace_of(test: &str, c: &Case, source: &str) -> Result<Built, ldh_gb::EmitError> {
    built_trace_with(test, c, source, &ldh_opt::Passes::all())
}

/// [`built_trace_of`] with only `passes` run on the LIR.
pub fn built_trace_with(
    test: &str,
    c: &Case,
    source: &str,
    passes: &ldh_opt::Passes,
) -> Result<Built, ldh_gb::EmitError> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped {}: no gbcli (set LDH_GBCLI)", c.name);
        return Ok(None);
    };
    let file = format!("fixtures/programs/{}.ldh", c.program);
    let (layout, asm) = lowered_with(&file, source, passes)?;
    let work = workdir(test, &c.name);
    let Some(rom) = build(&bin, &work, &c.name, &asm) else {
        return Ok(None);
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let session = format!("{test}-{}", c.name);
    let mut serve = Serve::start(&bin, &work, Some((&session, &rom))).expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &c.input)
        .unwrap_or_else(|e| panic!("{}: {e}\nremedy: {}", c.name, e.remedy()));
    let shaped = Case {
        name: c.name.clone(),
        program: c.program.clone(),
        input: c.input.clone(),
        layout,
    };
    Ok(Some((records, plan.scope(), shaped)))
}

/// The order cases, in three parts the test harness runs in parallel
/// (all in one test took 4.7 s, most of it waiting on gbcli's builds).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_order_case_is_in_a_part() {
    let names = order_cases();
    assert_eq!(names.len(), 19, "{names:?}");
    for part in ["a", "b", "c"] {
        assert!(names.iter().any(|n| part_of(n) == part), "{part}");
    }
}

fn part_of(name: &str) -> &'static str {
    match name {
        "das" | "event" | "r13-for" | "r13-wait" | "r13-walk" | "r19-freeze" => "a",
        "r19-hit" | "r19-kill" | "r19-m" | "r19-nest" | "r19-owner" | "r19-press" => "b",
        _ => "c",
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_order_cases_a_agree_with_their_built_roms() {
    agree_in("a");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_order_cases_b_agree_with_their_built_roms() {
    agree_in("b");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_order_cases_c_agree_with_their_built_roms() {
    agree_in("c");
}

/// Every order case of `part` on its program's built ROM.
fn agree_in(part: &str) {
    let names: Vec<String> = order_cases()
        .into_iter()
        .filter(|n| part_of(n) == part)
        .collect();
    let mut disagree = Vec::new();
    for name in &names {
        let c = case(name);
        let (rom, scope, shaped) = match built_trace(&format!("built-{part}"), &c) {
            Ok(Some(built)) => built,
            Ok(None) => return,
            Err(e) => {
                disagree.push(format!("{name}: {e}"));
                continue;
            }
        };
        let v = compare(
            &interpret(&shaped, &program_source(&c)),
            &rom,
            &scope,
            "rom",
        );
        assert!(v.fields > 0, "{name}: nothing compared");
        if !v.agrees() {
            disagree.push(format!("{name}:\n{v}"));
        }
    }
    assert!(
        disagree.is_empty(),
        "{} of {} disagree:\n{}",
        disagree.len(),
        names.len(),
        disagree.join("\n")
    );
}

/// Criterion 8st: rgblink names a section and no line when it cannot
/// place one at a fixed address (06 ▸ Stages 5), so the section's name,
/// `file:line:owner`, is what maps the error back to the `.ldh` line.
/// Here one script's section is pinned over the header, which the
/// emitter never does, to make the linker refuse it.
#[test]
fn a_linker_error_on_a_section_maps_back_to_its_ldh_line() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let file = "fixtures/programs/r13-wait.ldh";
    let source = std::fs::read_to_string(repo().join(file)).unwrap();
    let (_, asm) = lowered(file, &source).unwrap();
    // Scripts float in bank 1 (patterns.md Errata 44); pinned at $0100 in
    // ROM0, the script's section clashes with the header's.
    let name = format!("SECTION \"{file}:25:Late.on ping\"");
    let section = format!("{name}, {}", ldh_gb::BANK1);
    assert!(asm.contains(&section), "the emitter names the section");
    let pinned = asm.replace(&section, &format!("{name}, ROM0[$0100]"));
    let work = workdir("linker", "r13-wait");
    let rom = work.join("r13-wait.gb");
    let err = match ldh_gbcli::build_asm(&bin, &work, &pinned, &rom) {
        Err(ldh_gbcli::BuildError::Harness(HarnessError::Gbcli { error, .. })) => error,
        other => panic!("the link must fail: {other:?}"),
    };
    if err.code == ErrorCode::ToolchainMissing {
        eprintln!("skipped: gbcli has no RGBDS");
        return;
    }
    let found = ldh_gb::section_source(&err.message)
        .unwrap_or_else(|| panic!("no section named in: {}", err.message));
    assert_eq!(
        (found.file.as_str(), found.line),
        (file, 25),
        "{}",
        err.message
    );
    assert_eq!(found.owner, "Late.on ping");
}
