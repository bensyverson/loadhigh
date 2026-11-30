//! Review rv247's probes of commits 36295c01..e47c0d29: `any`/`all` over
//! an array (ldh-lower any_arrays.rs), staging shared across an inlined
//! body (code.rs ▸ stage_floors), and the scene union's page realignment
//! (program.rs ▸ lower). Each probe asserts what the language requires,
//! so a red probe is a finding. Names carry the `rv247-` prefix, since
//! must_agree's work folder is shared by name. Run with `LDH_GBCLI` set:
//! these probes panic where gbcli is missing rather than skip.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};
use crate::text_waits::box_series;

/// Sets that are not places: `any_all_array` clones the set into
/// `set[c]` per element, so a call, an array literal or an `if` is
/// evaluated afresh at each element. Each must agree or be refused by
/// name ("does not lower").
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_a_walk_over_a_set_that_is_no_place_agrees_or_is_refused() {
    need_gbcli();
    let head = "game Rv247Sets { target: dmg, edition: 1 }\n\
                var xs: u8[3] = [1, 2, 3]\nvar ys: u8[3] = [4, 5, 6]\n\
                var t: u8 = 0\nvar a: bool = false\n\
                fn made(k: u8) -> u8[3] { return [k, k + 1, k + 2] }\n";
    for (i, e) in [
        "any(made(t % 4), it == 3)",
        "any([t, t % 2, 7], it == 1)",
        "all(if t % 2 == 0 { xs } else { ys }, it > 3)",
    ]
    .iter()
    .enumerate()
    {
        let text = format!(
            "{head}scene S {{\n  every frame {{\n    t +%= 1\n    xs[(t % 3) as xs.Index] = t % 5\n    a = {e}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        agrees_or_is_refused(
            &format!("rv247-set{i}"),
            &text,
            &ticks(12),
            "does not lower",
        );
    }
}

fn need_gbcli() {
    assert!(
        crate::support::gbcli().is_some(),
        "rv247 probes need gbcli: set LDH_GBCLI"
    );
}

/// A nested `any` whose set is read through the outer walk's `it`: the
/// inner element is `rows[c].cells[c2]`, and both counters are the one
/// hidden local slot (any_arrays.rs ▸ COUNTER).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_nested_any_over_an_outer_items_array_agrees() {
    need_gbcli();
    must_agree(
        "rv247-nested-dep",
        r"game Rv247NestedDep { target: dmg, edition: 1 }
record Row { id: u8, cells: u8[3] }
var rows: Row[3] = [Row(id: 1, cells: [0, 0, 0]), Row(id: 2, cells: [0, 0, 0]), Row(id: 3, cells: [0, 0, 0])]
var t: u8 = 0
var a: bool = false
var b: bool = false
var c: bool = false
scene S {
  every frame {
    t +%= 1
    rows[(t % 3) as rows.Index].cells[1] = t % 5
    rows[((t + 1) % 3) as rows.Index].id = t % 4
    a = any(rows, it.id == 2 && any(it.cells, t > 3))
    b = all(rows, it.id < 3 || all(it.cells, t % 2 == 0))
    c = any(rows, it.cells[1] == 4 && all(rows, t > 1))
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// A nested `any` over an independent array.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_nested_any_over_independent_arrays_agrees() {
    need_gbcli();
    must_agree(
        "rv247-nested-ind",
        r"game Rv247NestedInd { target: dmg, edition: 1 }
var xs: u8[3] = [1, 2, 3]
var ys: u8[4] = [0, 0, 0, 0]
var t: u8 = 0
var a: bool = false
var b: bool = false
scene S {
  every frame {
    t +%= 1
    ys[(t % 4) as ys.Index] = t % 6
    a = any(xs, it > 1 && any(ys, t % 5 == 0))
    b = all(xs, it < 2 || all(ys, t % 3 != 0))
  }
  loop { yield }
}
start S
",
        &ticks(30),
    );
}

/// A `fn` holding an array walk called from another walk's predicate,
/// once small enough to inline and once not (ldh-opt INLINE_OPS 16).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_a_walk_in_a_fn_called_from_a_walk_agrees() {
    need_gbcli();
    must_agree(
        "rv247-fn-walk",
        r"game Rv247FnWalk { target: dmg, edition: 1 }
var xs: u8[3] = [1, 2, 3]
var ys: u8[5] = [0, 0, 0, 0, 0]
var t: u8 = 0
var a: bool = false
var b: bool = false
fn has(k: u8) -> bool { return any(ys, it == k) }
fn heavy(k: u8, m: u8) -> bool {
  let p = (k * 3 + m) % 7
  let q = (p + k * 5 + m * 2) % 9
  let r = (q * 2 + p + 1) % 11
  return all(ys, it != r) && any(ys, it == k || it == q)
}
scene S {
  every frame {
    t +%= 1
    ys[(t % 5) as ys.Index] = t % 4
    a = any(xs, has(it))
    b = any(xs, heavy(it, t % 3))
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// The answer's place read by the predicate itself.
#[test]
fn rv247_an_answer_read_by_its_own_predicate_agrees() {
    need_gbcli();
    must_agree(
        "rv247-self-read",
        r"game Rv247SelfRead { target: dmg, edition: 1 }
var xs: u8[4] = [1, 0, 0, 1]
var t: u8 = 0
var f: bool = false
var g: bool = true
scene S {
  every frame {
    t +%= 1
    xs[(t % 4) as xs.Index] = t % 2
    f = any(xs, f || it == 3)
    g = all(xs, g && it < 2)
    f = !f && t % 3 == 0
  }
  loop { yield }
}
start S
",
        &ticks(24),
    );
}

/// An array walked across a page boundary: a 300-byte array of records
/// (asserted to cross).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_a_walk_over_an_array_across_a_page_agrees() {
    need_gbcli();
    let text = r"game Rv247Cross { target: dmg, edition: 1 }
record R { a: u8, b: u8, c: u8 }
var pad: u8[40]
var xs: R[100]
var t: u8 = 0
var a: bool = false
var b: bool = false
var n: u8 = 0
scene S {
  every frame {
    t +%= 1
    xs[(t % 100) as xs.Index].b = t % 3
    xs[(99 - t % 100) as xs.Index].c = 7
    a = any(xs, it.b == 2)
    b = all(xs, it.a != 5)
    if any(xs, it.c == 7 && it.b == 1) { n +%= 1 }
    f = seen(xs, t % 3)
  }
  loop { yield }
}
start S
";
    // A parameter's copy of the 300 bytes, in a frame that may cross too.
    let text = &text.replace(
        "var n: u8 = 0\n",
        "var n: u8 = 0\nvar f: bool = false\n\
         fn seen(ys: R[100], k: u8) -> bool { return any(ys, it.b == k && it.c == 7) }\n",
    );
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"));
    let xs = lir
        .memory
        .symbols
        .iter()
        .find(|s| s.name.contains("xs"))
        .expect("xs");
    assert_ne!(
        xs.address / 256,
        (xs.address + xs.bytes - 1) / 256,
        "{xs:?} does not cross a page"
    );
    must_agree("rv247-cross", text, &ticks(30));
}

/// A K1 routine proc (a parameter, no goto, over 16 ops so it is not
/// inlined) whose text parameter is the caller's staged template, and
/// whose own statements stage texts before reading it.
const ROUTINE: &str = r#"game Rv247Routine { target: dmg, edition: 1 }
var n: u8 = 1
var k: u8 = 0
var note: text = ""
var last: text = ""
proc keep(t: text, d: u8) {
  note = "P {d}"
  k = (d * 3 + 1) % 7
  k = (k * 5 + d) % 9
  k = (k + d * 2) % 11
  k = (k * 7 + 3) % 13
  last = t
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    keep("Z {d}", d)
    race { await say last } with { wait 20 }
    race { await say note } with { wait 20 }
    n += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_a_routine_s_statements_keep_its_text_parameter() {
    need_gbcli();
    let parses = vec![ldh_syntax::check("p.ldh", ROUTINE)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"));
    assert!(!lir.routines.is_empty(), "keep is no routine");
    must_agree("rv247-routine", ROUTINE, &ticks(200));
    let at: Vec<u32> = (1..=8).map(|k| k * 21).collect();
    let d = box_series("rv247-routine-cells", ROUTINE, &[], &at, 14).expect("gbcli");
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// A realigned union holding a pool and a `ram`-free scene beside it:
/// slots placed past the page-aligned record, the ROM agreeing.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_a_realigned_union_with_a_pool_agrees() {
    need_gbcli();
    let text = r"game Rv247Pool { target: dmg, edition: 1 }
var pad: u8[145]
var got: u8 = 0
var sum: u8 = 0
actor B 8x8 {
  v: u8 = 0
  loop { v +%= 1; yield }
}
pool bs: B[3]
scene Big {
  head: u8 = 1
  cells: u8[86]
  spawn B(v: 2) in bs
  spawn B(v: 5) in bs
  loop {
    cells[85] = cells[85] + head
    head +%= 1
    got = cells[85]
    sum = 0
    for b in bs { sum +%= b.v }
    yield
  }
}
start Big
";
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        lir.memory.union_start.is_multiple_of(256),
        "{:#06x}: not realigned",
        lir.memory.union_start
    );
    must_agree("rv247-pool", text, &ticks(20));
}

/// The same with a proc of two statements, which ldh-opt inlines: the
/// staging was chosen when it was lowered as a routine.
const SMALL: &str = r#"game Rv247Small { target: dmg, edition: 1 }
var n: u8 = 1
var note: text = ""
var last: text = ""
proc keep(t: text, d: u8) {
  note = "P {d}"
  last = t
}
scene S {
  messages rows 4 at row 14
  loop {
    let d = n
    keep("Z {d}", d)
    race { await say last } with { wait 20 }
    race { await say note } with { wait 20 }
    n += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv247_a_small_proc_s_statements_keep_its_text_parameter() {
    need_gbcli();
    let at: Vec<u32> = (1..=8).map(|k| k * 21).collect();
    let d = box_series("rv247-small-cells", SMALL, &[], &at, 14).expect("gbcli");
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// A literal led by a field was taken to lie side by side, whatever
/// followed it: a field is read through a base, not at a fixed address.
/// One whose elements do lie side by side still builds.
#[test]
fn a_literal_led_by_a_field_is_refused_unless_it_lies_side_by_side() {
    need_gbcli();
    let game = |top: &str, fields: &str, body: &str| {
        format!(
            "game Rv247Field {{ target: dmg, edition: 1 }}\nvar t: u8 = 0\nvar out: u16 = 0\n{top}\n\
             scene S {{\n  f: u8 = 5\n  g: u8 = 7\n{fields}  loop {{\n    t +%= 1\n{body}\n    yield\n  }}\n}}\nstart S\n"
        )
    };
    let add = |e: &str| format!("    out = out *% 31 +% {e} as u16");
    for (i, text) in [
        game("", "", &add("[f, 9, 11][t % 3]")),
        game("", "", "    if any([f, t], it == 2) { out +%= 1 }"),
        game(
            "actor B 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}",
            "  spawn B()\n",
            &add("[B.hp, 9][t % 2]"),
        ),
        // The owner's field inside a `for`, through the saved base.
        game(
            "actor C 8x8 {\n  loop { yield }\n}\npool cs: C[2]",
            "  spawn C() in cs\n",
            &format!("    for c in cs {{\n  {}\n    }}", add("[f, 9][t % 2]")),
        ),
    ]
    .iter()
    .enumerate()
    {
        agrees_or_is_refused(
            &format!("rv247-field{i}"),
            text,
            &ticks(12),
            "does not lower",
        );
    }
    must_agree(
        "rv247-field-pair",
        &game("", "", &add("[f, g][t % 2]")),
        &ticks(12),
    );
}

/// An array literal's elements lie wherever their values do, so a computed
/// index into one read the bytes after the first. A record array gives the
/// program cursors, which the refusal had leaned on being without.
#[test]
fn a_computed_index_into_a_literal_is_refused_not_misread() {
    need_gbcli();
    for (i, e) in [
        "any([t, t % 2, 7], it == 1)",
        "[t, 9, 9][(t % 3) as u8] == 1",
    ]
    .iter()
    .enumerate()
    {
        let text = format!(
            "game Rv247Lit {{ target: dmg, edition: 1 }}\nrecord R {{ v: u8 }}\nvar rs: R[2] = [R(v: 0), R(v: 0)]\n\
             var t: u8 = 0\nvar a: bool = false\n\
             scene S {{\n  every frame {{\n    t +%= 1\n    rs[(t % 2) as rs.Index].v = t\n    a = {e}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        agrees_or_is_refused(
            &format!("rv247-lit{i}"),
            &text,
            &ticks(12),
            "does not lower",
        );
    }
}
