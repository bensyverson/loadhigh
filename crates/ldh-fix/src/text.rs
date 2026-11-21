//! The report's text: one line per edit in ldh-diag's edit forms (08 ▸
//! `ldh fix`: `file:line old → new`), with its code, a skipped one saying
//! why; then, without `--all`, how many suggestions were left and that
//! `--all` applies them (rulings ▸ Hundred-ninth round 4).

use crate::{Change, FixReport, Kind, Skip};

pub(crate) fn report(r: &FixReport) -> String {
    let mut out = String::new();
    for c in &r.applied {
        lines(&mut out, c, "");
    }
    for s in &r.skipped {
        lines(&mut out, &s.change, &format!(" skipped: {}", why(&s.why)));
    }
    match r.suggestions_left {
        0 => {}
        1 => out.push_str("1 suggestion not applied; ldh fix --all applies it\n"),
        n => out.push_str(&format!(
            "{n} suggestions not applied; ldh fix --all applies them\n"
        )),
    }
    out
}

fn lines(out: &mut String, c: &Change, suffix: &str) {
    let kind = match c.kind {
        Kind::Fix => "",
        Kind::Suggestion => " suggestion",
    };
    for e in &c.edits {
        out.push_str(&format!(
            "{} ({}{kind}){suffix}\n",
            ldh_diag::text::edit(e),
            c.code.name()
        ));
    }
}

fn why(skip: &Skip) -> String {
    match skip {
        Skip::Overlaps { code, at } => format!(
            "overlaps the {} edit at {}:{}:{}",
            code.name(),
            at.file,
            at.line,
            at.col
        ),
        Skip::WouldIntroduce(codes) => {
            let names: Vec<&str> = codes.iter().map(|c| c.name()).collect();
            format!("would introduce {}", names.join(", "))
        }
        Skip::TargetUnsettled => {
            "the game's manifest would no longer declare the --target given".to_owned()
        }
        Skip::Mismatch => {
            "the file does not hold the text this edit replaces; report it with the file".to_owned()
        }
    }
}
