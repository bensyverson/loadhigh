//! The interpreter's placement for `ldh run --shot` names the scenes that
//! hold each parted sprite from ldh-lower's `holds`, the table the ROM's
//! stream reads (question 803 (a); leaf 1gx7cK), so a mid-scene assignment
//! streams on both.

const SOURCE: &str = "game P { target: dmg, edition: 1 }
sprite lead 8x16 (rest) part who (a, b)
actor Singer 8x16 sprite lead { }
scene S {
  spawn Singer
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";

#[test]
fn the_shot_placement_holds_what_the_lowering_holds() {
    let parses = vec![ldh_syntax::check("p.ldh", SOURCE)];
    let checked = ldh_check::check(&parses);
    let typed = checked.runnable().expect("checks");
    let p = ldh::shot::placement(&checked, typed, Vec::new());
    let want: std::collections::BTreeSet<_> = [("S".to_owned(), "lead".to_owned())].into();
    assert_eq!(p.holds, want);
    assert_eq!(ldh_lower::holds(&checked).unwrap(), want);
}
