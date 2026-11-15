//! D-TYPE-HOLDS-ITSELF: a record or union that holds itself, through its
//! own fields, a variant's payload, an array or a ring, or through other
//! records and unions that hold it back, has no size (03 ▸ Composite
//! types: records are values, a union a tag plus its largest payload), so
//! it is refused once per cycle, at the field of the cycle's first
//! declaration in source order. A reference (an actor kind, a protocol,
//! optional or not) and a typed index hold no value, so they hold nothing.

fn parse_named(name: &str, src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check(name, src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags_of(files: &[(&str, &str)]) -> Vec<ldh_diag::Diagnostic> {
    let parses: Vec<_> = files.iter().map(|(n, s)| parse_named(n, s)).collect();
    ldh_check::check(&parses).diagnostics.clone()
}

fn shown(d: &[ldh_diag::Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| {
            format!(
                "{}:{}:{} {} {}",
                d.primary.file,
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn names(src: &str) -> Vec<String> {
    shown(&diags_of(&[("t.ldh", src)]))
}

#[track_caller]
fn exactly(src: &str, want: &[&str]) {
    assert_eq!(names(src), want, "{src}");
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[test]
fn a_union_whose_variant_holds_it_is_refused_at_the_payload_field() {
    exactly(
        "union U { A(x: U), B }\nvar u: U = .B\n",
        &["t.ldh:1:13 D-TYPE-HOLDS-ITSELF union U holds itself via U.A.x, so it has no size"],
    );
}

#[test]
fn a_record_holding_an_array_of_itself_is_refused_at_the_field() {
    exactly(
        "record Q { r: Q[1], n: u8 }\nvar q: Q\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record Q holds itself via Q.r, so it has no size"],
    );
}

#[test]
fn a_record_holding_itself_directly_is_refused_unused() {
    exactly(
        "record Q { n: u8, r: Q }\n",
        &["t.ldh:1:19 D-TYPE-HOLDS-ITSELF record Q holds itself via Q.r, so it has no size"],
    );
}

#[test]
fn an_array_of_no_elements_still_holds_its_element_type() {
    exactly(
        "record Q { r: Q[0] }\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record Q holds itself via Q.r, so it has no size"],
    );
}

#[test]
fn a_ring_holds_its_element_type() {
    exactly(
        "record S { st: ring<S, 4> }\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record S holds itself via S.st, so it has no size"],
    );
}

#[test]
fn a_nested_array_holds_its_element_type() {
    exactly(
        "record S { m: S[2][3] }\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record S holds itself via S.m, so it has no size"],
    );
}

/// Each declaration on the cycle holds itself; the cycle is one cause, so
/// one diagnostic, at the first in source order.
#[test]
fn two_records_holding_each_other_are_refused_once_at_the_first() {
    exactly(
        "record A { b: B }\nrecord B { a: A[2] }\nvar s: A\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record A holds itself via A.b, B.a, so it has no size"],
    );
    exactly(
        "record B { a: A[2] }\nrecord A { b: B }\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record B holds itself via B.a, A.b, so it has no size"],
    );
}

#[test]
fn a_union_and_a_record_holding_each_other_are_refused_once() {
    exactly(
        "union U { Has(r: R), Empty }\nrecord R { n: u8, u: U[2] }\n",
        &[
            "t.ldh:1:15 D-TYPE-HOLDS-ITSELF union U holds itself via U.Has.r, R.u, so it has no size",
        ],
    );
}

/// The path is a shortest way back, taken from the first field that
/// starts one.
#[test]
fn the_path_named_is_a_shortest_from_the_first_field_that_returns() {
    exactly(
        "record A { n: u8, b: B, c: C }\nrecord B { c: C }\nrecord C { a: A }\n",
        &[
            "t.ldh:1:19 D-TYPE-HOLDS-ITSELF record A holds itself via A.b, B.c, C.a, so it has no size",
        ],
    );
    exactly(
        "record A { c: C, b: B }\nrecord B { c: C }\nrecord C { a: A }\n",
        &["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record A holds itself via A.c, C.a, so it has no size"],
    );
}

#[test]
fn two_cycles_are_two_diagnostics() {
    exactly(
        "record A { a: A }\nrecord B { c: C }\nrecord C { b: B }\n",
        &[
            "t.ldh:1:12 D-TYPE-HOLDS-ITSELF record A holds itself via A.a, so it has no size",
            "t.ldh:2:12 D-TYPE-HOLDS-ITSELF record B holds itself via B.c, C.b, so it has no size",
        ],
    );
}

/// A record that holds a cyclic one, but is on no cycle, has no size
/// either; the cause is the cycle, reported once.
#[test]
fn a_record_holding_a_cyclic_one_is_not_reported_again() {
    exactly(
        "record P { q: Q }\nrecord Q { r: Q[1] }\nunion W { V(p: P), X }\n",
        &["t.ldh:2:12 D-TYPE-HOLDS-ITSELF record Q holds itself via Q.r, so it has no size"],
    );
}

#[test]
fn a_reference_to_a_kind_or_protocol_holds_nothing() {
    clean(
        "protocol Linked { link: Link }\n\
         actor Hero: Linked 8x8 {\n  link: Link = Link(next: none, any: none)\n}\n\
         record Link { next: Hero?, any: Linked? }\n\
         union W { Pick(k: Hero), Ask(p: Linked), Pass }\n\
         var w: W = .Pass\n",
    );
}

#[test]
fn a_typed_index_holds_nothing() {
    clean("record Node { v: u8, next: nodes.Index }\nvar nodes: Node[4]\n");
}

#[test]
fn records_without_a_cycle_are_clean() {
    clean(
        "record A { b: B, bs: B[2] }\nrecord B { n: u8 }\n\
         union U { One(a: A), Two(b: B), Zero }\nrecord C { u: U, us: ring<U, 2> }\n",
    );
}

#[test]
fn the_diagnostic_names_its_item_and_has_the_catalogs_remedy() {
    let d = diags_of(&[("t.ldh", "record Q { r: Q[1], n: u8 }\n")]);
    assert_eq!(d.len(), 1, "{:#?}", shown(&d));
    assert_eq!(d[0].item.as_deref(), Some("record Q"));
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("hold an index into an array of them, or an actor reference, instead")
    );
    assert_eq!(d[0].severity, ldh_diag::Severity::Error);
    assert_eq!(
        (d[0].primary.start, d[0].primary.end),
        (11, 18),
        "the whole field, r: Q[1]"
    );
}

#[test]
fn a_program_holding_itself_is_not_runnable() {
    let parses = [parse_named(
        "t.ldh",
        "union U { A(x: U), B }\nvar u: U = .B\n",
    )];
    assert!(ldh_check::check(&parses).runnable().is_none());
}

/// A refusal of the declarations' post-pass stands beside any other
/// error, an elaborator's included.
#[test]
fn it_is_kept_beside_another_error() {
    exactly(
        "record Q { r: Q[1] }\nvar n: u8 = 300\n",
        &[
            "t.ldh:1:12 D-TYPE-HOLDS-ITSELF record Q holds itself via Q.r, so it has no size",
            "t.ldh:2:13 D-LITERAL-RANGE 300 does not fit u8 (max 255) in n",
        ],
    );
}

/// A cycle across files is reported once, in the file declaring its first
/// declaration.
#[test]
fn a_cycle_across_files_is_reported_once_in_the_first_file() {
    let d = diags_of(&[
        ("a.ldh", "record A { b: B }\n"),
        ("b.ldh", "record B { a: A }\n"),
    ]);
    assert_eq!(
        shown(&d),
        ["a.ldh:1:12 D-TYPE-HOLDS-ITSELF record A holds itself via A.b, B.a, so it has no size"]
    );
}

/// A record declared twice is refused for its name, and the second is not
/// read; the first, which the program's name resolves to, is.
#[test]
fn a_record_refused_for_its_name_is_not_read() {
    let got = names("record Q { r: Q[1] }\nrecord Q { n: u8 }\n");
    let holds: Vec<_> = got
        .iter()
        .filter(|d| d.contains("D-TYPE-HOLDS-ITSELF"))
        .collect();
    assert_eq!(
        holds,
        ["t.ldh:1:12 D-TYPE-HOLDS-ITSELF record Q holds itself via Q.r, so it has no size"],
        "{got:#?}"
    );
}

/// The cycle search is iterative: a cycle through thousands of records
/// neither overflows the stack nor is reported more than once.
#[test]
fn a_long_cycle_is_reported_once_without_overflow() {
    const N: usize = 3000;
    let mut src = String::new();
    for i in 0..N {
        src.push_str(&format!("record R{i} {{ a: R{} }}\n", (i + 1) % N));
    }
    let got = names(&src);
    let holds: Vec<_> = got
        .iter()
        .filter(|d| d.contains("D-TYPE-HOLDS-ITSELF"))
        .collect();
    assert_eq!(holds.len(), 1, "{:#?}", &got[..got.len().min(3)]);
    assert!(
        holds[0]
            .starts_with("t.ldh:1:13 D-TYPE-HOLDS-ITSELF record R0 holds itself via R0.a, R1.a, "),
        "{}",
        &holds[0][..120]
    );
    assert!(holds[0].ends_with(", R2999.a, so it has no size"));
}
