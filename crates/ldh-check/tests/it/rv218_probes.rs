//! Review rv218's probes of W-TEXT-OVERFLOWS (commit 6296de66,
//! crates/ldh-check/src/text_overflows/). A red probe is marked
//! `#[ignore = "red probe: rv218 Fn"]`.

/// A 130-glyph literal's text, past the 128 a text shows.
fn long() -> String {
    "A".repeat(130)
}

/// Each W-TEXT-OVERFLOWS of `src`, as `line:col message`, asserting the
/// program checks with no error (so a missing warning is not a refusal).
fn overflows(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}\n{src}");
    checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn scene(body: &str) -> String {
    format!("scene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n")
}

// ---- F1: a place with no initializer starts at its record's defaults ------

#[test]
fn a_record_var_with_no_initializer_takes_its_fields_default() {
    let src = format!(
        "record Msg {{ body: text = \"{}\" }}\nvar m: Msg\n{}",
        long(),
        scene("  text \"{m.body}.\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

#[test]
fn an_array_of_records_with_no_initializer_takes_its_fields_default() {
    let src = format!(
        "record Msg {{ body: text = \"{}\" }}\nvar ms: Msg[2]\nvar i: u8 = 0\n{}",
        long(),
        scene("  text \"{ms[i].body}.\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

#[test]
fn an_actors_record_field_with_no_default_takes_the_records_default() {
    let src = format!(
        "record Msg {{ body: text = \"{}\" }}\nactor A 8x8 {{\n  m: Msg\n  text \"{{m.body}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\n{}",
        long(),
        scene("  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

#[test]
fn a_union_var_with_no_initializer_takes_its_first_variants_payload_default() {
    let src = format!(
        "union U {{ A(s: text = \"{}\"), B }}\nvar u: U\n{}",
        long(),
        scene("  match u {\n    .A(s) => { text \"{s}.\" at (0, 0) on bg }\n    .B => {}\n  }\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

/// The control: the same default, reached through a construction, warns.
#[test]
fn a_record_built_leaving_its_field_out_takes_the_default() {
    let src = format!(
        "record Msg {{ body: text = \"{}\" }}\nvar m: Msg = Msg()\n{}",
        long(),
        scene("  text \"{m.body}.\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

// ---- flows the slots model should see --------------------------------------

#[test]
fn a_ring_pushed_a_long_text_bounds_its_pop() {
    let src = format!(
        "var q: ring<text, 4> = []\n{}",
        scene(&format!(
            "  q.push(\"{}\")\n  let t = q.pop() ?? \"\"\n  text \"{{t}}.\" at (0, 0) on bg\n",
            long()
        ))
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

#[test]
fn an_event_payload_given_a_long_text_bounds_its_handler() {
    let src = format!(
        "event Said(s: text)\nactor A 8x8 {{\n  on Said(s) {{\n    text \"{{s}}.\" at (0, 0) on bg\n  }}\n  loop {{ yield }}\n}}\n{}",
        scene(&format!(
            "  spawn A(pos: (0, 0))\n  emit Said(\"{}\")\n",
            long()
        ))
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

#[test]
fn a_task_result_awaited_bounds_its_template() {
    let src = format!(
        "task fetch() -> text {{\n  yield\n  return \"{}\"\n}}\n{}",
        long(),
        scene("  let t = await fetch()\n  text \"{t}.\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

#[test]
fn a_protocol_field_written_bounds_the_conforming_kinds_field() {
    let src = format!(
        "protocol Named {{ label: text }}\nactor A: Named 8x8 {{\n  label: text = \"\"\n  text \"{{label}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\nproc rename(n: Named) {{\n  n.label = \"{}\"\n}}\n{}",
        long(),
        scene("  spawn A(pos: (0, 0))\n  rename(A)\n")
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

/// Two kinds conform to one protocol, and nothing writes through it: one
/// kind's long field (shown alone, 100 glyphs) reaches the other's
/// template through the protocol's two-way link (flows.rs ▸ `owners`:
/// kind to protocol and protocol to kind), which shows at most 13 + 40.
#[test]
fn a_kinds_field_does_not_reach_a_sibling_kind_through_their_protocol() {
    let src = format!(
        "protocol Named {{ label: text }}\nactor A: Named 8x8 {{\n  label: text = \"{}\"\n  text label at (0, 0) on bg\n  loop {{ yield }}\n}}\nactor B: Named 8x8 {{\n  label: text = \"SHORT LABEL\"\n  text \"{{label}}{}\" at (0, 0) on bg\n  loop {{ yield }}\n}}\n{}",
        "A".repeat(100),
        "B".repeat(40),
        scene("  spawn A(pos: (0, 0))\n  spawn B(pos: (0, 0))\n")
    );
    assert_eq!(overflows(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn a_scene_field_named_from_outside_bounds_the_scenes_template() {
    let src = format!(
        "proc set() {{\n  S.title = \"{}\"\n}}\nscene S {{\n  title: text = \"\"\n  set()\n  text \"{{title}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(overflows(&src).len(), 1, "{src}");
}

// ---- no noise on bounded programs ------------------------------------------

/// Recursion is refused (D-RECURSION), so a set of slots goes round only
/// through places: two globals copied into each other by two procs.
#[test]
fn two_globals_copied_into_each_other_by_procs_are_silent() {
    let src = format!(
        "var a: text = \"AB\"\nvar b: text = \"CD\"\nproc ab() {{\n  a = b\n}}\nproc ba() {{\n  b = a\n}}\n{}",
        scene("  ab()\n  ba()\n  text \"{a}{b}\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn a_text_swapped_between_two_places_is_silent() {
    let src = scene(
        "  var a: text = \"AB\"\n  var b: text = \"CD\"\n  repeat 3 {\n    let t = a\n    a = b\n    b = t\n  }\n  text \"{a}{b}\" at (0, 0) on bg\n",
    );
    assert_eq!(overflows(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn two_handlers_locals_are_not_conflated() {
    let src = format!(
        "actor A 8x8 {{\n  on press a {{\n    let s = \"{}\"\n    await say s\n  }}\n  on press b {{\n    let t = \"HI\"\n    text \"{{t}}.\" at (0, 0) on bg\n  }}\n  loop {{ yield }}\n}}\n{}",
        long(),
        scene("  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(overflows(&src), Vec::<String>::new(), "{src}");
}

// ---- each template warned of once -------------------------------------------

#[test]
fn a_template_in_a_test_set_is_warned_of_once() {
    let src = format!(
        "var g: text = \"\"\n{}test T \"t\" in S {{\n  set g = \"{}{{g}}\"\n}}\n",
        scene("  text \"{g}\" at (0, 0) on bg\n"),
        "B".repeat(3)
    );
    // `set g = "BBB{g}"` feeds g on itself: no bound; each of the two
    // templates once.
    let got = overflows(&src);
    assert_eq!(got.len(), 2, "{got:?}\n{src}");
}

// ---- the deepest accepted trees ---------------------------------------------

/// Whether `src` checks with no error.
fn accepted(src: &str) -> bool {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .all(|d| d.severity != ldh_diag::Severity::Error)
}

/// The largest `n` for which `make(n)` checks clean (a hole holds no
/// string, so a template nests no template: an `if` is the deep shape).
fn deepest_checked(make: &dyn Fn(usize) -> String) -> usize {
    let (mut lo, mut hi) = (1, 2);
    assert!(accepted(&make(lo)), "{}", make(lo));
    while accepted(&make(hi)) && hi < 4096 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if accepted(&make(mid)) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// A text `if` nested `n` deep, its innermost value 130 glyphs.
fn nested_text_ifs(n: usize) -> String {
    format!(
        "var c: bool = true\n{}",
        scene(&format!(
            "  let t = {}\"{}\"{}\n  text \"{{t}}\" at (0, 0) on bg\n",
            "if c { \"A\" } else { ".repeat(n),
            long(),
            " }".repeat(n)
        ))
    )
}

/// The deepest text `if` the checker accepts warns of its 130-glyph
/// branch, within the stack; and one deeper still, refused, does not
/// overflow it.
#[test]
fn the_deepest_accepted_text_if_warns() {
    let n = deepest_checked(&nested_text_ifs);
    assert!(n > 100, "n = {n}");
    assert_eq!(overflows(&nested_text_ifs(n)).len(), 1, "n = {n}");
    let parses = [ldh_syntax::check("t.ldh", &nested_text_ifs(n + 50))];
    ldh_check::check(&parses);
}

/// A `??` chain `n` long, its last default 130 glyphs.
fn coalesce_chain(n: usize) -> String {
    format!(
        "actor A 8x8 {{\n  label: text = \"\"\n}}\nvar r: A? = none\n{}",
        scene(&format!(
            "  let t = {}\"{}\"\n  text \"{{t}}\" at (0, 0) on bg\n",
            "r?.label ?? ".repeat(n),
            long()
        ))
    )
}

#[test]
fn the_longest_accepted_coalesce_chain_warns() {
    let n = deepest_checked(&coalesce_chain);
    assert_eq!(overflows(&coalesce_chain(n)).len(), 1, "n = {n}");
}

// ---- a hole's width ---------------------------------------------------------

/// `{n:FMT}` alone in a template, whatever the checker makes of the format:
/// accepted, it must warn when the width passes 128.
fn wide_hole(fmt: &str) -> (bool, usize) {
    let src = format!(
        "var n: u8 = 0\n{}",
        scene(&format!("  text \"{{n:{fmt}}}\" at (0, 0) on bg\n"))
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let c = ldh_check::check(&parses);
    let refused = c
        .diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error);
    let warned = c
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
        .count();
    (refused, warned)
}

#[test]
fn a_width_past_128_warns_or_is_refused() {
    for fmt in ["200", "0200"] {
        let (refused, warned) = wide_hole(fmt);
        assert!(refused || warned == 1, "{{n:{fmt}}} accepted silently");
    }
}

/// A width past `u32::MAX` parses as no width in bounds.rs ▸ `hole_width`
/// (`f.parse::<u32>().ok()`), so the hole counts 3 and the template is
/// silent, though the checker accepts the format.
#[test]
fn a_width_past_u32_warns_or_is_refused() {
    for fmt in ["5000000000", "99999999999999999999", "05000000000"] {
        let (refused, warned) = wide_hole(fmt);
        assert!(refused || warned == 1, "{{n:{fmt}}} accepted silently");
    }
}

/// Two widths that each fit a u32 saturate their sum to `UNBOUNDED`, and
/// the warning says the hole "can grow without end, a text that feeds on
/// itself", which nothing here does.
#[test]
fn two_huge_widths_are_not_called_a_text_that_feeds_on_itself() {
    let src = format!(
        "var n: u8 = 0\n{}",
        scene("  text \"{n:4000000000}{n:4000000000}\" at (0, 0) on bg\n")
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let c = ldh_check::check(&parses);
    if c.diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error)
    {
        return;
    }
    for d in c
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
    {
        assert!(!d.message.contains("feeds on itself"), "{}", d.message);
    }
}

// ---- the example games' test checks them -----------------------------------

/// text_overflows.rs ▸ `no_example_game_draws_the_warning` asserts no
/// warning but not that each game checks: a game refused for another
/// reason would pass it however its texts stand. Each checks clean.
#[test]
fn every_example_game_checks_clean_as_that_test_parses_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut games = 0;
    for dir in std::fs::read_dir(&root).expect("examples/") {
        let dir = dir.expect("an entry").path();
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        // A folder is one program across its files, as `ldh check DIR` reads it.
        let mut parses = Vec::new();
        let mut paths: Vec<_> = files
            .map(|f| f.expect("an entry").path())
            .filter(|f| f.extension().is_some_and(|e| e == "ldh"))
            .collect();
        paths.sort();
        for f in &paths {
            let src = std::fs::read_to_string(f).expect("the game's source");
            let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("game.ldh");
            parses.push(ldh_syntax::check(name, &src));
        }
        if parses.is_empty() {
            continue;
        }
        games += 1;
        let errors: Vec<_> = ldh_check::check(&parses)
            .diagnostics
            .iter()
            .filter(|d| d.severity == ldh_diag::Severity::Error)
            .map(|d| format!("{} {}", d.code.name(), d.message))
            .collect();
        assert!(errors.is_empty(), "{}: {errors:?}", dir.display());
    }
    assert!(games >= 5);
}
