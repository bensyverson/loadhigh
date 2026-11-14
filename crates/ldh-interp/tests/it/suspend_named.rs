//! A named `suspend` (04 ▸ 5): `suspend walkers, shots { }` freezes named
//! pools or kinds, and nested suspensions union; whether a second named
//! suspension by another trail waits for the first is question 429's open
//! part, and the interpreter keeps the reading it has (it waits).

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// Three kinds, each counting its own turns in `a`, `b` and `c`, and a
/// scene that spawns one of each and then runs `stmts`.
fn counted(stmts: &str, ticks: u32) -> Vec<(i64, i64, i64)> {
    let src = format!(
        "{HEAD}var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\n\
         actor A 8x8 {{\n  every frame {{ a += 1 }}\n}}\n\
         actor B 8x8 {{\n  every frame {{ b += 1 }}\n}}\n\
         actor C 8x8 {{\n  every frame {{ c += 1 }}\n}}\n\
         scene S {{\n  spawn A\n  spawn B\n  spawn C\n  yield\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r: Vec<TraceRecord> = run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    r.iter()
        .map(|x| (x.vars["a"], x.vars["b"], x.vars["c"]))
        .collect()
}

/// While a `suspend B` runs inside a `suspend A` of the same trail, both
/// kinds are frozen; when the inner body ends only A stays frozen (the
/// inner suspension has ended at its statement).
#[test]
fn nested_named_suspends_by_one_trail_freeze_the_union() {
    let seen = counted(
        "  suspend A {\n    suspend B {\n      wait 2\n    }\n    wait 2\n  }",
        7,
    );
    assert_eq!(
        seen,
        [
            (0, 0, 0),
            (0, 0, 1),
            (0, 0, 2),
            (0, 1, 3),
            (0, 2, 4),
            (1, 3, 5),
            (2, 4, 6)
        ]
    );
}

/// A `suspend others` nested in a `suspend A` freezes everything else
/// while it runs, then only A again.
#[test]
fn suspend_others_nested_in_a_named_one_freezes_all_then_the_named() {
    let seen = counted(
        "  suspend A {\n    suspend others {\n      wait 2\n    }\n    wait 2\n  }",
        7,
    );
    assert_eq!(
        seen,
        [
            (0, 0, 0),
            (0, 0, 0),
            (0, 0, 0),
            (0, 1, 1),
            (0, 2, 2),
            (1, 3, 3),
            (2, 4, 4)
        ]
    );
}

/// Two branches of one `par` are one trail, so the second's suspension
/// nests in the first's; the first's body ends first, and what stays
/// frozen is the second's set, not the first's (the union is of the
/// suspensions still in force, whichever ended).
#[test]
fn sibling_branches_suspensions_end_each_their_own_set() {
    let seen = counted(
        "  par {\n    suspend A {\n      wait 2\n    }\n  } with {\n    suspend B {\n      wait 4\n    }\n  }",
        7,
    );
    assert_eq!(
        seen,
        [
            (0, 0, 0),
            (0, 0, 1),
            (0, 0, 2),
            (1, 0, 3),
            (2, 0, 4),
            (3, 1, 5),
            (4, 2, 6)
        ]
    );
}

/// A race's losing branch that holds a `suspend B` nested in the trail's
/// `suspend A` is aborted at the race's end, and its suspension ends there:
/// B runs again while A stays frozen.
#[test]
fn an_aborted_branchs_named_suspend_ends_at_the_race() {
    let seen = counted(
        "  suspend A {\n    race {\n      wait 2\n    } with {\n      suspend B {\n        wait 9\n      }\n    }\n    wait 2\n  }",
        7,
    );
    assert_eq!(
        seen,
        [
            (0, 0, 0),
            (0, 0, 1),
            (0, 0, 2),
            (0, 1, 3),
            (0, 2, 4),
            (1, 3, 5),
            (2, 4, 6)
        ]
    );
}

/// Question 429's open part, kept as built: a named suspension reached by
/// another trail while one is in force waits for it to end, as two
/// `suspend others` do (04 ▸ 5), and its body begins at its turn in the
/// tick the first ends. The scene counts ticks in `now` ahead of its
/// script, so C's body records the tick it began.
#[test]
fn a_second_named_suspension_by_another_trail_waits_for_the_first() {
    let src = format!(
        "{HEAD}var now: u8 = 0\nvar s: u8 = 0\n\
         actor A 8x8 {{\n}}\n\
         actor B 8x8 {{\n}}\n\
         actor C 8x8 {{\n  suspend A {{\n    s = now\n  }}\n  loop {{ yield }}\n}}\n\
         scene S {{\n  every frame {{ now += 1 }}\n  spawn A\n  spawn B\n  spawn C\n  yield\n  \
         suspend B {{\n    wait 3\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(6, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.last().expect("a record").vars["s"], 5);
}

/// `suspend shots { }` names a pool: its members are frozen, and a member
/// of the same kind in another pool is not (04 ▸ 5: "freezes named pools
/// or kinds").
#[test]
fn a_named_suspend_freezes_a_named_pool() {
    let src = format!(
        "{HEAD}var a: u8 = 0\nvar b: u8 = 0\n\
         actor Shot 8x8 {{\n  id: u8 = 0\n  every frame {{\n    if id == 1 {{\n      a += 1\n    }} else {{\n      b += 1\n    }}\n  }}\n}}\n\
         pool shots: Shot[2]\npool sparks: Shot[2]\n\
         scene S {{\n  spawn Shot(id: 1) in shots\n  spawn Shot(id: 2) in sparks\n  yield\n  \
         suspend shots {{\n    wait 3\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(6, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    let seen: Vec<(i64, i64)> = r.iter().map(|x| (x.vars["a"], x.vars["b"])).collect();
    assert_eq!(seen, [(0, 0), (0, 1), (0, 2), (0, 3), (1, 4), (2, 5)]);
}

/// One `suspend` may name a pool and a kind together: both are frozen, and
/// the same kind's members in another pool are not.
#[test]
fn a_named_suspend_freezes_a_pool_and_a_kind_named_together() {
    let src = format!(
        "{HEAD}var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\n\
         actor Shot 8x8 {{\n  id: u8 = 0\n  every frame {{\n    if id == 1 {{\n      a += 1\n    }} else {{\n      b += 1\n    }}\n  }}\n}}\n\
         actor C 8x8 {{\n  every frame {{ c += 1 }}\n}}\n\
         pool shots: Shot[2]\npool sparks: Shot[2]\n\
         scene S {{\n  spawn Shot(id: 1) in shots\n  spawn Shot(id: 2) in sparks\n  spawn C\n  yield\n  \
         suspend shots, C {{\n    wait 3\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(6, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    let seen: Vec<(i64, i64, i64)> = r
        .iter()
        .map(|x| (x.vars["a"], x.vars["b"], x.vars["c"]))
        .collect();
    assert_eq!(
        seen,
        [
            (0, 0, 0),
            (0, 1, 0),
            (0, 2, 0),
            (0, 3, 0),
            (1, 4, 1),
            (2, 5, 2)
        ]
    );
}
