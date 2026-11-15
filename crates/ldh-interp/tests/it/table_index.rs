//! `tb.Index` of a table runs as an array's index does (rulings ▸
//! Eighty-third round 3; design part 03 ▸ Tables, Revision 170): a
//! literal, a cast and a pair binder give one, and it indexes the table.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn records(body: &str) -> Vec<TraceRecord> {
    let src = format!("game T {{ target: dmg, edition: 1 }}\n{body}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{src}\n{e:?}"))
}

/// Red: the checker gives `tb.Index` no type yet (ldh-ir has no index of a
/// table; leaf a2iggP's report), so the program has no typed AST
/// (D-CHECKER-GAP). The interpreter runs tables since leaf vCXL0o
/// (tests/it/tables.rs); `tb.Index` needs ldh-ir's type for it.
#[test]
#[ignore = "red: no typed AST type for tb.Index (D-CHECKER-GAP); leaf a2iggP"]
fn a_tables_index_reads_its_rows() {
    let r = records(
        "record R { a: u8 }
table tb: R (a) {
  X: 10
  Y: 20
  Z: 30
}
var at: tb.Index = 1
var read: u8 = 0
var cast: u8 = 0
var sum: u8 = 0
fn get(i: tb.Index) -> u8 {
  return tb[i].a
}
scene S {
  read = get(at)
  let n: u8 = 2
  cast = tb[n as tb.Index].a
  for (k, row) in tb {
    let q: tb.Index = k
    sum = sum + tb[q].a
  }
  loop { yield }
}
start S
",
    );
    let vars = &r.last().expect("a tick").vars;
    assert_eq!(
        [vars["read"], vars["cast"], vars["sum"]],
        [20, 30, 60],
        "{vars:?}"
    );
}
