//! The layout map ldh-lower writes for each order program is one the
//! oracle's run plan accepts (criterion 6dI's reader side): every path at
//! an absolute address, so the plan needs no symbol from the ROM's `.sym`
//! but `$ready`'s.

use ldh_oracle::gbcli::{Plan, Symbols};

use crate::support::repo;

#[test]
fn the_plan_reads_every_order_programs_lowered_layout() {
    let dir = repo().join("fixtures/programs");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| {
            n.starts_with("r13-") || n.starts_with("r19-") || n == "das.ldh" || n == "event.ldh"
        })
        .collect();
    names.sort();
    assert_eq!(names.len(), 17, "{names:?}");
    for name in names {
        let text = std::fs::read_to_string(dir.join(&name)).unwrap();
        let parses = vec![ldh_syntax::check(&name, &text)];
        let checked = ldh_check::check(&parses);
        let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
        let layout = ldh_lower::layout_map(&lir);
        let plan = Plan::new(&layout, &Symbols::parse(""));
        assert!(plan.is_ok(), "{name}: {:?}", plan.err());
    }
}
