//! `tb.Index` of a table and `rocks.Index` of a pool (rulings ▸
//! Eighty-third round 3; 03 ▸ Tables, Revision 170) are types that behave
//! as `arr.Index` of a top-level array does: an integer in range by
//! construction, a literal in range, a cast or a pair binder over a pool
//! gives one, a subscript by it needs no bounds check, and it is its
//! integer where a number is expected. `tb.Row` stays a distinct type, the
//! table's named form, and what a pair binder over a table gives (rulings
//! ▸ Hundred-seventh round 6). ldh-ir's `Type::Index` names what it counts
//! (`IndexOf`), so each is a typed-AST type (leaf a2iggP).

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
/// literal in range, a pool's pair binder and a cast (a table's row cast
/// to its index), subscripting its collection, and read as its integer.
#[test]
fn a_table_and_a_pool_index_behave_as_an_arrays() {
    let src = format!(
        "{DECLS}var g: tb.Index = 1\n\
var h: ks.Index = 2\n\
fn read(i: tb.Index) -> u8 {{\n  return tb[i].a\n}}\n\
proc p(n: u8) {{\n  let j: tb.Index = g\n  let c = n as tb.Index\n  let a = read(c) + read(0)\n  let w: u8 = j + 1\n  for (k, row) in tb {{\n    let q: tb.Index = k as tb.Index\n    let v = tb[q].a + row.a\n  }}\n  for (s, b) in ks {{\n    let t: ks.Index = s\n  }}\n  if let b = ks[h] {{\n    b.hp = 2\n  }}\n}}\n"
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
    let files = parses(&src);
    assert!(ldh_check::check(&files).runnable().is_some(), "{src}");
}

/// A literal at or past the collection's length is refused as an array's
/// index is.
#[test]
fn a_literal_past_the_collection_is_refused_as_an_arrays_index_is() {
    for (decl, want) in [
        (
            "var i: tb.Index = 2\n",
            "D-LITERAL-RANGE [2] 2 does not fit tb.Index (max 1) in i",
        ),
        (
            "var i: ks.Index = 3\n",
            "D-LITERAL-RANGE [3] 3 does not fit ks.Index (max 2) in i",
        ),
    ] {
        let src = format!("{DECLS}{decl}");
        assert_eq!(shown(&src), [want], "{src}");
    }
}

/// A row is not a table's index, nor an index a row: two types.
#[test]
fn a_row_is_no_tables_index() {
    let src = format!("{DECLS}var i: tb.Index = tb.X\n");
    let got = shown(&src);
    assert!(
        got.len() == 1 && got[0].starts_with("D-TYPE-MISMATCH [tb.X] expected tb.Index"),
        "{got:#?}"
    );
}

/// A subscript of a table or a pool is a place its own index is expected,
/// as an array's is (question 332): another collection's index there is
/// D-TYPE-MISMATCH, and a table's row still indexes its own table.
#[test]
fn another_collections_index_is_no_subscript_of_a_table_or_pool() {
    let head = format!(
        "{DECLS}var arr: u8[2] = [0, 0]\nvar ai: arr.Index = 0\nvar h: ks.Index = 0\nvar ti: tb.Index = 0\n"
    );
    for (body, want) in [
        (
            "let a = tb[ai].a\n",
            "D-TYPE-MISMATCH [ai] expected tb.Index",
        ),
        ("let a = tb[h].a\n", "D-TYPE-MISMATCH [h] expected tb.Index"),
        ("let k = ks[ai]\n", "D-TYPE-MISMATCH [ai] expected ks.Index"),
        ("let k = ks[ti]\n", "D-TYPE-MISMATCH [ti] expected ks.Index"),
        (
            "let k = ks[tb.X]\n",
            "D-TYPE-MISMATCH [tb.X] expected ks.Index",
        ),
        (
            "let a = arr[ti]\n",
            "D-TYPE-MISMATCH [ti] expected arr.Index",
        ),
    ] {
        let src = format!("{head}proc p() {{\n  {body}}}\n");
        let got = shown(&src);
        assert!(
            got.len() == 1 && got[0].starts_with(want),
            "{src}\n{got:#?}"
        );
    }
    let ok = format!("{head}proc p() {{\n  let a = tb[tb.X].a + tb[ti].a\n  let k = ks[h]\n}}\n");
    assert_eq!(shown(&ok), Vec::<String>::new(), "{ok}");
}
