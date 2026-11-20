//! `tb.Index` of a table and `rocks.Index` of a pool run as an array's
//! index does (rulings ▸ Eighty-third round 3; design part 03 ▸ Tables,
//! Revision 170): a literal and a cast give one (a table's pair binder
//! gives its row, cast to the index here; rulings ▸ Hundred-seventh round
//! 6), it indexes its collection, and a cast past the rows or the capacity
//! is the bounds debug check.

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

fn outcome(body: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let src = format!("game T {{ target: dmg, edition: 1 }}\n{body}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(ticks, &[]))
}

fn records(body: &str) -> Vec<TraceRecord> {
    outcome(body, 1).unwrap_or_else(|e| panic!("{body}\n{e:?}"))
}

#[test]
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
    let q: tb.Index = k as tb.Index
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

const ROCKS: &str = "var a: u8 = 0
var b: u8 = 0
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[3]
";

/// A pool's index from a literal, a cast and a parameter subscripts the
/// pool, its value the slot's member or `none`.
#[test]
fn a_pools_index_reads_its_slots() {
    let src = format!(
        "{ROCKS}var at: rocks.Index = 1
fn id_at(i: rocks.Index) -> u8 {{
  if let r = rocks[i] {{
    return r.id
  }}
  return 0
}}
scene S {{
  spawn Rock(id: 7) in rocks
  spawn Rock(id: 9) in rocks
  yield
  a = id_at(at)
  let n: u8 = 0
  b = id_at(n as rocks.Index) + id_at(2)
  loop {{ yield }}
}}
start S
"
    );
    let r = outcome(&src, 2).unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    let x = r.last().expect("a record");
    assert_eq!((x.vars["a"], x.vars["b"]), (9, 7));
}

/// A cast to a table's or a pool's index past its rows or capacity stops
/// at the bounds check, as a cast to an array's index does.
#[test]
fn a_cast_past_the_collection_is_the_bounds_check() {
    let table = "record R { a: u8 }
table tb: R (a) {
  X: 1
  Y: 2
}
var a: u8 = 0
scene S {
  let n: u8 = 2
  a = tb[n as tb.Index].a
  loop { yield }
}
start S
";
    let pool = format!(
        "{ROCKS}scene S {{
  let n: u8 = 3
  let i = n as rocks.Index
  b = if rocks[i] == none {{ 1 }} else {{ 2 }}
  loop {{ yield }}
}}
start S
"
    );
    for (src, len) in [(table.to_owned(), 2_usize), (pool, 3)] {
        match outcome(&src, 1) {
            Err(RunError::Debug {
                check: DebugCheck::Bounds { index, len: l },
                ..
            }) if usize::try_from(index) == Ok(len) && l == len => {}
            other => panic!("{src}\n{other:?}"),
        }
    }
}
