//! `tb.Index` of a table and `rocks.Index` of a pool (rulings ▸
//! Eighty-third round 3; 03 ▸ Tables, Revision 170) are types that behave
//! as `arr.Index` of a top-level array does: an integer in range by
//! construction, a literal in range or a pair binder over the collection
//! gives one, a subscript by it needs no bounds check, and it is its
//! integer where a number is expected. `tb.Row` stays a distinct type, the
//! table's named form. Neither is built: ldh-ir's `Type::Index` names a
//! global, and a table or a pool is none, so each needs a typed-AST type
//! of its own and ldh-interp to hold it (leaf a2iggP's report). The probes
//! marked `red: a2iggP` say what the build must give; the last test pins
//! today's gap.

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    [parse]
}

/// Each diagnostic as `CODE [spanned text] message`.
fn shown(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} [{}] {}",
                d.code.name(),
                &src[d.primary.start..d.primary.end],
                d.message
            )
        })
        .collect()
}

const DECLS: &str = "record R { a: u8 }\ntable tb: R (a) {\n  X: 1\n  Y: 2\n}\nactor K 8x8 {\n  hp: u8 = 1\n}\npool ks: K[3]\n";

/// Each collection's index typed wherever a type is written, made by a
/// literal in range, a pair binder and a cast, subscripting its
/// collection, and read as its integer.
#[test]
#[ignore = "red: a2iggP: tb.Index and ks.Index are D-CHECKER-GAP until ldh-ir has an index of a table and of a pool"]
fn a_table_and_a_pool_index_behave_as_an_arrays() {
    let src = format!(
        "{DECLS}var g: tb.Index = 1\n\
var h: ks.Index = 2\n\
fn read(i: tb.Index) -> u8 {{\n  return tb[i].a\n}}\n\
proc p(n: u8) {{\n  let j: tb.Index = g\n  let c = n as tb.Index\n  let a = read(c) + read(0)\n  let w: u8 = j + 1\n  for (k, row) in tb {{\n    let q: tb.Index = k\n    let v = tb[q].a + row.a\n  }}\n  for (s, b) in ks {{\n    let t: ks.Index = s\n  }}\n  if let b = ks[h] {{\n    b.hp = 2\n  }}\n}}\n"
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
    let files = parses(&src);
    assert!(ldh_check::check(&files).runnable().is_some(), "{src}");
}

/// A literal at or past the collection's length is refused as an array's
/// index is.
#[test]
#[ignore = "red: a2iggP: tb.Index and ks.Index are D-CHECKER-GAP until ldh-ir has an index of a table and of a pool"]
fn a_literal_past_the_collection_is_refused_as_an_arrays_index_is() {
    for (decl, want) in [
        (
            "var i: tb.Index = 2\n",
            "D-LITERAL-RANGE [2] 2 does not fit tb.Index (max 1) in var i",
        ),
        (
            "var i: ks.Index = 3\n",
            "D-LITERAL-RANGE [3] 3 does not fit ks.Index (max 2) in var i",
        ),
    ] {
        let src = format!("{DECLS}{decl}");
        assert_eq!(shown(&src), [want], "{src}");
    }
}

/// A row is not a table's index, nor an index a row: two types.
#[test]
#[ignore = "red: a2iggP: tb.Index and ks.Index are D-CHECKER-GAP until ldh-ir has an index of a table and of a pool"]
fn a_row_is_no_tables_index() {
    let src = format!("{DECLS}var i: tb.Index = tb.X\n");
    let got = shown(&src);
    assert!(
        got.len() == 1 && got[0].starts_with("D-TYPE-MISMATCH [tb.X] expected tb.Index"),
        "{got:#?}"
    );
}

/// Today: each declaration is the checker's gap, its one report.
#[test]
fn a_table_or_pool_index_is_still_the_checkers_gap() {
    for decl in ["var i: tb.Index = 0\n", "var i: ks.Index = 0\n"] {
        let src = format!("{DECLS}{decl}");
        let got = shown(&src);
        assert!(
            got.len() == 1 && got[0].starts_with("D-CHECKER-GAP"),
            "{src}\n{got:#?}"
        );
    }
}
