//! Leaf KNZLgX: a refusal names its construct (crates/ldh-lower/src
//! naming.rs): the expression's kind, the built-in, the name's
//! resolution, the callee, and for a type with no layout the part inside
//! it that has none, never the author's identifier, so
//! scripts/build_survey.py groups one construct into one row.

use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

fn refused_as(body: &str, want: &str) {
    let text = format!("{HEAD}{body}");
    match lower_text("p", &text) {
        Err(LowerError::Unsupported { what, .. }) => assert_eq!(what, want),
        other => panic!("not refused as {want}: {other:?}"),
    }
}

// Leaf lIr5KS: a `var` of stored text, an array of texts and a record
// holding one lower now; these name a part with no layout still (a ring
// of more than 256 bytes of items).
#[test]
fn a_var_of_stored_text_lowers() {
    let text = format!("{HEAD}var t: text = \"HI\"\nscene S {{ loop {{ yield }} }}\nstart S\n");
    assert!(lower_text("p", &text).is_ok());
}

#[test]
fn a_var_of_a_record_names_the_field_type_with_no_layout() {
    refused_as(
        "record Line { who: u8, says: ring<u16, 200> }\nvar l: Line\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding a record holding a ring of `u16`s",
    );
}

#[test]
fn a_var_of_an_array_of_rings_names_its_elements() {
    refused_as(
        "var ts: ring<u16, 200>[2]\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding an array of rings of `u16`s",
    );
}

#[test]
fn a_var_of_a_ring_names_its_items() {
    // A ring of up to 256 bytes of items lowers (leaf lIr5KS); a larger
    // one has no layout.
    refused_as(
        "var q: ring<u16, 200> = []\nscene S { loop { yield } }\nstart S\n",
        "a `var` holding a ring of `u16`s",
    );
}

/// `clear` and `blit` lower now (patterns.md Errata 230 and 260), so
/// `abs` called for nothing stands for the built-in statements the
/// backend refuses.
#[test]
fn a_built_in_statement_names_the_built_in() {
    refused_as(
        "var n: i8 = 0\nscene S {\n  abs(n)\n  loop { yield }\n}\nstart S\n",
        "a call of the built-in `abs` as a statement",
    );
}

#[test]
fn a_built_in_value_names_the_built_in() {
    refused_as(
        "var a: fx = 1.5\nvar n: fx = 0\nscene S {\n  every frame { n = round(a) }\n  loop { yield }\n}\nstart S\n",
        "the built-in `round` as a value",
    );
}

/// The checker refuses a read of `bg.pal` (D-PALETTE-WRITE-ONLY, rulings ▸
/// Hundred-twenty-sixth round 1) and its tree holds none, so the read is
/// put into an accepted tree by hand, `inverted == inverted` made
/// `bg.pal == inverted`, and the verdict forced (project/gotchas.md ▸ An
/// executor guard the checker pre-empts).
#[test]
fn a_name_names_its_resolution_not_its_spelling() {
    use ldh_ir::ast::{BuiltinValue, Clause, ExprKind, Name, StmtKind, Verdict};
    let text = format!(
        "{HEAD}palette inverted (black, darkgray, lightgray, white)\nvar n: u8 = 0\nscene S {{\n  if inverted == inverted {{ n = 1 }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parses = vec![ldh_syntax::check("p.ldh", &text)];
    let mut checked = ldh_check::check(&parses);
    assert!(checked.typed.runnable(), "{:?}", checked.diagnostics);
    let StmtKind::If { clauses, .. } = &mut checked.typed.scenes[0].script.block[0].kind else {
        panic!("the if");
    };
    let [Clause::Test(cond)] = clauses.as_mut_slice() else {
        panic!("one test");
    };
    let ExprKind::Binary { lhs, .. } = &mut cond.kind else {
        panic!("the comparison");
    };
    lhs.kind = ExprKind::Name(Name::Builtin(BuiltinValue::BgPal));
    checked.typed.verdict = Verdict::Accepted;
    match ldh_lower::lower(&checked) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert_eq!(what, "a use of the built-in name `bg.pal`");
        }
        other => panic!("not refused: {:?}", other.map(|_| ())),
    }
}

/// Leaf 0w3hq4: a menu whose `start` is known only at the `await` is a
/// site per item the start can name (picked_waits.rs), past 16 refused by
/// name; 16 lower.
#[test]
fn a_run_time_menu_start_past_sixteen_sites_is_refused() {
    let items = |n: usize| {
        (0..n)
            .map(|i| format!("\"I{i}\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let body = |n: usize| {
        format!(
            "var pos: u8 = 0\nscene S {{\n  let c = await menu [{}] start pos\n  loop {{ yield }}\n}}\nstart S\n",
            items(n)
        )
    };
    if let Err(e) = lower_text("p", &format!("{HEAD}{}", body(16))) {
        panic!("16 sites: {e}");
    }
    refused_as(
        &body(17),
        "a menu laid out as more than 16 sites (a site per value of its run-time `start`, times its texts' picks)",
    );
}
