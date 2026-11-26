//! Leaf RqAfSP: a companion is handed the screen's visible cells once,
//! as a test's body ends (companion.rs ▸ `look`), so it can hold its
//! tiles to the interpreter's art whatever the test asks for; what it
//! finds ends the test's run on it, and a companion that leaves the
//! default is never asked to observe anything.

use ldh_interp::{
    Cell, Companion, Control, Placement, RomOutcome, STEPS_PER_TICK, TestOptions, TestReport,
    run_tests_placed,
};
use ldh_ir::{Button, TraceRecord};

use crate::support::{check, parse_clean};

const LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" }
}"#;

const GAME: &str = "\
game G { target: dmg, edition: 1 }
scene S {
  text \"HI\" at (1, 2) on bg
  loop { yield }
}
start S
test T \"draws\" {
  tick 3
}
";

/// A machine that agrees with every record and keeps the looks it is
/// handed; `finding` answers each look with a divergence.
/// The cells a look handed over, and the ticks run then.
type Look = (u32, Vec<(u16, Option<Cell>)>);

struct Looking {
    layout: ldh_ir::Layout,
    looks: Vec<Look>,
    finding: bool,
    ticks: u32,
}

impl Looking {
    fn new(finding: bool) -> Looking {
        Looking {
            layout: ldh_ir::Layout::from_json(LAYOUT).unwrap(),
            looks: Vec::new(),
            finding,
            ticks: 0,
        }
    }
}

impl Companion for Looking {
    fn layout(&self) -> &ldh_ir::Layout {
        &self.layout
    }
    fn begin(&mut self, _: &TraceRecord) -> Result<(), RomOutcome> {
        Ok(())
    }
    fn tick(&mut self, _: &[Button], _: &TraceRecord, _: &TraceRecord) -> Result<(), RomOutcome> {
        self.ticks += 1;
        Ok(())
    }
    fn look(&mut self, ticks: u32, cells: Vec<(u16, Option<Cell>)>) -> Result<(), RomOutcome> {
        self.looks.push((ticks, cells));
        if self.finding {
            return Err(RomOutcome::Diverged {
                tick: ticks,
                path: "the tile data of a cell".into(),
                interpreter: "a".into(),
                rom: "b".into(),
            });
        }
        Ok(())
    }
}

fn run(rom: &mut dyn Companion) -> TestReport {
    let parses = parse_clean("t.ldh", GAME);
    let checked = check(&parses);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let mut reports = run_tests_placed(
        &checked,
        &options,
        &Placement::default(),
        &|_: &str, _: &str| Err("no files".to_owned()),
        &mut || Control::Go,
        Some(rom),
    )
    .unwrap()
    .reports;
    assert_eq!(reports.len(), 1);
    reports.remove(0)
}

#[test]
fn a_companion_is_handed_the_screens_cells_once_when_the_test_ends() {
    let mut rom = Looking::new(false);
    let report = run(&mut rom);
    assert_eq!(report.rom, Some(RomOutcome::Agreed));
    assert_eq!(rom.looks.len(), 1, "one look");
    let (ticks, cells) = &rom.looks[0];
    assert_eq!(*ticks, 3, "after the test's three ticks");
    assert_eq!(rom.ticks, 3);
    // The text's two glyphs are among the cells, at row 2 columns 1 and 2
    // of the first hardware map; every other visible cell is blank.
    let glyphs: Vec<(u16, char)> = cells
        .iter()
        .filter_map(|(a, c)| match c {
            Some(Cell::Glyph(ch, _)) => Some((*a, *ch)),
            _ => None,
        })
        .collect();
    assert_eq!(
        glyphs,
        [(0x9800 + 2 * 32 + 1, 'H'), (0x9800 + 2 * 32 + 2, 'I')]
    );
    assert!(cells.len() >= 20 * 18, "{} cells", cells.len());
}

#[test]
fn what_a_look_finds_ends_the_run_on_the_companion() {
    let mut rom = Looking::new(true);
    let report = run(&mut rom);
    assert!(
        matches!(report.rom, Some(RomOutcome::Diverged { tick: 3, .. })),
        "{:?}",
        report.rom
    );
}
