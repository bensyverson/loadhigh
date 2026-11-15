//! Review rv106's probes of b5f93619 (recycling a running member),
//! 7548e3ac (clear, menu rows, warnings), dfdd921d (blit) and ca2c220d
//! (type nesting and worklists).

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(r: &[TraceRecord], name: &str) -> i64 {
    r.last().expect("a record").vars[name]
}

/// A waiting `when` handler of the pool's oldest member resumes and spawns
/// into its own full pool, replacing itself. The new member's `when`
/// handler, whose condition holds from its spawn, should rise on its first
/// turn, as any fresh member's does (edges start false, lifecycle.rs).
/// scheduler.rs ▸ turn evaluates the old handler's `when` edge after the
/// resume, against the slot's new member, and stores it in the new
/// member's state.
#[test]
fn a_replaced_when_handler_leaves_the_new_members_edge_alone() {
    let src = "var fired: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  when hp >= 1 {\n    if hp == 1 {\n      yield\n      spawn Shot(hp: 9) in shots\n    }\n    if hp == 9 {\n      fired += 1\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 6);
    assert_eq!(var(&r, "fired"), 1, "the new member's when handler rises");
}

/// The control: a fresh member whose `when` condition holds at its spawn
/// rises on its first turn when no old member's trail is in the way.
#[test]
fn a_fresh_members_when_handler_rises_on_its_first_turn() {
    let src = "var fired: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  when hp >= 1 {\n    if hp == 9 {\n      fired += 1\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 9) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 6);
    assert_eq!(var(&r, "fired"), 1);
}

/// The control for F1: the same replacement from the main script, after a
/// `yield`, leaves the new member's `when` handler to rise.
#[test]
fn a_replaced_main_script_leaves_the_new_members_edge_alone() {
    let src = "var fired: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  when hp >= 1 {\n    if hp == 9 {\n      fired += 1\n    }\n  }\n  if hp == 1 {\n    yield\n    spawn Shot(hp: 9) in shots\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 6);
    assert_eq!(var(&r, "fired"), 1);
}

/// `(backlog.visible, tear)` after each tick, or the run's error.
fn display(src: &str, ticks: u32) -> Result<Vec<(u32, u32)>, RunError> {
    let files = parse_clean("t.ldh", src);
    let shape = ldh_interp::TraceShape {
        display: true,
        ..ldh_interp::TraceShape::default()
    };
    crate::support::run_shaped(&files, &input(ticks, &[]), shape).map(|rs| {
        rs.iter()
            .map(|r| {
                let d = r.display.unwrap();
                (d.backlog.visible, d.tear)
            })
            .collect()
    })
}

/// A scene with a one-row top HUD and six overlay rows whose row is
/// `row(r)`, then `clear(fixed)` in an ordinary tick.
fn overlay_clear(row: impl Fn(u8) -> String, head: &str) -> String {
    let texts: String = (3..9)
        .map(|r| format!("  text \"P\" at (0, {}) on fixed\n", row(r)))
        .collect();
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{head}scene S {{\n  hud top 1\n{texts}  wait 1\n  clear(fixed)\n  wait 9\n}}\nstart S\n"
    )
}

/// The checker and the interpreter must agree on which rows clear(fixed)
/// writes (ldh-target's FixedLayer, from each side's reading of the
/// scene's `text … on fixed` rows). With six overlay rows written at a
/// constant row the checker cannot read as a literal (a top-level `let`),
/// the checker sizes one row and passes the program, and the interpreter
/// clears seven rows, 7 × 25 + 8 = 183 > B, and tears the tick.
#[test]
fn clear_fixed_rows_agree_with_the_checker_for_named_rows() {
    let head: String = (3..9).map(|r| format!("let R{r}: u8 = {r}\n")).collect();
    let src = overlay_clear(|r| format!("R{r}"), &head);
    let got = display(&src, 3);
    assert!(
        got.is_ok(),
        "the checker passed it, and the run gave {got:?}"
    );
}

/// The same with a folded expression, `r + 0`.
#[test]
#[ignore = "rv106 F2: clear(fixed) rows differ between checker (literal rows) and interpreter (folded rows)"]
fn clear_fixed_rows_agree_with_the_checker_for_folded_rows() {
    let src = overlay_clear(|r| format!("{r} + 0"), "");
    let got = display(&src, 3);
    assert!(
        got.is_ok(),
        "the checker passed it, and the run gave {got:?}"
    );
}

/// `levels` records `N0` … over `N{levels}`, which holds a `u8 = 1`:
/// `N0` nests `levels + 1` records deep (deep_types.rs's shape).
fn nested_records(levels: usize) -> String {
    let mut src = String::new();
    for i in 0..levels {
        src.push_str(&format!("record N{i} {{ n: N{} }}\n", i + 1));
    }
    src.push_str(&format!("record N{levels} {{ v: u8 = 1 }}\n"));
    src
}

/// Parses and checks on a large thread, asserting the checker accepts,
/// and runs on a thread of `stack` bytes.
fn on_threads(src: &str, ticks: u32, stack: usize) -> Result<Vec<TraceRecord>, RunError> {
    let src = format!("{HEAD}{src}");
    let files = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, || parse_clean("t.ldh", &src))
            .expect("thread")
            .join()
            .expect("parse")
    });
    let checked = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, || ldh_check::check(&files))
            .expect("thread")
            .join()
            .expect("check")
    });
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| (d.code.name(), d.message.clone()))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let inp = input(ticks, &[]);
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(s, || ldh_interp::trace(&checked, &inp))
            .expect("thread")
            .join()
            .expect("run")
    })
}

/// A value nested deeper than any declared place: `brackets` array
/// literals around a record nested to MAX_NESTING, compared inline, so no
/// declared type (depth.rs ▸ check_nesting's places) holds it. The value
/// walks (`Clone`, `Drop`, `PartialEq`) recurse `256 + brackets` deep.
fn deep_temporary(brackets: usize) -> String {
    let open = "[".repeat(brackets);
    let close = "]".repeat(brackets);
    format!(
        "{}var g: N0\nvar h: N0\nvar b: bool = false\nscene S {{\n  b = {open}g{close} == {open}h{close}\n  loop {{ yield }}\n}}\nstart S\n",
        nested_records(255)
    )
}

/// Sound: a temporary nested `256 + 254` deep, built by array literals
/// the checker accepts, which check_nesting does not see (it bounds only
/// declared types), runs on the 2 MiB thread.
#[test]
fn rv106_a_deep_temporary_stops_or_runs_on_2mib() {
    let n = 254;
    let r = on_threads(&deep_temporary(n), 1, 2 << 20);
    assert!(
        r.is_ok()
            || matches!(
                r,
                Err(RunError::Limit {
                    limit: ldh_interp::Limit::Depth,
                    ..
                })
            ),
        "{r:?}"
    );
}

/// The same temporary at the top of a spawn chain `n` long (deep_types.rs
/// ▸ spawn_chain_with), the deepest actor's default comparing it.
fn deep_temporary_in_chain(n: usize, brackets: usize) -> String {
    let open = "[".repeat(brackets);
    let close = "]".repeat(brackets);
    let mut src = format!("{}var g: N0\nvar h: N0\n", nested_records(255));
    for i in 0..n {
        let extra = if i + 1 == n {
            format!("  b: bool = {open}g{close} == {open}h{close}\n")
        } else {
            String::new()
        };
        src.push_str(&format!(
            "proc mk{i}() -> u8 {{\n  spawn K{i}\n  return 1\n}}\nactor K{i} 8x8 {{\n  w: u8 = mk{}()\n{extra}  loop {{ yield }}\n}}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "proc mk{n}() -> u8 {{\n  return 1\n}}\nscene S {{\n  spawn K0\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

#[test]
fn rv106_a_deep_temporary_atop_a_spawn_chain_stops_or_runs() {
    let n = 250;
    let chain = 109;
    let r = on_threads(&deep_temporary_in_chain(chain, n), 1, 2 << 20);
    assert!(
        r.is_ok()
            || matches!(
                r,
                Err(RunError::Limit {
                    limit: ldh_interp::Limit::Depth,
                    ..
                })
            ),
        "{r:?}"
    );
}

/// `levels` records each holding the next twice, over a `u8`: a type of
/// `2^levels` leaves written in `levels + 1` lines.
fn doubling_records(levels: usize) -> String {
    let mut src = String::new();
    for i in 0..levels {
        src.push_str(&format!(
            "record D{i} {{ a: D{n} = D{n}(), b: D{n} = D{n}() }}\n",
            n = i + 1
        ));
    }
    src.push_str(&format!("record D{levels} {{ v: u8 = 1 }}\n"));
    src
}

/// Sound: an unused type whose size doubles with each line costs the run
/// nothing (check_nesting memoizes; no storage is built for it).
#[test]
fn rv106_an_unused_doubling_type_runs_promptly() {
    let n = 22;
    let src = format!(
        "{}scene S {{\n  loop {{ yield }}\n}}\nstart S\n",
        doubling_records(n)
    );
    let t = std::time::Instant::now();
    let r = on_threads(&src, 1, 8 << 20);
    assert!(r.is_ok(), "{r:?}");
    assert!(t.elapsed().as_secs() < 2, "{:?}", t.elapsed());
}

/// F6, pre-existing (not in the reviewed commits): a type whose leaves
/// double with each line is accepted as a parameter, and a call building
/// it takes time and memory exponential in the program's size: 22 lines,
/// 4,194,304 leaves, take about 3.3 s in a debug build; 30 would take
/// about 15 minutes. The checker should bound a value's size, or the run
/// stop; it should never take seconds on a 30-line program.
#[test]
#[ignore = "leaf ntDzdH (Bound a value type's size, rv106 F6): a value doubling per declared record takes exponential time"]
fn rv106_a_held_doubling_type_runs_promptly_or_is_refused() {
    let src = format!(
        "{HEAD}{}fn f(x: D0) -> u8 {{\n  return x.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.a.v\n}}\nvar k: u8 = 0\nscene S {{\n  k = f(D0())\n  loop {{ yield }}\n}}\nstart S\n",
        doubling_records(22)
    );
    let files = parse_clean("t.ldh", &src);
    let checked = ldh_check::check(&files);
    let refused = checked
        .diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error);
    let t = std::time::Instant::now();
    let r = ldh_interp::trace(&checked, &input(1, &[]));
    assert!(
        refused || t.elapsed().as_secs_f64() < 0.5,
        "{:?} in {:?}",
        r.map(|_| ()),
        t.elapsed()
    );
}

/// A `par` branch spawns into the full pool whose oldest member is its
/// owner: the trail stops there, the other branch's later statements
/// unrun, and the `finally` reads the old fields once.
#[test]
fn rv106_a_par_branch_replaces_its_owner() {
    let src = "var fin: u8 = 0\nvar fins: u8 = 0\nvar after: u8 = 0\nvar other: u8 = 0\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  if hp == 1 {\n    par {\n      yield\n      spawn Shot(hp: 9) in shots\n      after = 1\n    } with {\n      yield\n      yield\n      other = 1\n    } finally {\n      fin = hp\n      fins += 1\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 6);
    assert_eq!(
        [
            var(&r, "fin"),
            var(&r, "fins"),
            var(&r, "after"),
            var(&r, "other")
        ],
        [1, 1, 0, 0]
    );
}

/// `(picked, backlog.visible)` after each tick of `src`, A pressed in
/// tick `press` and again eight ticks later (a press while the menu's
/// rows wait to land is not seen, so a held A would never pick).
fn menu_ticks(src: &str, ticks: u32, press: u32) -> Vec<(i64, u32)> {
    let files = parse_clean("t.ldh", src);
    let shape = ldh_interp::TraceShape {
        display: true,
        ..ldh_interp::TraceShape::default()
    };
    let keys: &[(u32, &[ldh_ir::Button])] = &[
        (press, &[ldh_ir::Button::A]),
        (press + 1, &[]),
        (press + 8, &[ldh_ir::Button::A]),
    ];
    crate::support::run_shaped(&files, &input(ticks, keys), shape)
        .unwrap_or_else(|e| panic!("{e:?}"))
        .iter()
        .map(|r| (r.vars["picked"], r.display.unwrap().backlog.visible))
        .collect()
}

/// 04 Revision 220: a menu's keys wait until the tick after its last write
/// *lands*. A `clear(bg)` the tick before leaves a backlog that drains
/// over several ticks ahead of the menu's group, so the menu's rows land
/// late; menu.rs waits only for the tick after its last write is queued,
/// and picks with A while its rows are still in the backlog.
#[test]
fn rv106_a_menus_keys_wait_for_its_rows_to_land_behind_a_backlog() {
    let src = "game G { target: dmg, edition: 1 }\nvar picked: u8 = 0\n\
               scene S allow tear {\n  wait 1\n  clear(bg)\n  wait 1\n  let c = await menu [\"AB\", \"CD\"]\n  picked = 1\n  wait 99\n}\nstart S\n";
    let got = menu_ticks(src, 12, 3);
    let first = got.iter().position(|&(p, _)| p == 1).expect("a pick");
    assert!(
        first > 0 && got[first - 1].1 == 0,
        "picked in tick {first} with the backlog before it at {}: {got:?}",
        got[first - 1].1
    );
}

/// Sound: a picture whose last column and row are the hardware map's
/// last (30 + 2 = 32) blits; one past stops (blit.rs ▸ PAST_EDGE).
#[test]
fn rv106_a_blit_at_the_maps_last_cell_runs() {
    let src = "game G { target: dmg, edition: 1 }\npicture small 16x16 from \"small.png\"\nvar c30: u8 = 30\n\
               scene S {\n  blit(small, c30, c30)\n  wait 1\n  blit(small, c30, 0)\n  wait 9\n}\nstart S\n";
    let r = display(src, 3);
    assert_eq!(r.expect("the run"), [(0, 0), (0, 0), (0, 0)]);
}

/// depth.rs ▸ peel counts an optional as a level, but the only optionals a
/// place stores, an actor reference `K?` (and an actor's `anim`), are
/// flat values (value.rs ▸ Storage::Actor): a record chain whose values
/// nest exactly MAX_NESTING deep, its innermost record holding a `K?`,
/// is stopped at power-on though no walk goes past 256 levels.
#[test]
fn rv106_an_actor_reference_at_the_limit_is_no_level() {
    let types = nested_records(255).replace("{ v: u8 = 1 }", "{ v: u8 = 1, who: K? = none }");
    let src = format!(
        "{types}actor K 8x8 {{\n  loop {{ yield }}\n}}\nvar g: N0\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = on_threads(&src, 1, 2 << 20);
    assert!(r.is_ok(), "{r:?}");
}

/// The control: the same chain with a `u8` in place of the `K?` runs.
#[test]
fn rv106_a_scalar_at_the_limit_runs() {
    let types = nested_records(255).replace("{ v: u8 = 1 }", "{ v: u8 = 1, who: u8 = 0 }");
    let src = format!("{types}var g: N0\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n");
    let r = on_threads(&src, 1, 2 << 20);
    assert!(r.is_ok(), "{r:?}");
}

/// The oldest `Shot` spawns an `X`; `X`'s default calls a proc that spawns
/// into the full `shots`, replacing the `Shot`, whose trail is running up
/// the stack (it is the spawner of the `X`, not of the recycling spawn).
/// The `X`'s arguments are the old `Shot`'s code, evaluated after its
/// death: `hp` should read its own 1 (as a spawner's arguments do, 04
/// Revision 216), never the new member's 9, and the trail stops after the
/// statement.
#[test]
fn rv106_a_spawn_whose_default_replaces_the_spawner_reads_its_args_as_the_spawner() {
    let src = "var go: u8 = 0\nvar after: u8 = 0\n\
               proc more() -> u8 {\n  if go == 1 {\n    go = 0\n    spawn Shot(hp: 9) in shots\n  }\n  return 3\n}\n\
               actor X 8x8 {\n  k: u8 = more()\n  w: u8 = 0\n  loop { yield }\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  if hp == 1 {\n    yield\n    go = 1\n    spawn X(w: hp)\n    after = 1\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 4);
    let x = r.last().expect("a record");
    let w = x
        .actors
        .iter()
        .find(|a| a.kind == "X")
        .map(|a| a.fields["w"])
        .expect("an X");
    assert_eq!((w, x.vars["after"]), (1, 0), "w read the new member's hp");
}

/// The same shape writing: the old `Shot`'s `kid = spawn X()` assigns
/// after the `X`'s default replaced it, so the write lands on the new
/// member's `kid`, which should stay `none` (the new member never ran
/// that statement).
#[test]
fn rv106_a_spawn_whose_default_replaces_the_spawner_writes_no_new_member() {
    let src = "var go: u8 = 0\nvar has: u8 = 0\n\
               proc more() -> u8 {\n  if go == 1 {\n    go = 0\n    spawn Shot(hp: 9) in shots\n  }\n  return 3\n}\n\
               actor X 8x8 {\n  k: u8 = more()\n  loop { yield }\n}\n\
               actor Shot 8x8 {\n  hp: u8 = 0\n  kid: X? = none\n  if hp == 1 {\n    yield\n    go = 1\n    kid = spawn X()\n  }\n  if hp == 9 {\n    yield\n    if kid != none {\n      has = 1\n    }\n  }\n  loop { yield }\n}\n\
               pool shots: Shot[1] recycle\n\
               scene S {\n  spawn Shot(hp: 1) in shots\n  loop { yield }\n}\nstart S\n";
    let r = records(src, 5);
    assert_eq!(
        var(&r, "has"),
        0,
        "the old member's write landed on the new member"
    );
}
