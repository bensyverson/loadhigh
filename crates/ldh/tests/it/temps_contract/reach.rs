//! Whether a call may run the scripts' and routines' code before it
//! returns, for check.rs: what makes the line after it a place a bank-1
//! return continues at.

use std::collections::{HashMap, HashSet, VecDeque};

use ldh_gb::sm83::{Edge, Flow};

use super::check::{Node, Section, last};

/// Whether a call of `target` may run bank-1 code before it returns: it
/// is in bank 1, it is a label outside ROM (a vector in work RAM), or it
/// may call or jump into bank 1, through a restart, `jp hl` or a label
/// outside ROM, before it returns itself. A label `defined` nowhere is in
/// a conditional's arm that is not assembled, so no way at all.
pub(super) fn may_return_compiled(
    sections: &[Section],
    index: &HashMap<String, Node>,
    defined: &HashSet<String>,
    target: &str,
    memo: &mut HashMap<String, bool>,
) -> bool {
    if let Some(&m) = memo.get(target) {
        return m;
    }
    let Some(&from) = index.get(target) else {
        return defined.contains(target);
    };
    let unknown = |name: &str| defined.contains(name);
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    let mut may = false;
    while let Some((s, b)) = queue.pop_front() {
        let sec = &sections[s];
        if sec.bank1 {
            may = true;
            break;
        }
        let block = &sec.code.blocks[b];
        let mut next = Vec::new();
        match last(&sec.code, b) {
            Some((insn, fx)) if matches!(fx.flow, Flow::Call | Flow::CondCall) => {
                if let Some(t) = insn.target() {
                    let t = sec.full(b, &t.0);
                    match index.get(&t) {
                        Some(&to) => next.push(to),
                        None => may |= unknown(&t),
                    }
                }
            }
            Some((_, fx)) if fx.flow == Flow::Reset => may = true,
            // A dispatch through the section's own table goes where the
            // table names; with none, anywhere.
            Some((_, fx)) if fx.flow == Flow::JumpHl => {
                if sec.table.is_empty() {
                    may = true;
                }
                for t in &sec.table {
                    match index.get(t) {
                        Some(&to) => next.push(to),
                        None => may |= unknown(t),
                    }
                }
            }
            _ => {}
        }
        for e in &block.edges {
            match *e {
                Edge::Fall(t) | Edge::Jump(t) | Edge::Cond(t) => next.push((s, t)),
                Edge::Out => match last(&sec.code, b) {
                    Some((_, fx))
                        if matches!(fx.flow, Flow::Return | Flow::CondReturn | Flow::JumpHl) => {}
                    Some((insn, fx)) if matches!(fx.flow, Flow::Jump | Flow::CondJump) => {
                        match insn.jump_target().map(|t| sec.full(b, &t.0)) {
                            Some(t) => match index.get(&t) {
                                Some(&to) => next.push(to),
                                None => may |= unknown(&t),
                            },
                            None => may = true,
                        }
                    }
                    _ => may = true,
                },
            }
        }
        if block.edges.is_empty() {
            may = true;
        }
        if may {
            break;
        }
        for t in next {
            if seen.insert(t) {
                queue.push_back(t);
            }
        }
    }
    memo.insert(target.to_owned(), may);
    may
}
