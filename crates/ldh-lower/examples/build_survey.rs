//! Lowers each program named on the command line and prints the first
//! refusal it meets, for `scripts/build_survey.py` (no gbcli: the lowering
//! only, as `ldh build` calls it before the ROM). The lowering stops at its
//! first error, so a program shows one refusal.
//!
//! Each file is parsed and checked alone, as `ldh check FILE` checks it; a
//! directory is one multi-file program. Rows:
//!
//! ```text
//! skip    PATH  REASON       (a syntax error, or checker errors)
//! untyped PATH               (accepted, but no typed AST: not lowered)
//! ok      PATH               (lowers)
//! refuse  PATH  WHAT  AT     (LowerError::Unsupported)
//! other   PATH  TEXT         (any other LowerError)
//! ```
//!
//! Run: `cargo run -q -p ldh-lower --example build_survey -- FILE...`

use std::fmt::Write as _;

use ldh_diag::Severity;
use ldh_lower::LowerError;

fn main() {
    let mut out = String::new();
    for path in std::env::args().skip(1) {
        match sources(&path) {
            Ok(files) => survey(&path, &files, &mut out),
            Err(e) => {
                let _ = writeln!(out, "skip\t{path}\tunreadable: {e}");
            }
        }
    }
    print!("{out}");
}

fn sources(path: &str) -> std::io::Result<Vec<(String, String)>> {
    let p = std::path::Path::new(path);
    if !p.is_dir() {
        return Ok(vec![(path.to_owned(), std::fs::read_to_string(p)?)]);
    }
    let mut names: Vec<_> = std::fs::read_dir(p)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|f| f.extension().is_some_and(|x| x == "ldh"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|f| {
            let name = f
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            Ok((name, std::fs::read_to_string(&f)?))
        })
        .collect()
}

fn survey(path: &str, sources: &[(String, String)], out: &mut String) {
    let files: Vec<_> = sources
        .iter()
        .map(|(name, source)| ldh_syntax::check(name, source))
        .collect();
    if let Some(e) = files.iter().flat_map(|f| f.errors()).next() {
        let _ = writeln!(out, "skip\t{path}\tsyntax: {}", flat(&e.message));
        return;
    }
    let checked = ldh_check::check(&files);
    if checked
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error)
    {
        let _ = writeln!(out, "skip\t{path}\tchecker errors");
        return;
    }
    if checked.runnable().is_none() {
        let _ = writeln!(out, "untyped\t{path}");
        return;
    }
    match ldh_lower::lower(&checked) {
        Ok(_) => {
            let _ = writeln!(out, "ok\t{path}");
        }
        Err(LowerError::Unsupported { what, at }) => {
            let _ = writeln!(out, "refuse\t{path}\t{}\t{}", flat(&what), flat(&at));
        }
        Err(e) => {
            let _ = writeln!(out, "other\t{path}\t{}", flat(&e.to_string()));
        }
    }
}

fn flat(s: &str) -> String {
    s.replace(['\t', '\n'], " ")
}
