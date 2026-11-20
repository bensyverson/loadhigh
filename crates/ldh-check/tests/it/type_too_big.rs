//! D-TYPE-TOO-BIG (rulings ▸ Hundred-fifth round 2; review rv106 F6): a
//! record or union one value of which is bigger than the target's work RAM
//! is refused at its name, its size counted without expanding the type,
//! each record and union once. Once per cause: a type that holds one
//! already too big is that type's. A type written in place outside a
//! record or union (a `var`'s, a parameter's, a local's) is refused where
//! it is written (leaf `lRDeDh`).

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

const HEAD: &str = "game G { target: dmg, edition: 1 }\n";

fn diags(decls: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", &format!("{HEAD}{decls}"))])
}

/// Each diagnostic as `line:col CODE: message | remedy`, the item last.
fn all(decls: &str) -> Vec<String> {
    diags(decls)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.item.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(decls: &str) -> Vec<&'static str> {
    diags(decls).iter().map(|d| d.code.name()).collect()
}

/// `levels` records each holding the next twice, over a `u8`: record `D0`
/// is `2^levels` bytes, written in `levels + 1` lines (review rv106 F6).
pub(super) fn doubling_records(levels: usize) -> String {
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

#[test]
fn a_record_one_byte_over_work_ram_is_refused_at_its_name() {
    assert_eq!(
        all("record Level { cells: u8[4096], marks: u8[4096], name: u8 }\n"),
        [
            "2:8 D-TYPE-TOO-BIG: a value of record Level takes at least 8193 bytes, more than the 8192 bytes of dmg's work RAM | shorten its arrays until it fits in 8192 bytes, or keep data that never changes in a table | record Level"
        ]
    );
}

#[test]
fn a_record_of_exactly_work_ram_is_clean() {
    assert_eq!(
        codes("record Level { cells: u8[4096], marks: u8[4096] }\n"),
        Vec::<&str>::new()
    );
}

/// The widths are 03 ▸ Numbers' and the backend's (ldh-lower
/// composite.rs): a `v2` two `px` of 3 bytes, a `vel2` two `fx` of 2, an
/// `i32` 4, an enum 1.
#[test]
fn each_scalar_counts_its_width() {
    for (field, big) in [
        ("v: v2[1365]", false),
        ("v: v2[1366]", true),
        ("v: vel2[2048]", false),
        ("v: vel2[2049]", true),
        ("v: i32[2048]", false),
        ("v: i32[2049]", true),
        ("v: px[2730]", false),
        ("v: px[2731]", true),
        ("v: Dir[8192]", false),
        ("v: Dir[8193]", true),
        ("v: bool[8193]", true),
    ] {
        let c = codes(&format!("record R {{ {field} }}\n"));
        assert_eq!(c.contains(&"D-TYPE-TOO-BIG"), big, "{field}: {c:?}");
    }
}

/// A union is its tag and its largest payload (03 ▸ Composite types).
#[test]
fn a_union_counts_its_tag_and_largest_payload() {
    assert_eq!(
        codes("union U { A(x: u8[8191]), B(y: u8[100]), C }\n"),
        Vec::<&str>::new()
    );
    assert_eq!(
        all("union U { A(x: u8[8192]), B }\n"),
        [
            "2:7 D-TYPE-TOO-BIG: a value of union U takes at least 8193 bytes, more than the 8192 bytes of dmg's work RAM | shorten its arrays until it fits in 8192 bytes, or keep data that never changes in a table | union U"
        ]
    );
}

/// Nested records, arrays of records and rings multiply; a ring counts
/// at least its elements.
#[test]
fn nesting_multiplies() {
    let src = "record Row { cells: u8[64] }\nrecord Room { rows: Row[64] }\nrecord World { rooms: Room[2] }\n";
    // 8192 bytes exactly fits.
    assert_eq!(codes(src), Vec::<&str>::new());
    let src = "record Row { cells: u8[64] }\nrecord Room { rows: Row[64] }\nrecord World { rooms: Room[2], n: u8 }\n";
    assert_eq!(codes(src), ["D-TYPE-TOO-BIG"]);
    let src = "record Q { r: ring<u16, 4097> }\n";
    assert_eq!(codes(src), ["D-TYPE-TOO-BIG"]);
}

/// One diagnostic per cause: in a chain of doubling records only the
/// smallest too big is refused, D8 of two 8192-byte D9s; the records that
/// hold it are its, and D9 fits.
#[test]
fn a_doubling_chain_is_refused_once_at_the_smallest_too_big() {
    let d = all(&doubling_records(22));
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(
        d[0].starts_with("10:8 D-TYPE-TOO-BIG: a value of record D8 takes at least 16384 bytes,"),
        "{d:#?}"
    );
}

/// Sixty and a hundred levels: the size is counted once per record and
/// never overflows, so the check finishes and says the same.
#[test]
fn a_deep_doubling_chain_checks_without_overflow() {
    for levels in [60, 100] {
        let c = codes(&doubling_records(levels));
        assert_eq!(c, ["D-TYPE-TOO-BIG"], "{levels}");
    }
}

/// A union whose payloads hold the doubling chain is the chain's too.
#[test]
fn a_union_holding_a_too_big_record_is_the_records() {
    let src = format!("{}union U {{ A(d: D0), B }}\n", doubling_records(22));
    assert_eq!(codes(&src), ["D-TYPE-TOO-BIG"]);
}

/// A type that holds itself is D-TYPE-HOLDS-ITSELF's alone, however big
/// its other fields.
#[test]
fn a_type_that_holds_itself_is_not_also_too_big() {
    let c = codes("record Q { big: u8[9000], r: Q[1] }\n");
    assert_eq!(c, ["D-TYPE-HOLDS-ITSELF"]);
}

/// Not this rule: `var`s whose storage together passes work RAM, each
/// type small. (An array written in place, `var z: u8[9000]`, was here
/// too until leaf `lRDeDh` made it this rule's: below.)
#[test]
fn storage_summed_over_places_is_not_this_rule() {
    let src = "record Half { a: u8[5000] }\nvar x: Half\nvar y: Half\nvar z: u8[5000]\n";
    assert!(!codes(src).contains(&"D-TYPE-TOO-BIG"), "{:?}", codes(src));
}

/// Each D-TYPE-TOO-BIG as `line:col message | item`.
fn too_big(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == "D-TYPE-TOO-BIG")
        .map(|d| {
            format!(
                "{}:{} {} | {}",
                d.primary.line,
                d.primary.col,
                d.message,
                d.item.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// A type written in place, no record or union of its own, is judged
/// where it is written (leaf `lRDeDh`): `var z: u8[9000]` and the
/// 16.5 MB `u8[255][255][255]` checked clean, and the interpreter would
/// build every element.
#[test]
fn an_array_written_at_a_var_is_refused_at_the_written_type() {
    assert_eq!(
        all("var z: u8[9000]\n"),
        [
            "2:8 D-TYPE-TOO-BIG: a value of u8[9000] takes at least 9000 bytes, more than the 8192 bytes of dmg's work RAM | shorten its arrays until it fits in 8192 bytes, or keep data that never changes in a table | var z"
        ]
    );
    assert_eq!(
        too_big("var big: u8[255][255][255]\n"),
        [
            "2:10 a value of u8[255][255][255] takes at least 16581375 bytes, more than the 8192 bytes of dmg's work RAM | var big"
        ]
    );
}

#[test]
fn a_written_array_of_exactly_work_ram_is_clean() {
    assert_eq!(codes("var z: u8[8192]\n"), Vec::<&str>::new());
    assert_eq!(codes("var z: u8[64][128]\n"), Vec::<&str>::new());
}

/// Every place a type is written outside a record or union: a top-level
/// `let`, an owner's field, a parameter, a return type, a local of a
/// callable, of a script and of a test, an event's payload, and an array
/// of a declared record that fits alone. Each once, at its written type.
#[test]
fn every_place_a_type_is_written_is_judged() {
    let cases: &[(&str, &str)] = &[
        ("let t: u8[9000] = [for i in 0..9000: 0]\n", "2:8"),
        (
            "actor Hero 8x8 {\n  var cells: u8[9000] = [for i in 0..9000: 0]\n  loop { yield }\n}\n",
            "3:14",
        ),
        (
            "scene Room {\n  var cells: u8[9000] = [for i in 0..9000: 0]\n  loop { yield }\n}\nstart Room\n",
            "3:14",
        ),
        ("proc p(v: u8[9000]) {\n  return\n}\n", "2:11"),
        (
            "fn f() -> u8[9000] {\n  return [for i in 0..9000: 0]\n}\n",
            "2:11",
        ),
        (
            "proc p() {\n  var l: u8[9000] = [for i in 0..9000: 0]\n  return\n}\n",
            "3:10",
        ),
        (
            "scene Room {\n  var n: u8 = 0\n  loop {\n    let l: u8[9000] = [for i in 0..9000: 0]\n    yield\n  }\n}\nstart Room\n",
            "5:12",
        ),
        ("event bump(x: u8[9000])\n", "2:15"),
        ("record Half { a: u8[5000] }\nvar h: Half[2]\n", "3:8"),
        ("use std.grid\nvar c: grid.Cell[4097]\n", "3:8"),
    ];
    for (src, at) in cases {
        let d = too_big(src);
        assert_eq!(d.len(), 1, "{src}\n{d:#?}\n{:#?}", all(src));
        assert!(
            d[0].starts_with(&format!("{at} a value of ")),
            "{src}\n{d:#?}"
        );
    }
}

/// A test's local is written in place too.
#[test]
fn a_tests_local_is_judged() {
    let src = "scene Room {\n  loop { yield }\n}\nstart Room\ntest T \"big\" in Room {\n  let l: u8[9000] = [for i in 0..9000: 0]\n  tick 1\n}\n";
    let d = too_big(src);
    assert_eq!(d.len(), 1, "{d:#?}\n{:#?}", all(src));
    assert!(d[0].starts_with("7:10 a value of u8[9000]"), "{d:#?}");
}

/// Once per cause: a written type of a record or union already too big,
/// or of one that holds itself, is that type's; a record's own field and
/// a union's payload are the record's or the union's, judged at its name
/// as before.
#[test]
fn a_written_type_holding_a_cause_is_not_reported_again() {
    let huge = "record Huge { x: u8[5000], y: u8[5000] }\n";
    for place in [
        "var h: Huge[2]\n",
        "var h: ring<Huge, 2>\n",
        "proc p(v: Huge[3]) {\n  return\n}\n",
    ] {
        let src = format!("{huge}{place}");
        let d = too_big(&src);
        assert_eq!(d.len(), 1, "{src}\n{d:#?}");
        assert!(d[0].contains("record Huge"), "{src}\n{d:#?}");
    }
    let src = "record Q { v: u8[10], r: Q[1] }\nvar q: Q[1000]\n";
    assert_eq!(codes(src), ["D-TYPE-HOLDS-ITSELF"], "{:#?}", all(src));
    let d = too_big("record R { a: u8[9000] }\n");
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(d[0].starts_with("2:8 a value of record R"), "{d:#?}");
    let d = too_big("union U { A(a: u8[9000]), B }\n");
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(d[0].starts_with("2:7 a value of union U"), "{d:#?}");
}

/// Many written types, each sized once: four times as many `var`s check
/// in at most eight times as long.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_sizing_written_types_is_linear() {
    let mk = |n: usize| {
        let mut src = format!("{HEAD}record E {{ v: u8[4] }}\n");
        for i in 0..n {
            src.push_str(&format!("var v{i}: E[8][4]\n"));
        }
        src
    };
    grows_at_most(&mk(1000), &mk(4000), 8.0);
}

/// A reference, a text, a handle and a typed index count what the backend
/// gives them at the least (a reference its two-byte address, a text
/// nothing yet), so a type of them alone is judged by that bound.
#[test]
fn references_and_texts_count_their_least() {
    let src = "actor Hero 8x8 {\n  loop { yield }\n}\nrecord R { h: Hero?[4096] }\nrecord T { t: text, a: u8[8192] }\n";
    assert_eq!(codes(src), Vec::<&str>::new());
    let src = "actor Hero 8x8 {\n  loop { yield }\n}\nrecord R { h: Hero?[4097] }\n";
    assert_eq!(codes(src), ["D-TYPE-TOO-BIG"]);
}

/// A std module's types are its own and checked clean; a program type
/// holding one counts its size.
#[test]
fn a_program_type_holding_std_types_counts_them() {
    let src = "use std.sequencer\nrecord Bank { parts: sequencer.Part[300] }\n";
    assert_eq!(codes(src), ["D-TYPE-TOO-BIG"], "{:?}", all(src));
}

/// A chain of records each holding the next is sized on an explicit
/// stack: three thousand of them check within the test thread's stack.
#[test]
fn a_long_chain_of_records_is_sized_without_recursion() {
    let n = 3000;
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!("record C{i} {{ c: C{} }}\n", i + 1));
    }
    src.push_str(&format!("record C{n} {{ v: u8[9000] }}\n"));
    let d = all(&src);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(
        d[0].contains("record C3000 takes at least 9000 bytes"),
        "{d:#?}"
    );
}

/// The best of three checks of `src`.
fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// Each record and union is sized once, however many hold it: a doubling
/// chain four times as long checks in at most eight times as long.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_sizing_a_doubling_chain_is_linear() {
    let mk = |n: usize| format!("{HEAD}{}", doubling_records(n));
    grows_at_most(&mk(500), &mk(2000), 8.0);
}

/// A record holding many records, each sized once, its fields' types kept
/// with it rather than collected again after each: four times as many
/// fields check in at most eight times as long.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_sizing_a_wide_record_is_linear() {
    let mk = |n: usize| {
        let mut src = format!("{HEAD}record W {{");
        for i in 0..n {
            src.push_str(&format!(" f{i}: E{i},"));
        }
        src.push_str(" }\n");
        for i in 0..n {
            src.push_str(&format!("record E{i} {{ v: u8 }}\n"));
        }
        src
    };
    grows_at_most(&mk(1000), &mk(4000), 8.0);
}

fn grows_at_most(small: &str, large: &str, factor: f64) {
    let (a, b) = (time(small), time(large));
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}
