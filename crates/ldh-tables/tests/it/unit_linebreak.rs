use ldh_tables::*;

/// Every character of `s` but the ASCII spaces that separate them.
fn all(s: &str, class: BreakClass) {
    for c in s.chars().filter(|c| *c != ' ') {
        assert_eq!(break_class(c), class, "{c:?} U+{:04X}", c as u32);
    }
}

#[test]
fn each_row_of_05s_table() {
    all(
        ". , ; : ! ? ) ] \u{bb} \u{201d} \u{2019} \u{2026} \u{3002} \u{3001} \u{300d} \u{300f} \u{ff09} \u{30fc}",
        BreakClass::Closing,
    );
    all(
        "\u{3041} \u{3043} \u{3045} \u{3047} \u{3049} \u{3063} \u{3083} \u{3085} \u{3087} \u{308e}",
        BreakClass::Closing,
    );
    all(
        "\u{30a1} \u{30a3} \u{30a5} \u{30a7} \u{30a9} \u{30c3} \u{30e3} \u{30e5} \u{30e7} \u{30ee} \u{30f5} \u{30f6}",
        BreakClass::Closing,
    );
    // Rulings ▸ Hundred-twenty-fourth round 5 (question 986): the
    // full-width forms of the row's punctuation.
    all(
        "\u{ff01} \u{ff1f} \u{ff0c} \u{ff0e} \u{ff1a} \u{ff1b}",
        BreakClass::Closing,
    );
    all(
        "( [ \u{ab} \u{201c} \u{2018} \u{bf} \u{a1} \u{300c} \u{300e} \u{ff08}",
        BreakClass::Opening,
    );
    // Ruling 33 (05 Revision 13): U+3000, the ideographic space, is a
    // space. This pin said Other before the ruling.
    all(" \u{3000}", BreakClass::Space);
    all("\u{a0}\u{202f}", BreakClass::NoBreakSpace);
    all("- \u{2013} \u{2014}", BreakClass::Dash);
    all(
        "\u{3040} \u{3042} \u{30a2} \u{30ff} \u{4e00} \u{9fff} \u{65e5}",
        BreakClass::Cjk,
    );
    all("a Z 0 \u{e9} \u{ac00} \u{2015} ' \u{9}", BreakClass::Other);
}

use BreakClass::*;

/// 05 ▸ How classes combine, the pair table: rows and columns closing,
/// opening, no-break space, dash, CJK, other; `B` a break.
const PAIRS_05: [(BreakClass, &str); 6] = [
    (Closing, "-B--B-"),
    (Opening, "------"),
    (NoBreakSpace, "------"),
    (Dash, "-B--BB"),
    (Cjk, "-B--BB"),
    (Other, "----B-"),
];

const ORDER: [BreakClass; 6] = [Closing, Opening, NoBreakSpace, Dash, Cjk, Other];

#[test]
fn every_cell_of_the_pair_table() {
    assert_eq!(PAIR_CLASSES, ORDER);
    for (before, row) in PAIRS_05 {
        for (after, cell) in ORDER.iter().zip(row.chars()) {
            let want = cell == 'B';
            assert_eq!(
                break_allowed(before, Gap::Adjacent, *after),
                want,
                "{before:?} then {after:?}"
            );
        }
    }
}

/// 05 ▸ Spaces: a run between X and Y breaks unless X is opening or Y
/// is closing or dash, whatever the pair table says.
#[test]
fn every_cell_of_the_space_rule() {
    for before in ORDER {
        for after in ORDER {
            let want = before != Opening && !matches!(after, Closing | Dash);
            assert_eq!(
                break_allowed(before, Gap::Spaces, after),
                want,
                "{before:?}, spaces, {after:?}"
            );
        }
    }
}

/// A space is the gap, never X or Y: a caller that collapses runs never
/// passes one, and one that does gets no break.
#[test]
fn a_space_on_either_side_is_no_break() {
    for gap in [Gap::Adjacent, Gap::Spaces] {
        assert!(break_allowed(Other, gap, Cjk), "the control, {gap:?}");
        for other in ORDER {
            assert!(!break_allowed(Space, gap, other));
            assert!(!break_allowed(other, gap, Space));
        }
    }
}
