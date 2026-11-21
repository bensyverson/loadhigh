//! Loading a fixture program, checking it and lowering it.

use std::path::PathBuf;

use ldh_ir::lir;

/// The order programs: every program of `fixtures/programs` that the
/// stage 4 plan's first leaf lowers.
pub const ORDER: [&str; 17] = [
    "das",
    "event",
    "r13-for",
    "r13-wait",
    "r13-walk",
    "r19-freeze",
    "r19-hit",
    "r19-kill",
    "r19-m",
    "r19-nest",
    "r19-owner",
    "r19-press",
    "r19-scenes",
    "r19-self",
    "r19-start",
    "r19-susp",
    "r19-vec",
];

pub fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn source(name: &str) -> String {
    let path = repo().join(format!("fixtures/programs/{name}.ldh"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The program `text` lowered, as `name.ldh`.
pub fn lower_text(name: &str, text: &str) -> Result<lir::Program, ldh_lower::LowerError> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.runnable().is_some(),
        "{name} does not check: {:?} {:?}",
        parses[0]
            .errors()
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>(),
        checked
            .diagnostics
            .iter()
            .map(|d| d.message.clone())
            .collect::<Vec<_>>()
    );
    ldh_lower::lower(&checked)
}

/// The fixture program `name`, lowered.
pub fn lower(name: &str) -> lir::Program {
    lower_text(name, &source(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

pub fn kind<'a>(p: &'a lir::Program, name: &str) -> &'a lir::Kind {
    p.kinds
        .iter()
        .find(|k| k.name == name)
        .unwrap_or_else(|| panic!("no kind {name}"))
}

pub fn scene<'a>(p: &'a lir::Program, name: &str) -> &'a lir::Scene {
    p.scenes
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no scene {name}"))
}

/// The bytes scene `name` keeps for its locals live across a wait
/// (trail_frames.rs), and for its range `for`s' computed ends.
pub fn stored_bytes(p: &lir::Program, name: &str) -> (usize, usize) {
    let f = &scene(p, name).fields;
    let count = |what: &str| f.iter().filter(|x| x.name.starts_with(what)).count();
    (count("local@"), count("end@"))
}

/// `text` lowers, scene `S` keeping `locals` bytes of locals across its
/// waits.
#[track_caller]
pub fn lowers_with_stored(text: &str, locals: usize) {
    match lower_text("p", text) {
        Ok(p) => assert_eq!(stored_bytes(&p, "S").0, locals, "stored local bytes"),
        Err(e) => panic!("refused: {e}"),
    }
}
