//! The contract sm83 live.rs assumes of `B` and `C` at an LIR block's
//! label (patterns.md §1: BC dies at every op boundary), checked on the
//! text the rows emit, before the tracker changes it: [`label_reads`]
//! collects, for a test over every program, each label from which an
//! instruction reads `B` or `C` before anything writes it, before any
//! call, return or jump out (step 4.6b, leaf xtKc8F).

use std::cell::RefCell;
use std::collections::HashMap;

use crate::sm83::{Code, Effects, Item, Kind, Liveness, R8, kind};

thread_local! {
    static READS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Notes the section's breaks of the contract while [`label_reads`] runs.
pub(super) fn note(section: &[Item], all: &HashMap<&str, usize>) {
    if READS.with(|r| r.borrow().is_none()) {
        return;
    }
    let code = Code::build(section.to_vec(), all);
    let header = section.first().map(|i| i.to_string()).unwrap_or_default();
    let found: Vec<String> = Liveness::of(&code)
        .label_reads()
        .into_iter()
        .map(|(label, r)| {
            let at = first_reader(&code, &label, r).unwrap_or_else(|| "?".to_owned());
            format!("{header} {label} reads {r:?} at `{at}`")
        })
        .collect();
    READS.with(|r| {
        if let Some(v) = r.borrow_mut().as_mut() {
            v.extend(found);
        }
    });
}

/// The first instruction after `label`, in the text, that reads `r`,
/// before one writes it: what a report of a break names (a way through a
/// jump may read it elsewhere, so this can be None).
fn first_reader(code: &Code, label: &str, r: R8) -> Option<String> {
    let start = code
        .items
        .iter()
        .position(|i| matches!(kind(i), Kind::Label(l) if l == label))?;
    for item in &code.items[start + 1..] {
        let Kind::Insn(insn) = kind(item) else {
            continue;
        };
        let e = Effects::of(insn)?;
        if e.reads.contains(r) {
            return Some(insn.to_string());
        }
        if e.writes.contains(r) {
            return None;
        }
    }
    None
}

/// Runs `f`, returning with its result every LIR block label, of the
/// bank-1 sections the tracker was given on this thread, from which an
/// instruction reads `B` or `C` before writing it.
pub fn label_reads<R>(f: impl FnOnce() -> R) -> (R, Vec<String>) {
    let before = READS.with(|r| r.replace(Some(Vec::new())));
    let out = f();
    let got = READS.with(|r| r.replace(before)).unwrap_or_default();
    (out, got)
}
