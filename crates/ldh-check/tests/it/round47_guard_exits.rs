//! Rulings ▸ Forty-seventh round 10: a guard's `else` leaves a `race` or a
//! `par` by `return`, `break`, `continue` or `goto`, running each one's
//! `finally` on the way out (04 §3). What the checker owes those exits: no
//! refusal of a correct program, and the CFG's wait-free paths followed
//! out of the branch (effects/cfg.rs ▸ paths), so a loop whose only way
//! back to its head is a guard's `continue` or `break` out of a branch is
//! still held to D-LOOP-WITHOUT-WAIT.

fn codes(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

const DECLS: &str = "var flag: bool = false\nvar g: u8 = 0\n";

#[test]
fn return_and_goto_out_of_a_race_or_a_par_are_clean() {
    let src = format!(
        "{DECLS}task r() {{
  race {{
    guard flag else {{ return }}
    wait 1
  }} with {{
    wait 2
  }} finally {{
    g = 1
  }}
}}
task p() {{
  par {{
    guard flag else {{ return }}
    wait 1
  }} with {{
    wait 2
  }}
}}
scene S {{
  race {{
    guard flag else {{ goto S }}
    wait 1
  }} with {{
    wait 2
  }} finally {{
    g = 2
  }}
  par {{
    guard flag else {{ goto S }}
    wait 1
  }} with {{
    wait 2
  }}
}}
"
    );
    assert_eq!(codes(&src), Vec::<String>::new());
}

#[test]
fn break_and_continue_out_of_a_race_with_a_wait_after_are_clean() {
    let src = format!(
        "{DECLS}task t() {{
  loop {{
    race {{
      guard flag else {{
        wait 1
        continue
      }}
      wait 1
    }} with {{
      wait 2
    }} finally {{
      g = 1
    }}
  }}
}}
"
    );
    assert_eq!(codes(&src), Vec::<String>::new());
}

/// effects/cfg.rs ▸ paths read a race's and a par's branches for their
/// path through only, so a `continue` out of a branch with no wait before
/// it was no path back to the loop's head.
#[test]
fn a_guards_continue_out_of_a_race_or_a_par_is_a_path_back() {
    let src = format!(
        "{DECLS}task r() {{
  loop {{
    race {{
      guard flag else {{ continue }}
      wait 1
    }} with {{
      wait 2
    }} finally {{
      g = 1
    }}
  }}
}}
task p() {{
  loop {{
    par {{
      guard flag else {{ continue }}
      wait 1
    }} with {{
      wait 2
    }}
  }}
}}
"
    );
    assert_eq!(
        codes(&src),
        ["D-LOOP-WITHOUT-WAIT :4", "D-LOOP-WITHOUT-WAIT :16"]
    );
}

/// The same for a `break` out of a branch: the inner `loop` ends there, so
/// the outer one comes back to its head with no wait.
#[test]
fn a_guards_break_out_of_a_race_ends_the_loop_around_it() {
    let src = format!(
        "{DECLS}task r() {{
  loop {{
    loop {{
      race {{
        guard flag else {{ break }}
        wait 1
      }} with {{
        wait 2
      }}
    }}
  }}
}}
"
    );
    assert_eq!(codes(&src), ["D-LOOP-WITHOUT-WAIT :4"]);
}
