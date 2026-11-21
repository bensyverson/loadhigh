//! Review probes for e892511 (cached node ends, IfExpr views, nested
//! recovered conditionals). Exploratory dump first.

use ldh_diag::Diagnostic;
use ldh_syntax::ast::Expr;
use ldh_syntax::{SyntaxNode, TokenKind, check, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

fn apply_fixes(src: &str) -> String {
    let mut edits: Vec<_> = errors(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    let mut floor = usize::MAX;
    for e in edits {
        if e.span.end > floor {
            continue; // overlaps an edit already applied
        }
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
        floor = e.span.start;
    }
    out
}

/// Whether two fixes of `src` overlap.
fn fixes_overlap(src: &str) -> bool {
    let mut spans: Vec<_> = errors(src)
        .into_iter()
        .flat_map(|d| d.fixes)
        .map(|e| (e.span.start, e.span.end))
        .collect();
    spans.sort();
    spans.windows(2).any(|w| w[1].0 < w[0].1)
}

fn text(e: Option<Expr<'_>>) -> String {
    e.map(|e| e.syntax().text().trim().to_owned())
        .unwrap_or_else(|| "<none>".into())
}

fn parts(src: &str) -> String {
    let p = parse("t.ldh", src);
    let file = p.file();
    let Some(item) = file.items().next() else {
        return "<no item>".into();
    };
    let Some(b) = item.binding() else {
        return "<no binding>".into();
    };
    match b.init() {
        Some(Expr::If(e)) => format!(
            "cond={:?} then={:?} else={:?}",
            text(e.cond()),
            text(e.then_value()),
            text(e.else_value())
        ),
        Some(other) => format!("not if: {:?}", other.syntax().text()),
        None => "<no init>".into(),
    }
}

fn scanned(n: &SyntaxNode) -> (Option<usize>, Option<usize>) {
    let s: Vec<_> = n
        .tokens()
        .into_iter()
        .filter(|t| !t.kind.is_trivia() && t.kind != TokenKind::Semi)
        .collect();
    (s.first().map(|t| t.start), s.last().map(|t| t.end()))
}

fn ends_match(src: &str) -> Vec<String> {
    let p = check("t.ldh", src);
    let mut bad = Vec::new();
    let mut all: Vec<&SyntaxNode> = vec![p.root()];
    all.extend(p.root().descendants());
    for n in all {
        let got = (
            n.first_token().map(|t| t.start),
            n.last_token().map(|t| t.end()),
        );
        if got != scanned(n) {
            bad.push(format!("{:?}: got {got:?} scan {:?}", n.kind, scanned(n)));
        }
    }
    bad
}

fn ldh_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            ldh_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "ldh") {
            out.push(p);
        }
    }
}

/// Every node's cached first/last significant token equals a full scan,
/// on every .ldh in the repo and on every truncation and line-deletion of
/// each (error-recovered trees), plus depth-capped and trivia-only trees.
#[test]
#[ignore = "pre-release: 14 s; an exhaustive scan of every corpus file and its damaged copies"]
fn prerelease_cached_ends_match_a_scan_on_the_corpus_and_its_damage() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    ldh_files(&root.join("fixtures"), &mut files);
    ldh_files(&root.join("examples"), &mut files);
    assert!(files.len() > 100, "{}", files.len());
    let mut bad = Vec::new();
    let mut sources: Vec<String> = vec![
        String::new(),
        "\n\n\n".into(),
        "// c\n/* d */\n".into(),
        ";;;\n".into(),
        "proc f() {\n  ;\n}\n".into(),
        "proc f() { }\n".into(),
        format!("let X = {}1{}\n", "(".repeat(400), ")".repeat(400)),
        format!(
            "proc f() {{\n{}{}}}\n",
            "if x {\n".repeat(400),
            "}\n".repeat(400)
        ),
        format!("let X = {}c\n", "a if b else ".repeat(400)),
        format!("let X = {}c\n", "b ? a : ".repeat(400)),
    ];
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        let lines: Vec<&str> = src.split_inclusive('\n').collect();
        for skip in 0..lines.len().min(40) {
            let mut s = String::new();
            for (i, l) in lines.iter().enumerate() {
                if i != skip {
                    s.push_str(l);
                }
            }
            sources.push(s);
        }
        let mut cut = 0;
        while cut < src.len() {
            if src.is_char_boundary(cut) {
                sources.push(src[..cut].to_owned());
            }
            cut += 97;
        }
        sources.push(src);
    }
    let run = move || {
        for s in &sources {
            for b in ends_match(s) {
                bad.push(format!("{b} in {s:?}"));
            }
        }
        bad
    };
    let bad = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
    assert!(
        bad.is_empty(),
        "{} mismatches, first: {:?}",
        bad.len(),
        bad.first()
    );
}

/// IfExpr views on every spelling, chains, and values that begin with a
/// node or hold `if`.
#[test]
fn if_views_read_condition_then_else_on_every_spelling() {
    for (src, want) in [
        ("let X = a if b else c\n", ("b", "a", "c")),
        ("let X = b ? a : c\n", ("b", "a", "c")),
        ("let X = if b { a } else { c }\n", ("b", "a", "c")),
        ("let X = f(a) if b else c\n", ("b", "f(a)", "c")),
        ("let X = a.b if c.d else e\n", ("c.d", "a.b", "e")),
        ("let X = -a if b else c\n", ("b", "-a", "c")),
        (
            "let X = if p { 1 } else { 2 } if b else c\n",
            ("b", "if p { 1 } else { 2 }", "c"),
        ),
        (
            "let X = (x if y else z) if b else c\n",
            ("b", "(x if y else z)", "c"),
        ),
        (
            "let X = b ? if p { 1 } else { 2 } : c\n",
            ("b", "if p { 1 } else { 2 }", "c"),
        ),
        (
            "let X = b ? a : if p { 1 } else { 2 }\n",
            ("b", "a", "if p { 1 } else { 2 }"),
        ),
        (
            "let X = 1 if b else 2 if d else 3\n",
            ("b", "1", "2 if d else 3"),
        ),
        (
            "let X = b ? a : d ? c : e ? f : g\n",
            ("b", "a", "d ? c : e ? f : g"),
        ),
        (
            "let X = b ? (a if c else d) : e\n",
            ("b", "(a if c else d)", "e"),
        ),
    ] {
        let want = format!("cond={:?} then={:?} else={:?}", want.0, want.1, want.2);
        assert_eq!(parts(src), want, "{src:?}");
    }
}

/// A chain's single fix, applied, re-parses clean and to the same views.
#[test]
fn a_chain_fix_reparses_clean() {
    for (src, want) in [
        (
            "let X = 1 if b else 2 if d else 3\n",
            "let X = if b { 1 } else if d { 2 } else { 3 }\n",
        ),
        (
            "let X = b ? a : d ? c : e ? f : g\n",
            "let X = if b { a } else if d { c } else if e { f } else { g }\n",
        ),
        (
            "let X = f(a) if g(b) else h(c) if d.e else -f\n",
            "let X = if g(b) { f(a) } else if d.e { h(c) } else { -f }\n",
        ),
    ] {
        assert!(!fixes_overlap(src), "{src:?}");
        let fixed = apply_fixes(src);
        assert_eq!(fixed, want);
        assert!(errors(&fixed).is_empty(), "{fixed:?}");
    }
}

/// DEFECT (low): a recovered chain is capped at the expression depth
/// (1024), but its else-if rewrite nests blocks, capped at 256, so a chain
/// of 257..~1000 links gets a D-COND-SPELLING fix whose result does not
/// parse (D-NESTING-TOO-DEEP). Either no fix past the block cap, or the
/// same cap for both.
#[test]
fn a_long_chain_fix_still_parses() {
    let run = || {
        let src = format!("let X = {}2\n", "1 if b else ".repeat(300));
        let errs = errors(&src);
        assert!(errs.iter().any(|d| d.code.name() == "D-COND-SPELLING"));
        let fixed = apply_fixes(&src);
        if fixed != src {
            let codes: Vec<&str> = errors(&fixed).iter().map(|d| d.code.name()).collect();
            assert!(codes.is_empty(), "the fix gives {codes:?}");
        }
    };
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

/// Near the nesting limit a chain's fix is offered exactly while its
/// rewrite still parses, at the top level and inside blocks.
#[test]
fn a_chain_fix_is_offered_exactly_while_it_parses() {
    let run = || {
        for (open, close) in [("", ""), ("proc f() {\n  if x {\n    let y = ", "\n  }\n}")] {
            let mut offered = Vec::new();
            for links in 240..=262 {
                let src = format!("{open}{}2{close}\n", "1 if b else ".repeat(links));
                let src = if open.is_empty() {
                    format!("let X = {src}")
                } else {
                    src
                };
                let fixed = apply_fixes(&src);
                if fixed != src {
                    let codes: Vec<&str> = errors(&fixed).iter().map(|d| d.code.name()).collect();
                    assert!(codes.is_empty(), "{links} links: the fix gives {codes:?}");
                    offered.push(links);
                }
            }
            assert!(offered.contains(&240), "{open:?}: {offered:?}");
            let last = *offered.last().unwrap();
            assert!(last >= 250, "{open:?}: the fix stops at {last} links");
        }
    };
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
#[ignore = "exploratory dump"]
fn dump() {
    for src in [
        "let X = a if b else c\n",
        "let X = b ? a : c\n",
        "let X = if b { a } else { c }\n",
        "let X = if b { a } else if d { c } else { e }\n",
        "let X = a if b else c ? d : e\n",
        "let X = b ? a : c if d else e\n",
        "let X = b ? a : d if e else f\n",
        "let X = (x if y else z) if b else c\n",
        "let X = if p { 1 } else { 2 } if b else c\n",
        "let X = f(a) if b else c\n",
        "let X = a.b if c.d else e\n",
        "let X = b ? if p { 1 } else { 2 } : c\n",
        "let X = b ? a : if p { 1 } else { 2 }\n",
        "let X = a if b else c if d\n",
        "let X = b ? a : c\n",
        "let X = -a if b else c\n",
        "let X = not a if b else c\n",
        "let X = 1 if b else 2 if d else 3\n",
        "let X = b ? a : d ? c : e ? f : g\n",
        "let X = a if b else (c ? d : e)\n",
        "let X = b ? (a if c else d) : e\n",
        "let X = a if b ? c : d else e\n",
    ] {
        let errs: Vec<String> = errors(src)
            .iter()
            .map(|d| {
                format!(
                    "{}@{}:{} {}",
                    d.code.name(),
                    d.primary.line,
                    d.primary.col,
                    d.message
                )
            })
            .collect();
        println!("SRC {src:?}\n  {}\n  errs {errs:?}", parts(src));
        if fixes_overlap(src) {
            println!("  FIXES OVERLAP");
        }
        let fixed = apply_fixes(src);
        if fixed != src {
            let ferrs: Vec<String> = errors(&fixed)
                .iter()
                .map(|d| d.code.name().to_owned())
                .collect();
            println!("  fixed {fixed:?} -> {} ; errs {ferrs:?}", parts(&fixed));
        }
        let bad = ends_match(src);
        if !bad.is_empty() {
            println!("  ENDS MISMATCH {bad:?}");
        }
    }
}
