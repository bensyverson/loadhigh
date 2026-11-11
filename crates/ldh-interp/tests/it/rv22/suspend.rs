//! `suspend others` (04 ▸ 5): nesting, the first issuer winning, and the
//! suspension ending however its body is left.

use ldh_ir::Button::A;

use super::{COUNTER, records, var};

/// 04 ▸ 5: nested suspensions union, so the outer one holds until its own
/// body ends (tick 7); P first runs then and counts from tick 8.
#[test]
fn a_nested_suspend_keeps_the_outer_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  spawn P
  suspend others {{
    suspend others {{
      wait 2
    }}
    wait 5
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 10, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 0, 0, 0, 1, 2]);
}

/// 04 ▸ 5: the freeze ends at the statement that leaves the body; a `break`
/// out of it in tick 2 lets P run from tick 2.
#[test]
fn a_break_out_of_a_suspend_body_ends_the_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  spawn P
  loop {{
    suspend others {{
      wait 2
      break
    }}
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 6, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 1, 2, 3]);
}

/// 04 ▸ 4: a race's losing branch is aborted; a suspension in it is a body
/// that no longer runs, so it ends when the race ends (tick 3).
#[test]
fn a_lost_branch_ends_its_suspension() {
    let src = format!(
        "{COUNTER}var f: u8 = 0
scene S {{
  spawn P
  race {{
    suspend others {{
      wait 50
    }}
  }} with {{
    wait 3
  }} finally {{
    f += 1
  }}
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 6, &[]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 1, 1, 1]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 1, 2]);
}

/// 04 ▸ 5: of two `suspend others` issuers in one tick one wins and the
/// other's suspension begins when the first's ends; neither is lost. Here
/// Q's handler, entered by the scene's `emit` in tick 1, suspends to tick
/// 5, and the scene's handler then suspends to tick 3. Whichever wins, P
/// (last in the walk) is frozen through tick 4.
#[test]
fn a_second_issuer_does_not_drop_the_first_suspension() {
    let src = "var n: u8 = 0
actor Q 8x8 {
  on go {
    suspend others {
      wait 4
    }
  }
  loop { yield }
}
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
scene S {
  on press a {
    emit go
    suspend others {
      wait 2
    }
  }
  spawn Q
  spawn P
  loop { yield }
}
start S
";
    let r = records(src, 6, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n")[..5], [0; 5]);
}

/// The later issuer above begins when Q's suspension ends: frozen at its
/// `suspend others` from tick 1, the scene's handler issues at its turn in
/// tick 6 and holds to tick 8, so P counts from tick 8.
#[test]
fn a_later_issuer_suspends_when_the_first_ends() {
    let src = "var n: u8 = 0
actor Q 8x8 {
  on go {
    suspend others {
      wait 4
    }
  }
  loop { yield }
}
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
scene S {
  on press a {
    emit go
    suspend others {
      wait 2
    }
  }
  spawn Q
  spawn P
  loop { yield }
}
start S
";
    let r = records(src, 10, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 0, 0, 0, 1, 2]);
}

/// The scene runs `script` beside a counting P; P's count in each tick.
fn counted(script: &str, ticks: u32) -> Vec<i64> {
    let src =
        format!("{COUNTER}scene S {{\n  spawn P\n{script}\n  loop {{ yield }}\n}}\nstart S\n");
    var(&records(&src, ticks, &[]), "n")
}

/// The plain path: the body's end ends the suspension at the statement.
#[test]
fn the_end_of_a_suspend_body_ends_the_suspension() {
    assert_eq!(
        counted("  suspend others {\n    wait 2\n  }", 6),
        [0, 0, 0, 1, 2, 3]
    );
}

/// A `continue` out of the body ends it too.
#[test]
fn a_continue_out_of_a_suspend_body_ends_the_suspension() {
    assert_eq!(
        counted(
            "  repeat 1 {\n    suspend others {\n      wait 2\n      continue\n    }\n  }",
            6
        ),
        [0, 0, 0, 1, 2, 3]
    );
}

/// A `break` out of a suspend body inside a race branch leaves the body,
/// the branch and the race.
#[test]
fn a_break_out_of_a_suspend_in_a_race_branch_ends_the_suspension() {
    assert_eq!(
        counted(
            "  loop {\n    race {\n      suspend others {\n        wait 2\n        break\n      }\n    } with {\n      wait 9\n    }\n  }",
            6
        ),
        [0, 0, 0, 1, 2, 3]
    );
}

/// A `return` out of a handler's suspend body ends it. The handler's own
/// owner's main script was frozen with the rest, so P first runs in tick
/// 3 and counts from tick 4.
#[test]
fn a_return_out_of_a_suspend_body_ends_the_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  on press a {{
    suspend others {{
      wait 2
      return
    }}
  }}
  spawn P
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 6, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 1, 2]);
}

/// A `goto` in the body: the new scene starts with no suspension.
#[test]
fn a_goto_out_of_a_suspend_body_ends_the_suspension() {
    let src = format!(
        "{COUNTER}scene S {{
  suspend others {{
    wait 2
    goto T
  }}
}}
scene T {{
  spawn P
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 7, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 1, 2]);
}

/// The issuer's own `kill` in its body: the suspension ends when phase 5
/// frees the slot, not at the `kill`, so P (later in the walk) is still
/// frozen in tick 3 and first runs in tick 4 (04 ▸ 5; rulings ▸ Fourteenth
/// round 4).
#[test]
fn a_kill_of_the_issuer_ends_its_suspension_in_phase_5() {
    let src = "var n: u8 = 0
actor K 8x8 {
  suspend others {
    wait 2
    kill
  }
}
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
scene S {
  spawn K
  spawn P
  loop { yield }
}
start S
";
    let r = records(src, 7, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 1, 2]);
}
