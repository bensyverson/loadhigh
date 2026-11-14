//! Rulings ▸ Forty-sixth round, the names and codes (leaf `nEpixS`):
//! D-NO-RESULT (question 180), a program's own `Dir` or `TileProps`
//! (question 181), a sound, song or kind name declared as another kind
//! (question 191), a palette's colors (question 192), and a frame list's
//! and an array's length and members (question 193).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .into_iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

/// Each diagnostic as `CODE: message :line:col`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} :{}:{}",
                d.code.name(),
                d.message,
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

// ---- question 181: a program's own Dir or TileProps -----------------------

#[test]
fn a_programs_own_dir_shadows_the_built_in() {
    assert_eq!(
        all("enum Dir { up, down }\n"),
        vec!["D-SHADOWS-BUILTIN: enum Dir shadows the built-in Dir :1:6"]
    );
}

#[test]
fn a_programs_own_tile_props_shadows_the_built_in() {
    assert_eq!(
        all("record TileProps { solid: bool }\n"),
        vec!["D-SHADOWS-BUILTIN: record TileProps shadows the built-in TileProps :1:8"]
    );
}

#[test]
fn a_dir_of_any_kind_shadows_the_built_in() {
    assert_eq!(
        all("var Dir: u8 = 0\n"),
        vec!["D-SHADOWS-BUILTIN: var Dir shadows the built-in Dir :1:5"]
    );
}

#[test]
fn a_refused_dir_leaves_the_built_in_meant() {
    // `.left` is a member of the built-in, not of the program's enum.
    assert_eq!(
        all("enum Dir { north, south }\nvar d: Dir = .left\n"),
        vec!["D-SHADOWS-BUILTIN: enum Dir shadows the built-in Dir :1:6"]
    );
}

#[test]
fn the_built_in_dir_and_tile_props_and_a_neighbor_name_check_clean() {
    clean("enum Dirs { up, down }\nvar d: Dir = .up\nvar e: Dirs = .down\n");
    clean(
        "tiles ts (empty, spike)\ntileprops ts { deadly: [spike] }\nmap level cell 8 tiles ts legend { '.': empty } \"\"\"\n.\n\"\"\"\nvar g: bool = false\nproc p() {\n  let t: TileProps = props_at(level, 0, 0)\n  g = t.solid || t.deadly\n}\n",
    );
}

// ---- question 180: a call with no result where a value stands --------------

const NO_RESULT: &str =
    "var n: u8 = 0\nproc p() {\n  n = 1\n}\nfn g() {\n}\nfn f(x: u8) -> u8 {\n  return x\n}\n";

#[test]
fn a_call_with_no_result_in_a_let_is_no_result() {
    let src = format!("{NO_RESULT}proc q() {{\n  let x = g()\n}}\n");
    let ds = checked(&src);
    assert_eq!(
        all(&src),
        vec!["D-NO-RESULT: g() has no result, so it is no value :11:11"]
    );
    assert_eq!(ds[0].remedy.as_deref(), Some("call it as a statement"));
}

#[test]
fn a_proc_with_no_result_as_a_whole_right_hand_side_is_no_result() {
    assert_eq!(
        all(&format!(
            "{NO_RESULT}proc q() {{\n  let x = p()\n  n = p()\n}}\n"
        )),
        vec![
            "D-NO-RESULT: p() has no result, so it is no value :11:11",
            "D-NO-RESULT: p() has no result, so it is no value :12:7",
        ]
    );
}

#[test]
fn a_call_with_no_result_as_an_argument_an_operand_or_a_condition_is_no_result() {
    assert_eq!(
        all(&format!(
            "{NO_RESULT}proc q() {{\n  n = f(g())\n  n = g() + 1\n  if g() {{\n    n = 2\n  }}\n}}\n"
        )),
        vec![
            "D-NO-RESULT: g() has no result, so it is no value :11:9",
            "D-NO-RESULT: g() has no result, so it is no value :12:7",
            "D-NO-RESULT: g() has no result, so it is no value :13:6",
        ]
    );
}

#[test]
fn a_built_in_with_no_result_as_a_value_is_no_result() {
    assert_eq!(
        all(
            "tiles ts (empty, wall)\nmap level cell 8 ram tiles ts legend { '.': empty } \"\"\"\n.\n\"\"\"\nproc q() {\n  let x = settile(level, 0, 0, ts.wall)\n}\n"
        ),
        vec!["D-NO-RESULT: settile(level, 0, 0, ts.wall) has no result, so it is no value :6:11"]
    );
}

#[test]
fn an_awaited_task_with_no_result_as_a_value_is_no_result() {
    assert_eq!(
        all("task t() {\n  wait 1\n}\nscene Main {\n  let x = await t()\n}\n"),
        vec!["D-NO-RESULT: await t() has no result, so it is no value :5:11"]
    );
}

#[test]
fn a_call_with_no_result_as_a_statement_checks_clean() {
    clean(&format!(
        "{NO_RESULT}proc q() {{\n  g()\n  p()\n  let _ = f(1)\n  f(2)\n  match n {{\n    0 => p()\n    _ => g()\n  }}\n}}\n"
    ));
}

// ---- question 191: a sound, song or kind name declared as another kind -----

const SOUNDS: &str = "sfx blip\nsong tune\nvar n: u8 = 0\n";

#[test]
fn play_naming_a_song_is_a_type_mismatch() {
    let src = format!("{SOUNDS}proc p() {{\n  play tune\n}}\n");
    assert_eq!(
        all(&src),
        vec!["D-TYPE-MISMATCH: expected sfx in play, found song (tune) :5:8"]
    );
    assert_eq!(
        checked(&src)[0].remedy.as_deref(),
        Some("write a value of sfx, or change the declaration")
    );
}

#[test]
fn music_naming_a_sound_is_a_type_mismatch() {
    assert_eq!(
        all(&format!("{SOUNDS}proc p() {{\n  music blip\n}}\n")),
        vec!["D-TYPE-MISMATCH: expected song in music, found sfx (blip) :5:9"]
    );
}

#[test]
fn play_of_a_name_that_holds_no_sound_is_a_type_mismatch() {
    assert_eq!(
        all(&format!(
            "{SOUNDS}proc p(s: u8) {{\n  play s\n  play n\n  play p\n}}\n"
        )),
        vec![
            "D-TYPE-MISMATCH: expected sfx in play, found u8 (s) :5:8",
            "D-TYPE-MISMATCH: expected sfx in play, found u8 (n) :6:8",
            "D-TYPE-MISMATCH: expected sfx in play, found proc (p) :7:8",
        ]
    );
}

#[test]
fn on_hit_naming_a_scene_is_a_type_mismatch() {
    let src = "scene Play {\n  wait 1\n}\nactor Hero 8x8 {\n  on hit Play { }\n}\n";
    assert_eq!(
        all(src),
        vec![
            "D-TYPE-MISMATCH: expected an actor kind or protocol in on hit, found scene (Play) :5:10"
        ]
    );
    assert_eq!(
        checked(src)[0].remedy.as_deref(),
        Some("name an actor kind or a protocol")
    );
}

#[test]
fn sounds_songs_and_kinds_of_the_right_kind_check_clean() {
    clean(&format!(
        "{SOUNDS}protocol Hurts {{ hp: u8 }}\nactor Foe: Hurts 8x8 {{\n  hp: u8 = 1\n}}\nactor Hero 8x8 {{\n  on hit Foe {{ }}\n  on hit Hurts as h {{ }}\n}}\nproc p(s: sfx, t: song) {{\n  play blip\n  play s\n  music tune\n  music t\n  music stop\n}}\n"
    ));
}

// ---- question 192: a palette color is a gray or #rgb -----------------------

#[test]
fn a_palette_color_that_is_no_gray_is_unknown_name() {
    let src = "palette warm (white, lightgray, darkgray, red)\n";
    assert_eq!(all(src), vec!["D-UNKNOWN-NAME: red is not declared :1:43"]);
    assert_eq!(
        checked(src)[0].remedy.as_deref(),
        Some("write white, lightgray, darkgray or black, or a hex color such as #f00")
    );
}

#[test]
fn a_misspelled_gray_names_the_nearest_gray() {
    assert_eq!(
        all("palette p (white, lightgrey, darkgray, blak)\n"),
        vec![
            "D-UNKNOWN-NAME: lightgrey is not declared; nearest: lightgray :1:19",
            "D-UNKNOWN-NAME: blak is not declared; nearest: black :1:40",
        ]
    );
}

#[test]
fn a_palette_color_named_like_a_declaration_is_still_no_color() {
    // A declared name is D-TYPE-MISMATCH against a color, naming what it
    // is; this expected `red is not declared`, which is false (review rv20
    // F6, after question 191's pattern).
    assert_eq!(
        all("var red: u8 = 0\npalette p (white, red, #864, black)\n"),
        vec!["D-TYPE-MISMATCH: expected a color in palette p, found u8 (red) :2:19"]
    );
}

// ---- question 193: a frame list's length, .len and an array's members -------

const ARRAYS: &str = "sprite hero 8x8 (stand, walk1, jump) {\n  walk: [walk1, stand]\n}\nvar xs: u8[4] = [0, 0, 0, 0]\nvar big: u8[300]\nvar k: u8 = 0\nvar f: u8 = 0\n";

#[test]
fn a_constant_index_past_a_sprites_frames_is_literal_range() {
    assert_eq!(
        all(&format!(
            "{ARRAYS}actor Hero 8x8 sprite hero {{\n  every frame {{\n    frame = hero.frames[3]\n  }}\n}}\n"
        )),
        vec![
            "D-LITERAL-RANGE: 3 does not fit an index of hero.frames (max 2) in hero.frames[3] :10:25"
        ]
    );
}

#[test]
fn len_is_a_number_on_every_array_and_frame_list() {
    assert_eq!(
        all(&format!(
            "{ARRAYS}proc p() {{\n  let a: bool = xs.len\n  let b: bool = hero.frames.len\n  let c: u8 = big.len\n}}\n"
        )),
        vec![
            "D-TYPE-MISMATCH: expected bool in local a, found u8 (xs.len) :9:17",
            "D-TYPE-MISMATCH: expected bool in local b, found u8 (hero.frames.len) :10:17",
            "D-NARROWING: assigning u16 (big.len) to u8 local c loses bits :11:3",
        ]
    );
}

#[test]
fn an_unknown_member_of_an_array_is_unknown_name() {
    assert_eq!(
        all(&format!(
            "{ARRAYS}proc p() {{\n  k = xs.nosuch\n  k = xs.lne\n  k = hero.frames.count\n}}\n"
        )),
        vec![
            "D-UNKNOWN-NAME: xs.nosuch is not declared :9:10",
            "D-UNKNOWN-NAME: xs.lne is not declared; nearest: xs.len :10:10",
            "D-UNKNOWN-NAME: hero.frames.count is not declared :11:19",
        ]
    );
}

#[test]
fn indexes_within_the_frames_and_len_in_the_looping_idiom_check_clean() {
    clean(&format!(
        "{ARRAYS}table foes: Foe (hp) {{\n  SLIME: 3\n}}\nrecord Foe {{ hp: u8 }}\nactor Hero 8x8 sprite hero {{\n  every frame {{\n    frame = hero.frames[2]\n    frame = hero.frames[k % hero.frames.len]\n    f = xs.len + foes.len\n    for i in 0..xs.len {{\n      xs[i] = 1\n    }}\n  }}\n}}\n"
    ));
}

#[test]
fn grays_and_hex_colors_check_clean() {
    clean(
        "palette a (white, lightgray, darkgray, black)\npalette b (#fff, #ca8, #864, #000)\npalette c (white, #10a810, #13af14, black)\n",
    );
}
