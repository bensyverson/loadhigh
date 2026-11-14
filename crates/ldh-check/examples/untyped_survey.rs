//! Prints the programs named on the command line that today's checker
//! accepts and the elaborator gives no typed AST (design part 12 ▸ The
//! typed AST), with the elaborator's reasons, for
//! `scripts/untyped_survey.py`. Since the interpreter runs only the typed
//! AST, such a program cannot run; shadow mode cannot see it, since it
//! compares judge diagnostics and these have a non-judge code, a defect or
//! nothing (project/gotchas.md, 2026-11-13).
//!
//! Each file is parsed and checked alone, as `ldh check FILE` checks it.
//! Rows:
//!
//! ```text
//! file     PATH  ERRORS  TYPED          (checker errors; TYPED yes or no)
//! skip     PATH  REASON                 (a syntax error: nothing typed)
//! gap      PATH  MESSAGE                (one D-CHECKER-GAP the checker gave)
//! untyped  PATH  KIND  TEXT             (one reason an accepted program has
//!                                        no typed AST)
//! ```
//!
//! KIND is `diag` (an elaborator diagnostic, `CODE [text] message |
//! remedy`), `defect` (`[text] what`), `earlier` (the desugarer's or
//! resolver's) or `none` (no reason given).
//!
//! Run: `cargo run -q -p ldh-check --example untyped_survey -- FILE...`

use std::fmt::Write as _;

use ldh_diag::Severity;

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

/// The program at `path`: one file, or a directory's `.ldh` files.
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
        let reason = flat(&e.message);
        let _ = writeln!(out, "skip\t{path}\tsyntax: {reason}");
        return;
    }
    let checked = ldh_check::check(&files);
    let errors = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let typed = if checked.runnable().is_some() {
        "yes"
    } else {
        "no"
    };
    let _ = writeln!(out, "file\t{path}\t{errors}\t{typed}");
    for d in &checked.diagnostics {
        if d.code == ldh_diag::Code::CheckerGap {
            let _ = writeln!(out, "gap\t{path}\t{}", flat(&d.message));
        }
    }
    if errors > 0 || checked.runnable().is_some() {
        return;
    }
    let probe = ldh_check::core_lang::debug::elaborated(&files);
    let rows = [
        ("diag", &probe.diags),
        ("defect", &probe.defects),
        ("earlier", &probe.earlier),
    ];
    let mut any = false;
    for (kind, lines) in rows {
        for l in lines {
            any = true;
            let _ = writeln!(out, "untyped\t{path}\t{kind}\t{}", flat(l));
        }
    }
    if !any {
        let _ = writeln!(out, "untyped\t{path}\tnone\t-");
    }
}

fn flat(s: &str) -> String {
    s.replace(['\t', '\n'], " ")
}
