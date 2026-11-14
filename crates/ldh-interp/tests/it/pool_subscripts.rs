//! A pool's subscript `xs[i]` (03 ▸ Optional references: a pool
//! subscript is `Kind?`; 03 ▸ Pool parameters, Revision 151: a pool
//! parameter's is `K?` or `P?`): the member in slot `i` of the pool, `none`
//! for a slot that holds no live member, and an index past the pool's
//! capacity a debug check, as an array's index out of range is (04 ▸ 6;
//! question 433). Whether a pool parameter may be subscripted at all is
//! question 431 (recommended: allow); built as the checker types it.

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

const ROCKS: &str = "var a: u8 = 0\nvar b: u8 = 0\nvar e: bool = false\n\
                     actor Rock 8x8 {\n  id: u8 = 0\n  loop { yield }\n}\n\
                     pool rocks: Rock[3]\n";

/// A pool parameter's subscript reads the member in that slot of the pool
/// passed, and `none` for a slot with no member.
#[test]
fn a_pool_parameters_subscript_reads_its_slot() {
    let src = format!(
        "{ROCKS}proc look(xs: pool Rock, i: u8) {{\n  if let r = xs[i] {{\n    a = r.id\n  }}\n  e = xs[2] == none\n}}\n\
         scene S {{\n  spawn Rock(id: 7) in rocks\n  spawn Rock(id: 9) in rocks\n  yield\n  look(rocks, 1)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = outcome(&src, 2).unwrap_or_else(|e| panic!("{e:?}"));
    let x = r.last().expect("a record");
    assert_eq!((x.vars["a"], x.vars["e"]), (9, 1));
}

/// A protocol pool parameter's subscript is a `P?`: its protocol's fields
/// read through it once unwrapped.
#[test]
fn a_protocol_pool_parameters_subscript_reads_its_slot() {
    let src = "var a: u8 = 0\nprotocol Hurt { hp: u8 }\n\
               actor Rock: Hurt 8x8 {\n  hp: u8 = 4\n  loop { yield }\n}\n\
               pool rocks: Rock[2]\n\
               proc look(xs: pool Hurt) {\n  if let r = xs[0] {\n    a = r.hp\n  }\n}\n\
               scene S {\n  spawn Rock(hp: 6) in rocks\n  yield\n  look(rocks)\n  loop { yield }\n}\nstart S\n";
    let r = outcome(src, 2).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.last().expect("a record").vars["a"], 6);
}

/// A declared pool's subscript reads the same way; a member reserved this
/// tick is not live yet and reads `none`, as `first` and `for` see it, and
/// so does one killed this tick.
#[test]
fn a_declared_pools_subscript_reads_live_members_only() {
    let src = format!(
        "{ROCKS}scene S {{\n  spawn Rock(id: 7) in rocks\n  e = rocks[0] == none\n  yield\n  \
         if let r = rocks[0] {{\n    a = r.id\n    kill r\n  }}\n  b = if rocks[0] == none {{ 1 }} else {{ 2 }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = outcome(&src, 2).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r[0].vars["e"], 1);
    let x = r.last().expect("a record");
    assert_eq!((x.vars["a"], x.vars["b"]), (7, 1));
}

/// An index past the pool's capacity is a debug check, as an array index
/// out of range is.
#[test]
fn a_pool_subscript_past_the_capacity_is_a_debug_check() {
    let src = format!(
        "{ROCKS}proc look(xs: pool Rock, i: u8) {{\n  e = xs[i] == none\n}}\n\
         scene S {{\n  yield\n  look(rocks, 3)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    match outcome(&src, 2) {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: 3, len: 3 },
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}
