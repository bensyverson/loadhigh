//! Review rv225's probes of two commits: f0a680e0 (W-TEXT-OVERFLOWS's
//! starts, protocols and hole widths, leaf `Q3mNqX`) and 4f9796f7
//! (W-PALETTE-COLORS-MERGE, leaf `HSSJCz`). A red probe is marked
//! `#[ignore = "red probe: rv225 Fn …"]`.

use ldh_diag::Diagnostic;

/// A 130-glyph literal's text, past the 128 a text shows.
fn long() -> String {
    "A".repeat(130)
}

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    ldh_check::check(&parses).diagnostics
}

fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    diagnostics(src).iter().map(|d| d.code.name()).collect()
}

/// Each W-TEXT-OVERFLOWS of `src`, as `line:col message`, asserting the
/// program checks with no error.
fn overflows(src: &str) -> Vec<String> {
    assert_eq!(errors(src), Vec::<String>::new(), "{src}");
    diagnostics(src)
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

/// A scene whose script is `body`, then waits forever.
fn scene(body: &str) -> String {
    format!("scene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n")
}

// ---- F1: a record field's default feeds its slot whatever the place -----

/// The integrator's admitted over-approximation, pinned: a record field
/// with a 130-glyph default warns even where every place of the record's
/// type is built short (`Msg(body: "hi")`), because a field is one slot
/// whichever value holds it (text_overflows/slots.rs's module doc). The
/// direction is safe — a warning, never a missed overflow — and the
/// precise answer needs a slot per place, not per field. Green on
/// purpose: this is the limit's record, not a bug (rv225 F1).
#[test]
fn a_records_long_default_warns_though_every_place_is_built_short() {
    let shapes = [
        // A top-level var, built short.
        format!(
            "record Msg {{ body: text = \"{}\" }}\nvar m: Msg = Msg(body: \"hi\")\n{}",
            long(),
            scene("  text \"{m.body}.\" at (0, 0) on bg\n")
        ),
        // An array's elements, built short.
        format!(
            "record Msg {{ body: text = \"{}\" }}\nvar ms: Msg[2] = [Msg(body: \"hi\"), Msg(body: \"yo\")]\nvar i: u8 = 0\n{}",
            long(),
            scene("  text \"{ms[i].body}.\" at (0, 0) on bg\n")
        ),
        // An actor's record field with no default, its every instance
        // spawned with the field written short.
        format!(
            "record Msg {{ body: text = \"{}\" }}\nactor A 8x8 {{\n  m: Msg\n  text \"{{m.body}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\n{}",
            long(),
            scene("  spawn A(pos: (0, 0), m: Msg(body: \"hi\"))\n")
        ),
    ];
    for src in &shapes {
        let got = overflows(src);
        assert_eq!(
            got.len(),
            1,
            "the default still bounds every place: {got:?}\n{src}"
        );
        assert!(got[0].contains("up to 130"), "{got:?}\n{src}");
    }
}

// ---- F2: the start feed's shapes ----------------------------------------

/// A record field of array-of-union type with no default starts at the
/// union's first variant's payload defaults, and an element read gives
/// them.
#[test]
fn an_array_of_unions_in_a_record_with_no_default_starts_at_the_union() {
    let src = format!(
        "union U {{ A(s: text = \"{}\"), B }}\nrecord R {{ us: U[2] }}\nvar r: R\n{}",
        long(),
        scene(
            "  for u in r.us {\n    match u {\n      .A(s) => { text \"{s}.\" at (0, 0) on bg }\n      .B => {}\n    }\n  }\n"
        )
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

/// A table's left-out column takes the row record's field default (the
/// feed the commit says is subsumed into the record's), and a column the
/// record gives no default for may not be left out at all.
#[test]
fn a_left_out_table_column_takes_the_fields_default() {
    let src = format!(
        "record Row {{ name: text, msg: text = \"{}\" }}\ntable rows: Row (name) {{\n  \"one\"\n}}\n{}",
        long(),
        scene("  text \"{rows[0].msg}.\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
    // No default: the checker wants the column's value, so the start
    // feed can never be the only answer for it.
    let src = "union U { A(s: text), B }\nrecord Row { name: text, u: U }\ntable rows: Row (name) {\n  \"one\"\n}\nvar n: u8 = 0\n";
    assert_eq!(
        codes(src),
        ["D-ARG-COUNT"],
        "a left-out column needs a default: {src}"
    );
}

/// A union payload field of union type with no default starts at the
/// inner union's first variant's payload defaults, recursively.
#[test]
fn a_union_payload_of_union_type_takes_the_inners_start() {
    let src = format!(
        "union Inner {{ X(s: text = \"{}\"), Y }}\nunion Outer {{ A(i: Inner), B }}\nvar o: Outer\n{}",
        long(),
        scene(
            "  match o {\n    .A(i) => {\n      match i {\n        .X(s) => { text \"{s}.\" at (0, 0) on bg }\n        .Y => {}\n      }\n    }\n    .B => {}\n  }\n"
        )
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

/// A type that holds itself is refused, and the start walk keeps its seen
/// set: the refusal is reported and nothing hangs.
#[test]
fn a_self_holding_union_is_refused_not_walked_forever() {
    let src = "union U { A(u: U), B }\nvar u: U\nvar n: u8 = 0\n";
    assert_eq!(codes(src), ["D-TYPE-HOLDS-ITSELF"], "{src}");
}

// ---- F3: a hole's width past 255 ----------------------------------------

/// A width of 255 (and a zero-padded 255) is the most the ROM spells and
/// takes no format refusal; one past it is refused by the width wording,
/// before whether the value's type takes a width.
#[test]
fn the_most_a_width_may_be_stands_and_one_past_is_refused() {
    let hole_codes = |src: &str| -> Vec<&'static str> {
        codes(src)
            .into_iter()
            .filter(|c| *c == "D-HOLE-FORMAT")
            .collect()
    };
    let short = "var n: u8 = 0\nproc p() {\n  let a = \"{n:255}\"\n}\n";
    assert_eq!(hole_codes(short), Vec::<&str>::new(), "{short}");
    let short = "var n: u8 = 0\nproc p() {\n  let a = \"{n:0255}\"\n}\n";
    assert_eq!(hole_codes(short), Vec::<&str>::new(), "{short}");
    let src = "var n: u8 = 0\nproc p() {\n  let a = \"{n:256} {n:0256} {n:5000000000}\"\n}\n";
    assert_eq!(
        hole_codes(src),
        ["D-HOLE-FORMAT", "D-HOLE-FORMAT", "D-HOLE-FORMAT"],
        "{src}"
    );
    for d in diagnostics(src)
        .iter()
        .filter(|d| d.code == ldh_diag::Code::HoleFormat)
    {
        assert!(
            d.message.contains("a width is at most 255"),
            "the width's wording, not the type's: {}",
            d.message
        );
    }
    // A width on a text value past the most is the width's fault alone
    // (one fault, one error), not the misfit's.
    let src = "var t: text = \"x\"\nproc p() {\n  let a = \"{t:256}\"\n}\n";
    assert_eq!(hole_codes(src), ["D-HOLE-FORMAT"], "{src}");
    assert!(
        diagnostics(src)[0]
            .message
            .contains("a width is at most 255"),
        "{:?}",
        diagnostics(src)[0].message
    );
}

/// A `say` of a width of 256 — inside the range D-TEXT-TOO-LONG reads
/// (it parses a width of up to `u32::MAX`) and past the most a width may
/// be — is one error: D-HOLE-FORMAT's width refusal, as it is alone past
/// `u32::MAX` (the commit's own test,
/// `a_say_of_a_width_past_the_most_is_d_hole_format_alone`). A width the
/// ROM cannot build is no width, so the text's own length is unknown
/// until it is fixed, and D-TEXT-TOO-LONG waits (review rv225 F3, fixed).
#[test]
fn a_say_of_256_shows_the_width_refusal_alone() {
    for fmt in ["256", "300", "2560", "0256"] {
        let src = format!(
            "var n: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  await say \"{{n:{fmt}}}\"\n  loop {{ yield }}\n}}\nstart S\n"
        );
        assert_eq!(codes(&src), ["D-HOLE-FORMAT"], "{{n:{fmt}}}: {src}");
    }
}

// ---- F4: W-PALETTE-COLORS-MERGE -----------------------------------------

fn merges(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.code == ldh_diag::Code::PaletteColorsMerge)
        .map(|d| d.message.clone())
        .collect()
}

/// The brief's own pairs: `#123`/`#112233` and `#f80`/`#ff8800` are one
/// color after RGB555 truncation and warn; so is a gray beside the hex
/// spelling gbcli sends of it, where the gray's shade is the same under
/// every rule (white, black — review rv225 F5). Colors that differ in a
/// channel's top 5 bits do not, and neither does a gray whose shade a rule
/// may move (lightgray, darkgray) beside its spelling.
#[test]
fn colors_that_coincide_only_after_truncation_warn() {
    // Each pair in a four-color palette whose other two colors collide
    // with neither.
    let cases = [
        ("#123", "#112233", "white", "black"),
        ("#f80", "#ff8800", "white", "black"),
        ("#ff0000", "#f80000", "white", "black"),
        ("white", "#ffffff", "lightgray", "black"),
        ("black", "#000000", "white", "lightgray"),
    ];
    for (a, b, x, y) in cases {
        let src = format!("palette p ({x}, {a}, {b}, {y})\n");
        let got = merges(&src);
        assert_eq!(got.len(), 1, "{a} vs {b}: {got:?}\n{src}");
        assert!(got[0].contains(a) && got[0].contains(b), "{got:?}\n{src}");
    }
    for (a, b) in [
        ("#a7a7a7", "lightgray"),
        ("#aaabaa", "lightgray"),
        ("#555555", "darkgray"),
        ("#f00", "#0f0"),
        ("#112233", "#112238"),
    ] {
        let src = format!("palette p (white, {a}, {b}, black)\n");
        assert_eq!(merges(&src), Vec::<String>::new(), "{a} vs {b}\n{src}");
    }
}

/// A repeat warns at each later copy, and the warning is a warning: the
/// program still runs.
#[test]
fn a_repeated_color_warns_at_each_later_copy_and_runs() {
    let src =
        "palette p (white, white, white, black)\nscene S {\n  bg.pal = p\n  wait 1\n}\nstart S\n";
    let got = merges(src);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(
        got.iter().all(|m| m.contains("are one color in RGB555")),
        "{got:?}"
    );
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "a warning still runs: {src}");
}
