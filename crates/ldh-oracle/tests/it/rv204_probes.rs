//! Review rv204's probes of commit 0bc400d9 (stored-text holes at an
//! index, picked dialogs and menus, copied text locals). Each probe
//! asserts what the language requires: the ROM shows what the interpreter
//! shows. Names carry the `rv204-` prefix: must_agree's work folder is
//! shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::support::coded_game;
use crate::text_cells::cell_differences;
use crate::text_waits::{box_series, input};

fn cells_agree(name: &str, src: &str, at: &[u32]) {
    for &n in at {
        if let Some(d) = cell_differences(name, src, n) {
            assert!(d.is_empty(), "{name} after {n} ticks:\n{}", d.join("\n"));
        }
    }
}

/// A hole naming a top-level `let` text holding a template is taken when
/// stored (held ▸ a `let` global is `Now`), so the lowering copies its
/// glyphs then; the interpreter keeps the `let`'s value as it is
/// (text_store.rs ▸ find_source's `fixed`), whose `hp` hole may be a
/// place read when shown. (A `fn` call's hole is refused by the checker,
/// TemplateHoleNotAddressable.)
const LET_COPY: &str = r#"game Rv204Let { target: dmg, edition: 1 }
record Tag { name: text, k: u8 }
var hp: u8 = 3
var s: text
var t: text
let LABEL: text = "HP {hp}"
let REC: Tag = Tag(name: "R{hp}", k: 1)
scene S {
  s = "[{LABEL}]"
  t = "[{REC.name}]"
  hp = 9
  every frame {
    text t at (0, 2)
    text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
    text "UVWXYZ0123456789ABCD" at (0, 17)
    text s at (0, 0)
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_let_template_copied_agrees() {
    must_agree("rv204-letcopy", LET_COPY, &ticks(3));
    cells_agree("rv204-letcopy-cells", LET_COPY, &[2, 3]);
}

/// A copy of exactly 128 glyphs, shown from column 12 so its last glyph
/// lands on a visible cell (row 4, column 11).
fn copy_n(n: usize) -> String {
    let glyphs: String = (0..n).map(|i| (b'A' + (i % 26) as u8) as char).collect();
    format!(
        r#"game Rv204Copy128 {{ target: dmg, edition: 1 }}
var s: text
scene S {{
  let t = "{glyphs}"
  s = "{{t}}"
  every frame {{
    text s at (12, 0)
  }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_copy_of_exactly_128_glyphs_agrees() {
    let src = copy_n(128);
    must_agree("rv204-copy128", &src, &ticks(3));
    cells_agree("rv204-copy128-cells", &src, &[2]);
}

/// Element holes into a `var` array of texts whose places grew to hold a
/// copy (stride 2 + 129), at a `var` index read when shown and at a local
/// index copied when stored; the elements' own holes read `n` when shown.
const ELEM_STRIDE: &str = r#"game Rv204Stride { target: dmg, edition: 1 }
var n: u8 = 1
var lang: u8 = 0
var names: text[3]
var a: text
var b: text
var c: text
scene S {
  names[0] = "ZERO{n}"
  names[1] = "ONE{n}"
  names[2] = "TWO{n}"
  let w = "LOC"
  c = "{w}"
  a = "A {names[lang]}"
  var k: u8 = 2
  b = "B {names[k]}"
  k = 0
  every frame {
    text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
    text "UVWXYZ0123456789ABCD" at (0, 17)
    text a at (0, 0)
    text b at (0, 2)
    text c at (0, 4)
    lang = (lang + 1) % 3
    n = n + 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_element_holes_into_grown_text_places_agree() {
    must_agree("rv204-stride", ELEM_STRIDE, &ticks(5));
    cells_agree("rv204-stride-cells", ELEM_STRIDE, &[2, 3, 4]);
}

/// Element holes in a proc at a parameter index (copied), a table's cell
/// and a `let` array's text, and a `u16` index into a table past 256 rows,
/// read when shown from a `var` and copied from a local.
fn elem_wide() -> String {
    let rows: Vec<String> = (0..300u32).map(|i| format!("  {}", i % 251)).collect();
    format!(
        r#"game Rv204Wide {{ target: dmg, edition: 1 }}
record R {{ a: u8 }}
table big: R (a) {{
{}
}}
let WORDS: text[3] = ["UNO", "DOS", "TRES"]
var k: u16 = 250
var p: text
var q: text
var r: text
proc keep(i: u8) {{
  p = "{{WORDS[i]}}/{{big[i].a}}"
}}
scene S {{
  keep(2)
  q = "{{big[k].a}}"
  var j: u16 = 299
  r = "{{big[j].a}}"
  j = 0
  every frame {{
    text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
    text "UVWXYZ0123456789ABCD" at (0, 17)
    text p at (0, 0)
    text q at (0, 2)
    text r at (0, 4)
    k = (k + 7) % 300
  }}
}}
start S
"#,
        rows.join("\n")
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_wide_and_proc_element_holes_agree() {
    let src = elem_wide();
    must_agree("rv204-wide", &src, &ticks(6));
    cells_agree("rv204-wide-cells", &src, &[2, 3, 5]);
}

/// A menu picked by a local copy of the language among three values,
/// each value reached, its result kept, and a local read after the await.
const PICK3: &str = r#"game Rv204Pick3 { target: dmg, edition: 1 }
let A = ["RED", "AKA", "ROJO"]
let B = ["BLUE", "AO", "AZUL"]
var lang: u8 = 0
var got: u8 = 0
var seen: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let l = lang
    let before: u8 = 40 + l
    let m = await menu [A[l], B[l], "X"]
    match m {
      .Pick(i) => { got = got *% 4 +% i }
      .Back => { got +%= 100 }
    }
    seen = before
    lang = (lang + 1) % 3
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_menu_picked_among_three_values_agrees() {
    const GAP: u32 = 8;
    let presses: [&[&str]; 6] = [&["down"], &["a"], &["a"], &["down"], &["down"], &["a"]];
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(presses).collect();
    must_agree("rv204-pick3", PICK3, &input(8 * GAP, &keys));
    let at: Vec<u32> = (1..=6).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("rv204-pick3-cells", PICK3, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Sixteen values, the most a wait is laid out as: builds and agrees.
fn pick_n(n: usize) -> String {
    let items: Vec<String> = (0..n).map(|i| format!("\"W{i}\"")).collect();
    format!(
        r#"game Rv204PickN {{ target: dmg, edition: 1 }}
let W = [{}]
var lang: u8 = 15
var got: u8 = 0
scene S {{
  messages rows 4 at row 14
  wait 1
  loop {{
    let m = await menu [W[lang], "X"]
    match m {{
      .Pick(i) => {{ got = got *% 4 +% i }}
      .Back => {{ got +%= 100 }}
    }}
    lang = (lang + 1) % {n}
  }}
}}
start S
"#,
        items.join(", ")
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_menu_picked_among_sixteen_values_agrees() {
    let src = pick_n(16);
    let presses: [&[&str]; 3] = [&["a"], &["down"], &["a"]];
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * 8).zip(presses).collect();
    must_agree("rv204-pick16", &src, &input(32, &keys));
    assert!(box_inks(&src, 5, 14) > 20, "the menu shows");
    if let Some(d) = box_series("rv204-pick16-cells", &src, &keys, &[5, 13, 29], 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A local array of templates at a local and a constant index, a local
/// record's text field, and a copy of a local holding a copy: each is
/// taken as its glyphs when stored, so `n`'s later value never shows.
const LOCAL_TEXTS: &str = r#"game Rv204Locals { target: dmg, edition: 1 }
record Tag { name: text, k: u8 }
var n: u8 = 1
var p: text
var q: text
var r: text
var s: text
scene S {
  let loc: text[2] = ["A{n}", "B{n}"]
  var k: u8 = 1
  p = "{loc[1]}/{k}"
  q = "{loc[0]}"
  let t = Tag(name: "T{n}", k: 4)
  r = "{t.name}"
  let a = "X{n}"
  let b = "[{a}]"
  s = "<{b}>"
  k = 0
  n = 7
  every frame {
    text p at (0, 0)
    text q at (0, 2)
    text r at (0, 4)
    text s at (0, 6)
    text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
    text "UVWXYZ0123456789ABCD" at (0, 17)
  }
}
start S
"#;

/// A program that only `say`s a stored template copying a text local
/// draws no `text`: the copy must still hold the local's glyphs (ldh-gb
/// text_store.rs ▸ copy writes an empty copy where `any` is false).
const SAY_COPY: &str = r#"game Rv204SayCopy { target: dmg, edition: 1 }
var s: text
scene S {
  messages rows 4 at row 14
  let who = "ADA"
  s = "HI {who}!"
  wait 1
  await say s
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_say_of_a_copied_text_agrees() {
    must_agree("rv204-saycopy", SAY_COPY, &ticks(30));
    assert!(box_inks(SAY_COPY, 28, 14) > 20, "the say shows");
    if let Some(d) = box_series("rv204-saycopy-cells", SAY_COPY, &[], &[12, 28], 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// The interpreter's glyph pixels on screen rows `top` on after `ticks`
/// ticks with no keys, so a box compare is not two blanks agreeing.
fn box_inks(src: &str, ticks: u32, top: usize) -> usize {
    let parses = vec![ldh_syntax::check("rv204-inks.ldh", &coded_game(src))];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
    }
    let font = gbcli_protocol::FontAsset {
        source: "coded".into(),
        label: "Coded".into(),
        fixed: true,
        glyphs: (lir.font.iter())
            .map(|&c| gbcli_protocol::FontGlyph {
                key: c.to_string(),
                width: 8,
                rows: [(c as u32 & 0xFF) as u8, 0xFF, 0, 0, 0, 0, 0, 0],
                origin: gbcli_protocol::GlyphOrigin::Drawn,
            })
            .collect(),
    };
    let mut art = ldh_interp::Art::default();
    art.fonts.insert("coded".into(), font);
    let frame = interp.frame(&art);
    let width = usize::from(frame.width);
    // The box's paper is shade 3; a coded glyph's empty rows show 0.
    frame.shades[top * 8 * width..]
        .iter()
        .filter(|&&s| s != 3)
        .count()
}

/// Two actors of a pool each copy a framed text local, built before a
/// wait and stored after it, into their own `var`; then a template stored
/// with an element hole at the actor's copied field index.
const ACTOR_COPY: &str = r#"game Rv204Actors { target: dmg, edition: 1 }
let WORDS: text[3] = ["UNO", "DOS", "TRES"]
var t: u8 = 0
var one: text
var two: text
actor K 8x8 {
  id: u8 = 0
  let me = id
  let nm = "K{me}T{t}"
  wait 2
  let i = id
  if id == 1 { one = "<{nm}>{WORDS[i]}" } else { two = "<{nm}>{WORDS[i]}" }
  loop { yield }
}
pool ks: K[2]
scene S {
  every frame {
    t += 1
    text one at (0, 0)
    text two at (0, 2)
    text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
    text "UVWXYZ0123456789ABCD" at (0, 17)
  }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_actors_copying_framed_text_locals_agree() {
    must_agree("rv204-actors", ACTOR_COPY, &ticks(6));
    cells_agree("rv204-actors-cells", ACTOR_COPY, &[3, 5]);
}

/// A dialog picked by the language whose texts are `let` templates
/// reading a `var` (read at the `await`), with a choice kept.
const PICK_TEMPLATES: &str = r#"game Rv204PickT { target: dmg, edition: 1 }
let ASK = ["HP {hp}?", "TAIRYOKU {hp}?"]
let YES = ["YES", "HAI"]
var lang: u8 = 0
var hp: u8 = 5
var got: u8 = 0
scene S {
  messages rows 4 at row 14
  every frame { hp +%= 1 }
  wait 1
  loop {
    let c = await dialog ASK[lang] choice [YES[lang], "NO"]
    match c {
      .Pick(i) => { got = got *% 4 +% i }
      .Back => { got +%= 100 }
    }
    lang = (lang + 1) % 2
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_dialog_picked_among_let_templates_agrees() {
    let presses: [&[&str]; 4] = [&["a"], &["a"], &["a"], &["down"]];
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * 20).zip(presses).collect();
    must_agree("rv204-pickt", PICK_TEMPLATES, &input(90, &keys));
    assert!(box_inks(PICK_TEMPLATES, 18, 14) > 20, "the dialog shows");
    let at: Vec<u32> = vec![18, 38, 58, 78, 85];
    if let Some(d) = box_series("rv204-pickt-cells", PICK_TEMPLATES, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A `u16` index, which chain_indexes now lets through (06 Revision
/// 1135), into a `let` array, a `var` array read and written, and a
/// `var` array of records. Refused by name at 0bc400d9 (only a table's
/// chain takes a `u16` row); kept to catch the day it builds.
const WIDE_INDEX: &str = r#"game Rv204WideIx { target: dmg, edition: 1 }
record P { a: u8, b: u16 }
let NUMS: u8[3] = [7, 8, 9]
var xs: u8[4] = [1, 2, 3, 4]
var ps: P[3] = [P(a: 1, b: 100), P(a: 2, b: 200), P(a: 3, b: 300)]
var k: u16 = 0
var x: u8 = 0
var y: u8 = 0
var z: u16 = 0
scene S {
  every frame {
    x = NUMS[2]
    y = xs[k % 4]
    xs[k % 4] = y + 10
    z = ps[k % 3].b
    ps[k % 3].a = ps[k % 3].a + 1
    k = k + 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_u16_index_into_small_arrays_agrees() {
    crate::rv114_probes::agrees_or_is_refused(
        "rv204-wideix",
        WIDE_INDEX,
        &ticks(9),
        "wider than a byte",
    );
}

/// A menu picked among 17 values, one past the most a wait is laid out
/// as: refused by name, not built wrong.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_menu_picked_among_seventeen_values_is_refused_by_name() {
    crate::rv114_probes::agrees_or_is_refused(
        "rv204-pick17",
        &pick_n(17),
        &ticks(4),
        "not a literal",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_local_texts_copied_when_stored_agree() {
    must_agree("rv204-locals", LOCAL_TEXTS, &ticks(3));
    cells_agree("rv204-locals-cells", LOCAL_TEXTS, &[2]);
}

/// A `let` record inside a `let` record whose text holds a place, and a
/// literal `let`: each spliced, so a place is read when shown (04
/// Revision 1185). (A `let` template with a `let` text hole is refused as a
/// top-level template, text_statics.rs.)
const LET_NESTED: &str = r#"game Rv204Nest { target: dmg, edition: 1 }
record Inner { name: text }
record Outer { inner: Inner, k: u8 }
var hp: u8 = 3
var s: text
var t: text
var u: text
let PLAIN: text = "OK"
let O: Outer = Outer(inner: Inner(name: "N{hp}"), k: 1)
scene S {
  s = "[{PLAIN}]"
  t = "[{O.inner.name}]"
  u = "{PLAIN}{PLAIN}"
  hp = 7
  every frame {
    text s at (0, 0)
    text t at (0, 1)
    text u at (0, 2)
    text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
    text "UVWXYZ0123456789ABCD" at (0, 17)
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv204_a_nested_let_templates_agree() {
    must_agree("rv204-letnest", LET_NESTED, &ticks(3));
    cells_agree("rv204-letnest-cells", LET_NESTED, &[2, 3]);
}

/// The labels in the `.sym` of the ROM built from `src`; None when gbcli
/// has no RGBDS.
fn symbols(case: &str, src: &str) -> Option<Vec<String>> {
    let bin = crate::support::gbcli()?;
    let lir = crate::banks_rom::lowered(case, src, true);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = crate::support::workdir("rv204-gate", case);
    let rom = crate::built_roms::build(&bin, &work, case, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    Some(
        sym.lines()
            .filter_map(|l| l.split_once(' ').map(|(_, label)| label.to_owned()))
            .collect(),
    )
}

fn gate_program(decls: &str, local: &str, hole: &str) -> String {
    format!(
        "game Rv204Gate {{ target: dmg, edition: 1 }}\nvar n: u8 = 5\nvar s: text\n{decls}\n\
         scene S {{\n  {local}\n  s = \"HI {hole}\"\n  every frame {{\n    text s at (0, 0)\n  }}\n}}\nstart S\n"
    )
}

/// textstore.asm's `.elem` and `.cglyphs` blocks (about 150 bytes of
/// ROM0) are assembled only for a program with an element or a copy piece,
/// as TEXT_FX gates the shortest-decimal table; each alone leaves the
/// other out.
#[test]
fn rv204_b_element_and_copy_blocks_are_gated() {
    let has = |syms: &[String], suffix: &str| syms.iter().any(|l| l.ends_with(suffix));
    let Some(plain) = symbols("rv204-g-plain", &gate_program("", "", "{n}")) else {
        return;
    };
    assert!(has(&plain, "TextShow.next"), "the walk is built");
    assert!(!has(&plain, ".elem") && !has(&plain, ".cglyphs"), "plain");
    let elem = symbols(
        "rv204-g-elem",
        &gate_program("let ARR: u8[3] = [1, 2, 3]", "", "{ARR[n]}"),
    )
    .unwrap();
    assert!(has(&elem, ".elem") && !has(&elem, ".cglyphs"), "element");
    let copy = symbols("rv204-g-copy", &gate_program("", "let t = \"Y{n}\"", "{t}")).unwrap();
    assert!(has(&copy, ".cglyphs") && !has(&copy, ".elem"), "copy");
}
