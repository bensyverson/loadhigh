//! Unary minus on `fx` and `px` is overflow-checked as `+ - * /` are
//! (rulings ▸ Seventy-eighth round 3; 04 §6): where a checker folds a
//! negation whose value its type does not hold, it reports it as it reports
//! the binary operators' folds. Each case pairs a negation with a sum of the
//! same value and place.

use ldh_check::core_lang::debug::elaborated;

fn parses(src: &str) -> Vec<ldh_syntax::Parse> {
    let p = vec![ldh_syntax::check("t.ldh", src)];
    assert!(p[0].errors().is_empty(), "{:?}\n{src}", p[0].errors());
    p
}

/// Today's checker's codes.
fn today(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// The elaborator's codes.
fn core(src: &str) -> Vec<String> {
    elaborated(&parses(src))
        .diags
        .iter()
        .map(|d| d.split_once(' ').map_or(d.as_str(), |(c, _)| c).to_owned())
        .collect()
}

const PAIRS: [(&str, &str); 4] = [
    ("var w: fx = -(-128.0)\n", "var w: fx = 127.0 + 1.0\n"),
    ("var w: px = -(-32768.0)\n", "var w: px = 32767.0 + 1.0\n"),
    (
        "let A = -128.0\nlet C = -A\nvar r: fx = C\n",
        "let A = 127.0\nlet C = A + 1.0\nvar r: fx = C\n",
    ),
    (
        "let A = -32768.0\nlet C = -A\nvar r: px = C\n",
        "let A = 32767.0\nlet C = A + 1.0\nvar r: px = C\n",
    ),
];

#[test]
fn a_folded_negation_past_its_type_is_reported_as_a_folded_sum_is() {
    for (neg, sum) in PAIRS {
        assert_eq!(core(neg), ["D-LITERAL-RANGE"], "{neg}");
        assert_eq!(core(neg), core(sum), "{neg} vs {sum}");
        assert_eq!(today(neg), today(sum), "today's checker: {neg} vs {sum}");
    }
}

#[test]
fn a_folded_negation_its_type_holds_is_clean() {
    for src in [
        "var w: fx = -(-127.0)\n",
        "var w: fx = -128.0\n",
        "var w: px = -(-32767.0)\n",
        "let A = -127.0\nlet C = -A\nvar r: fx = C\n",
    ] {
        assert_eq!(core(src), Vec::<String>::new(), "{src}");
        assert_eq!(today(src), Vec::<String>::new(), "today's checker: {src}");
    }
}
