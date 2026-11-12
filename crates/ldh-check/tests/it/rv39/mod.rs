//! Review rv39's probes of leaf `FmVzKb`: D-PROC-IN-EXPRESSION outside
//! bodies (decl_calls.rs) and a ring's `pop` recorded as a call
//! (`Callee::Ring`). Each probe states the behavior the design asks for; a
//! failing one is ignored with its finding's number.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = codes(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// The one diagnostic of `src`, which must be D-PROC-IN-EXPRESSION.
#[track_caller]
fn one_proc(src: &str) -> ldh_diag::Diagnostic {
    let ds = full(src);
    assert!(
        ds.len() == 1 && ds[0].code.name() == "D-PROC-IN-EXPRESSION",
        "want one D-PROC-IN-EXPRESSION, got {:#?}\n{src}",
        codes(src)
    );
    ds.into_iter().next().unwrap()
}

fn apply(src: &str, ds: &[ldh_diag::Diagnostic]) -> String {
    let mut edits: Vec<_> = ds
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

const HIST: &str = "var n: u8 = 0\nvar hist: ring<u8, 4>\n";

fn in_proc(body: &str) -> String {
    format!("{HIST}proc w() {{\n{body}}}\n")
}

/// A pop that must be refused with no fix: it runs conditionally.
#[track_caller]
fn refused_unfixed(src: &str) {
    let d = one_proc(src);
    assert!(
        d.fixes.is_empty(),
        "runs conditionally: {:?}\n{src}",
        d.fixes
    );
}

/// A pop refused with a fix that checks clean once applied.
#[track_caller]
fn fixed_clean(src: &str) -> String {
    let ds = full(src);
    assert!(
        !ds.is_empty() && ds.iter().all(|d| d.code.name() == "D-PROC-IN-EXPRESSION"),
        "want D-PROC-IN-EXPRESSION only, got {:#?}\n{src}",
        codes(src)
    );
    assert!(
        ds.iter().any(|d| !d.fixes.is_empty()),
        "want a fix: {ds:#?}"
    );
    let fixed = settle(src);
    clean(&fixed);
    fixed
}

/// `src` with the fixes applied pass by pass until none is left, as
/// `ldh fix` runs to a fixed point.
fn settle(src: &str) -> String {
    let mut cur = src.to_owned();
    for _ in 0..8 {
        let ds = full(&cur);
        let next = apply(&cur, &ds);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

mod decl;
mod hoist;
