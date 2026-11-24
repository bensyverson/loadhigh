//! Review rv255 of c7c6539a (task sharing): the default threshold leaves
//! every program that shares nothing lowered as with sharing off, and an
//! excepted statement keeps its task copied through a callee chain.

use std::path::PathBuf;

use ldh_ir::lir;
use ldh_lower::{HostArt, Options};

fn lower(name: &str, text: &str, share_ops: usize) -> Option<Result<lir::Program, String>> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    checked.runnable()?;
    Some(
        ldh_lower::lower_with_options(&checked, &HostArt::default(), &Options { share_ops })
            .map_err(|e| e.to_string()),
    )
}

fn frames(p: &lir::Program, name: &str) -> usize {
    let suffix = format!("_{name}");
    (p.memory.symbols.iter())
        .filter(|s| s.name.starts_with("wTask") && s.name.ends_with(&suffix))
        .count()
}

/// Every example but the RPG and every fixture program lowers the same
/// at the default threshold as with sharing off.
#[test]
fn rv255_programs_under_the_threshold_lower_as_with_sharing_off() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for ex in ["adventure", "platformer", "pong", "scroller", "sokoban"] {
        files.push(root.join(format!("examples/{ex}/{ex}.ldh")));
    }
    for e in std::fs::read_dir(root.join("fixtures/programs")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "ldh") {
            files.push(p);
        }
    }
    let mut compared = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let name = f.file_stem().unwrap().to_string_lossy().into_owned();
        let (Some(a), Some(b)) = (
            lower(&name, &text, ldh_lower::SHARE_OPS),
            lower(&name, &text, usize::MAX),
        ) else {
            continue;
        };
        match (a, b) {
            (Ok(a), Ok(b)) => {
                assert_eq!(
                    format!("{a:?}"),
                    format!("{b:?}"),
                    "{name} lowers differently"
                );
                compared += 1;
            }
            (Err(a), Err(b)) => assert_eq!(a, b, "{name}"),
            (a, b) => panic!("{name}: {:?} vs {:?}", a.err(), b.err()),
        }
    }
    assert!(compared >= 5, "only {compared} programs compared");
}

/// A task whose copied callee holds an `emit` stays copied however often
/// it is awaited.
#[test]
fn rv255_an_emit_in_a_copied_callee_keeps_its_caller_copied() {
    let text = r"game Chain { target: dmg, edition: 1 }
event Ping
var a: u8 = 0
task leaf() {
  wait 1
  emit Ping
}
task mid(by: u8) {
  await leaf()
  wait 1
  a += by
}
scene S {
  on Ping { a += 1 }
  await mid(1)
  await mid(2)
  loop { yield }
}
start S
";
    let p = lower("chain", text, 0)
        .expect("checks")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(frames(&p, "mid"), 2, "mid holds an emit through leaf");
}
