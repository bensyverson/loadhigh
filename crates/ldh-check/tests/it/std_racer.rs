//! std.racer, embedded (leaf 1Kvtb8): 05-kernel-racer ▸ What it looks like
//! in a game checks as written, `use std.racer` and all, and the kernel's
//! members are typed, so a wrong call to one is refused.

const GAME: &str = include_str!("../../../../fixtures/parse/design/05-kernel-racer.L25.ldh");

fn diags(src: &str) -> Vec<(String, u32, String)> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name() != "W-TEXT-NO-FONT")
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect()
}

/// The game with `from` replaced by `to`, which must occur once.
fn with(from: &str, to: &str) -> String {
    assert_eq!(GAME.matches(from).count(), 1, "{from}");
    GAME.replacen(from, to, 1)
}

#[test]
fn the_parts_racer_game_checks_clean_with_use_std_racer() {
    assert!(GAME.contains("use std.racer\n"));
    assert_eq!(diags(GAME), []);
}

#[test]
fn a_racer_step_given_an_argument_of_the_wrong_type_is_refused() {
    let src = with("pad, view.bend)", "pad, true)");
    let got = diags(&src);
    assert!(
        got.iter().any(|(c, l, m)| c == "D-TYPE-MISMATCH"
            && *l == 53
            && m.contains("argument bend of racer.drive")),
        "want D-TYPE-MISMATCH in drive's bend at :53, got {got:#?}"
    );
}

#[test]
fn a_racer_record_read_through_its_type_is_typed() {
    let src = with("done: bool = false", "done: bool = racer.Car()");
    let got = diags(&src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == "D-TYPE-MISMATCH" && *l == 50 && m.contains("racer.Car")),
        "want D-TYPE-MISMATCH naming racer.Car at :50, got {got:#?}"
    );
}

#[test]
fn a_member_std_racer_does_not_declare_is_unknown() {
    let src = with("racer.cruise(others,", "racer.coast(others,");
    let got = diags(&src);
    assert!(
        got.iter()
            .any(|(c, l, _)| c == "D-UNKNOWN-NAME" && *l == 56),
        "want D-UNKNOWN-NAME at :56, got {got:#?}"
    );
}

#[test]
fn rammed_is_a_fn_whose_result_is_a_rival_or_none() {
    let src = with(
        "    let hit = racer.bump(&me, others)\n",
        "    let r = racer.rammed(me, others)\n    let hit = r != none\n",
    );
    assert_eq!(diags(&src), []);
    let src = with(
        "    let hit = racer.bump(&me, others)\n",
        "    let hit: bool = racer.rammed(me, others)\n",
    );
    let got = diags(&src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == "D-TYPE-MISMATCH" && *l == 54 && m.contains("Rival")),
        "want D-TYPE-MISMATCH naming Rival at :54, got {got:#?}"
    );
}
