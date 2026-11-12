//! Review rv44's findings in the elaborator (local/rv44-probes.rs, copied):
//! a wait count worded as today's checker words it, a folded constant's
//! resolution in the side tables, and a quiet pass's Reported never
//! standing for a loud pass's diagnostic.

use ldh_check::core_lang::debug::{ProbeWant, probe_twice};

use super::core_elab::{DECLS, run};

/// Today's diagnostics on the probe line (after core_elab's DECLS), as the
/// probe prints them: `CODE [text] message | remedy fix: …`.
fn today_on_probe(line: &str) -> Vec<String> {
    let src = format!("{DECLS}{line}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let from = DECLS.len();
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.primary.start >= from)
        .map(|d| {
            let at = src[d.primary.start..d.primary.end].trim();
            let mut s = format!(
                "{} [{at}] {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            );
            for f in &d.fixes {
                s.push_str(&format!(" fix: {}", f.replacement));
            }
            s
        })
        .collect()
}

/// `Unsigned` against today's `wait v` in a task: where today refuses, the
/// elaborator words it as today (08's D-LITERAL-RANGE row documents the
/// wait wording).
#[test]
fn rv44_red_fit_words_wait_counts_as_today() {
    let values = [
        "b",
        "1",
        "f",
        "p",
        "1.5",
        "300",
        "70000",
        "ok",
        "mood",
        "ix",
        "row",
        "s",
        "s16",
        "w",
        "v",
        "\"hi\"",
        "one",
        "wk",
        "K",
        "NEG",
        "4294967296",
    ];
    let mut differ = Vec::new();
    for v in values {
        let elab = run(&format!("var probe: u8 = {v}"), ProbeWant::Unsigned);
        if !elab.defects.is_empty() {
            differ.push(format!("{v}: defects {:?}", elab.defects));
            continue;
        }
        let today = today_on_probe(&format!("task g() {{\n  wait {v}\n}}"));
        if elab.diags != today {
            differ.push(format!(
                "{v}\n  elab:  {:?}\n  today: {today:?}",
                elab.diags
            ));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// A folded constant's NameRef is a CST node today's walk resolves
/// (resolutions: Item(Const)).
#[test]
fn rv44_red_a_folded_constant_writes_its_resolution() {
    for value in ["K", "NEG", "HALF"] {
        let p = run(
            &format!("let HALF = 0.5\nvar probe: fx = {value}"),
            ProbeWant::Declared,
        );
        assert!(
            p.tables
                .iter()
                .any(|t| t.starts_with(&format!("[{value}] ->"))),
            "no resolution for the inlined {value}: {:?}",
            p.tables
        );
    }
}

/// A diagnostic a quiet pass drops is never taken as reported by a later
/// loud pass on the same elaborator: here D-NESTING-TOO-DEEP, reported once
/// per item.
#[test]
fn a_quiet_pass_leaves_nothing_reported_for_a_loud_one() {
    let deep = format!("{}b{}", "(".repeat(255), ")".repeat(255));
    let src = format!("{DECLS}var probe: u16 = if ok {{ {deep} }} else {{ 1 }}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let p = probe_twice(&parses, ProbeWant::Declared);
    assert_eq!(p.expr, "<unknown>");
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-NESTING-TOO-DEEP"),
        "{:?}",
        p.diags
    );
}
