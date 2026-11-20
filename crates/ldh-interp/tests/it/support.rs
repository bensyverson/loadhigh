//! Shared by the integration tests: check a program from source and run it.

use std::path::PathBuf;

use ldh_ir::{Input, TraceRecord};
use ldh_syntax::Parse;

/// The repo's fixtures directory.
pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// `ldh_check::check`, which every test here calls through, so that
/// `scripts/untyped_survey.py` can list the programs today's checker
/// accepts and the elaborator gives no typed AST, and those it refuses with
/// D-CHECKER-GAP: with
/// `LDH_UNTYPED_SURVEY=DIR` set, each such program's source goes to
/// `DIR/<test name>-<n>.ldh`, or a multi-file program's files to the
/// directory `DIR/<test name>-<n>/` (read back in name order).
pub fn check(files: &[Parse]) -> ldh_check::Checked<'_> {
    let checked = ldh_check::check(files);
    if let Some(dir) = std::env::var_os("LDH_UNTYPED_SURVEY") {
        let accepted = !checked
            .diagnostics
            .iter()
            .any(|d| d.severity == ldh_diag::Severity::Error);
        let gap = checked
            .diagnostics
            .iter()
            .any(|d| d.code == ldh_diag::Code::CheckerGap);
        if (accepted && checked.runnable().is_none()) || gap {
            record_untyped(std::path::Path::new(&dir), files);
        }
    }
    // `scripts/build_survey.py`: every program with a typed AST.
    if let Some(dir) = std::env::var_os("LDH_BUILD_SURVEY")
        && checked.runnable().is_some()
    {
        record_untyped(std::path::Path::new(&dir), files);
    }
    checked
}

#[inline(never)]
fn record_untyped(dir: &std::path::Path, files: &[Parse]) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("unnamed").replace("::", ".");
    let n = N.fetch_add(1, Ordering::Relaxed);
    let write = |path: std::path::PathBuf, source: &str| {
        std::fs::write(path, source).expect("the survey's directory");
    };
    match files {
        [one] => write(dir.join(format!("{test}-{n}.ldh")), one.source()),
        many => {
            let sub = dir.join(format!("{test}-{n}"));
            std::fs::create_dir_all(&sub).expect("the survey's directory");
            for f in many {
                write(sub.join(f.file_name()), f.source());
            }
        }
    }
}

/// Parses `source` as one file and asserts it parses and checks without an
/// error, so a test never runs a program the checker refuses.
pub fn parse_clean(name: &str, source: &str) -> Vec<Parse> {
    let parse = ldh_syntax::check(name, source);
    assert!(parse.errors().is_empty(), "{name}: {:?}", parse.errors());
    vec![parse]
}

/// Runs `files` (one checked-clean program) for `input`.
pub fn run(files: &[Parse], input: &Input) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    run_shaped(files, input, ldh_interp::TraceShape::default())
}

/// [`run`], each record carrying what `shape` asks for.
pub fn run_shaped(
    files: &[Parse],
    input: &Input,
    shape: ldh_interp::TraceShape,
) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    let checked = check(files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code)
        .collect();
    assert!(errors.is_empty(), "checker errors: {errors:?}");
    ldh_interp::trace_shaped(&checked, input, shape)
}

/// Asserts that `ldh check` refuses `files`, every error `code`, and that
/// the interpreter does not run them: it runs only the typed AST, which a
/// refused program does not have (design part 12 ▸ The typed AST 1). A
/// probe that ran such a program past the checker keeps this half (leaf
/// 52Pfen).
pub fn not_run(files: &[Parse], code: &str) {
    let checked = check(files);
    let errors: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert!(
        !errors.is_empty() && errors.iter().all(|e| *e == code),
        "the checker's errors: {errors:?}"
    );
    assert!(!checked.typed.runnable(), "a refused program is runnable");
    match ldh_interp::trace(&checked, &input(1, &[])) {
        Err(ldh_interp::RunError::Unsupported(u)) if u.what == ldh_interp::REFUSED => {}
        other => panic!("expected the interpreter to refuse it, got {other:?}"),
    }
}

/// The elaborator's diagnostics for `files` (`CODE [text] message |
/// remedy`), a program the checker refuses: the interpreter does not run
/// it.
/// Today's checker may still accept it until the cut-over (leaf `kVipam`)
/// makes the elaborator's verdict the checker's; shadow mode shows only a
/// judge's code, so a refusal such as D-ANNOTATION-NEEDED is visible here
/// and not there.
pub fn no_typed_ast(files: &[Parse]) -> Vec<String> {
    let checked = check(files);
    assert!(!checked.typed.runnable(), "it is runnable");
    match ldh_interp::trace(&checked, &input(1, &[])) {
        Err(ldh_interp::RunError::Unsupported(u)) if u.what == ldh_interp::REFUSED => {}
        other => panic!("expected the interpreter to refuse it, got {other:?}"),
    }
    ldh_check::core_lang::debug::elaborated(files).diags
}

/// Statements that fill `a[0]` to `a[n - 1]`, a top-level array of stored
/// texts, so that `a[k]` shows 2^k glyphs: `a[0]` to `a[5]` are literals
/// and each later one names the one before twice. So `a[n - 1]`, for `n`
/// up to 12, nests at most 7 deep, and a text naming it one level more
/// stays within the 8 levels a shown text may nest (rulings ▸
/// Hundred-seventeenth round 3; text_depth.rs): the chains of the length
/// tests nested 12 deep, past it, until that ruling.
pub fn doubling_texts(n: usize) -> String {
    let mut body = String::new();
    for i in 0..n {
        let shown = if i <= 5 {
            "x".repeat(1 << i)
        } else {
            format!("{{a[{0}]}}{{a[{0}]}}", i - 1)
        };
        body.push_str(&format!("  a[{i}] = \"{shown}\"\n"));
    }
    body
}

/// Statements that fill `a[0]` to `a[7]`, a top-level array of stored
/// texts, `a[0]` holding one glyph and each later one naming the one
/// before 8 times: `a[7]` shows 8^7 = 2^21 glyphs (about two million), as
/// a 22-link doubling chain did, through the 8 levels a shown text may
/// nest.
pub fn eightfold_texts() -> String {
    let mut body = String::from("  a[0] = \"x\"\n");
    for i in 1..8 {
        let hole = format!("{{a[{}]}}", i - 1);
        body.push_str(&format!("  a[{i}] = \"{}\"\n", hole.repeat(8)));
    }
    body
}

/// An input of `ticks` ticks with `keys` (tick, held) and no pokes.
pub fn input(ticks: u32, keys: &[(u32, &[ldh_ir::Button])]) -> Input {
    Input {
        ticks,
        keys: keys
            .iter()
            .map(|(tick, held)| ldh_ir::KeyChange {
                tick: *tick,
                held: held.to_vec(),
            })
            .collect(),
        pokes: Vec::new(),
    }
}
