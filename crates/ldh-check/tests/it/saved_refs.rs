//! D-SAVED-REFERENCE: a top-level `var` declared `saved` cannot hold an
//! actor reference anywhere in its type (question 727 (a)): a reference
//! made before a scene start reads `none` (04 §3 ▸ Lifecycle, Revision
//! 560), and a power-on is one, so a reference brought back by `restore`
//! or kept across a power cycle is always `none`. The walk follows the
//! written type through records, arrays, rings, unions and optionals, as
//! ldh-lower's `holds_ref_at` does, and nowhere else: a saved `u8`, text,
//! or record of integers is clean.

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    // A program that saves declares its save RAM (D-SAVE-NEEDS-SRAM); the
    // game goes after the source so its lines keep their numbers.
    let src = format!("{src}game G {{ target: dmg, edition: 1, sram: 8192 }}\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics.clone()
}

fn shown(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

#[track_caller]
fn exactly(src: &str, want: &[&str]) {
    assert_eq!(shown(src), want, "{src}");
}

#[track_caller]
fn clean(src: &str) {
    let got = shown(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

const BALL: &str = "actor Ball 8x8 { loop { yield } }\n";

#[test]
fn a_direct_optional_reference_is_refused_at_the_vars_name() {
    let src = format!("{BALL}var target: Ball? = none saved\n");
    exactly(
        &src,
        &[
            "2:5 D-SAVED-REFERENCE var target: Ball?: a saved var cannot hold an actor reference, which always reads none save what identifies the actor instead: an index, or a field of its kind",
        ],
    );
}

#[test]
fn a_plain_reference_is_refused() {
    let src = format!("{BALL}var target: Ball saved\n");
    exactly(
        &src,
        &[
            "2:5 D-SAVED-REFERENCE var target: Ball: a saved var cannot hold an actor reference, which always reads none save what identifies the actor instead: an index, or a field of its kind",
        ],
    );
}

#[test]
fn a_record_field_holding_one_at_two_depths_is_refused() {
    let src = format!(
        "{BALL}record Inner {{ b: Ball }}\nrecord Outer {{ inner: Inner }}\nvar keep: Outer saved\n"
    );
    exactly(
        &src,
        &[
            "4:5 D-SAVED-REFERENCE var keep: Outer: a saved var cannot hold an actor reference, which always reads none save what identifies the actor instead: an index, or a field of its kind",
        ],
    );
}

#[test]
fn an_array_of_them_is_refused() {
    let src = format!("{BALL}var targets: Ball[2] saved\n");
    exactly(
        &src,
        &[
            "2:5 D-SAVED-REFERENCE var targets: Ball[2]: a saved var cannot hold an actor reference, which always reads none save what identifies the actor instead: an index, or a field of its kind",
        ],
    );
}

#[test]
fn a_ring_of_them_is_refused() {
    let src = format!("{BALL}var targets: ring<Ball, 2> saved\n");
    exactly(
        &src,
        &[
            "2:5 D-SAVED-REFERENCE var targets: ring<Ball, 2>: a saved var cannot hold an actor reference, which always reads none save what identifies the actor instead: an index, or a field of its kind",
        ],
    );
}

#[test]
fn a_union_variants_payload_is_refused() {
    let src = format!("{BALL}union Act {{ Hit(b: Ball), Miss }}\nvar act: Act = .Miss saved\n");
    exactly(
        &src,
        &[
            "3:5 D-SAVED-REFERENCE var act: Act: a saved var cannot hold an actor reference, which always reads none save what identifies the actor instead: an index, or a field of its kind",
        ],
    );
}

#[test]
fn a_saved_var_with_no_reference_anywhere_is_clean() {
    clean(&format!(
        "{BALL}record Stats {{ hp: u8, gold: u16 }}\nvar stats: Stats saved\n\
         var label: text = \"\" saved\nvar count: u8 = 0 saved\n"
    ));
}

/// A record that holds itself is D-TYPE-HOLDS-ITSELF alone: the walk
/// reads each record once and finds no reference, so it neither loops nor
/// adds a second report.
#[test]
fn a_saved_record_that_holds_itself_terminates() {
    let got = shown("record Q { r: Q }\nvar q: Q saved\n");
    assert!(
        got.iter().all(|d| !d.contains("D-SAVED-REFERENCE")),
        "{got:#?}"
    );
    assert!(
        got.iter().any(|d| d.contains("D-TYPE-HOLDS-ITSELF")),
        "{got:#?}"
    );
}

#[test]
fn a_saved_record_of_an_array_index_is_clean() {
    clean(&format!(
        "{BALL}var balls: Ball[2]\nrecord Keep {{ slot: balls.Index }}\nvar keep: Keep saved\n"
    ));
}
