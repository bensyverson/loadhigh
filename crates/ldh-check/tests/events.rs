//! Events (rulings ▸ Forty-first round 3, question 130): an event needs no
//! declaration; each binder of `on Event(a, b)` takes the type of the
//! matching argument of the event's `emit`s, and `emit`s of one name that
//! disagree in count or type are D-EMIT-MISMATCH at the later one.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}:{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

const HEAD: &str = "game G { target: dmg, edition: 1 }\n";

#[test]
fn a_binder_takes_the_type_of_its_emits_argument_wherever_the_emit_is() {
    let src = format!(
        "{HEAD}scene Play {{\n  on Scored(p) {{ let n: u8 = p }}\n  var won: bool = true\n  emit Scored(won)\n}}\nstart Play\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected u8 in local n, found bool (p)"),
        "{got:#?}"
    );
}

#[test]
fn emits_that_disagree_in_count_are_refused_at_the_later_one() {
    let src = format!(
        "{HEAD}scene Play {{\n  var a: u8 = 1\n  emit Hit(a)\n  emit Hit(a, a)\n}}\nstart Play\n"
    );
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes 2 values, and the emit at :4 passes 1 value | pass what every emit Hit passes; an event's values take their types from its emits :5:8"
        ]
    );
}

#[test]
fn emits_that_disagree_in_type_are_refused_at_the_later_one() {
    let src = format!(
        "{HEAD}scene Play {{\n  var a: u8 = 1\n  emit Hit(a)\n  emit Hit(true)\n}}\nstart Play\n"
    );
    assert_eq!(
        all(&src),
        vec![
            "D-EMIT-MISMATCH: emit Hit passes bool as value 1, and the emit at :4 passes u8 | pass what every emit Hit passes; an event's values take their types from its emits :5:12"
        ]
    );
}

#[test]
fn emits_that_agree_and_an_event_never_emitted_are_clean() {
    let src = format!(
        "{HEAD}scene Play {{\n  on Hit(p) {{ let n: u8 = p }}\n  on Quiet(q) {{ let m: u8 = q }}\n  var a: u8 = 1\n  emit Hit(a)\n  emit Hit(3)\n}}\nstart Play\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}
