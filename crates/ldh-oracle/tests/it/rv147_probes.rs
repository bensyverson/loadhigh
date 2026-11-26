//! Review rv147's probes of the camera (8bfda327) and `edits N` maps
//! (84ad9cfe) on the ROM: small programs lowered, emitted, built through
//! gbcli and compared with the interpreter. Each probe asserts what the
//! language requires, so a red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// `camera` passed by value as a whole `v2` to a proc that writes
/// `camera`: the interpreter's parameter was a copy taken at the call
/// (call.rs), so `v.x` read the camera before the write, while the
/// lowering passes a record or vector that is one place's leaves by that
/// place's address (calls.rs ▸ store_args), so on the ROM `v.x` read it
/// after. Fixed as a `var` is (the control below): the checker refuses the
/// call by D-EXCLUSIVITY, `camera` being a place the callee writes (03 ▸
/// Parameters, Revision 587). This probe first accepted a build that
/// agreed or a lowering refusal; the refusal is the checker's, before
/// either side runs.
const ALIAS: &str = r#"game Cam { target: dmg, edition: 1 }
var seen: px = 0
proc shift(v: v2) {
  camera.x = 50
  seen = v.x
}
scene S {
  shift(camera)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_camera_passed_by_value_to_a_proc_writing_it() {
    let parses = vec![ldh_syntax::check("rv147-alias.ldh", ALIAS)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.diagnostics.iter().any(|d| d.message
            == "shift(camera): camera is written by shift, and camera is passed beside it"),
        "{:?}",
        checked.diagnostics
    );
}

/// The control: the same aliasing through a `var` is refused by the
/// checker's exclusivity rule, so the camera case is a camera-only gap.
const ALIAS_VAR: &str = r#"game Cam { target: dmg, edition: 1 }
var p: v2 = (0, 0)
var seen: px = 0
proc shift(v: v2) {
  p.x = 50
  seen = v.x
}
scene S {
  shift(p)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_var_passed_by_value_to_a_proc_writing_it_is_refused() {
    let parses = vec![ldh_syntax::check("rv147-aliasvar.ldh", ALIAS_VAR)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked
            .diagnostics
            .iter()
            .any(|d| d.message.contains("passed beside it")),
        "{:?}",
        checked.diagnostics
    );
}

/// A camera program that draws nothing (no map, no sprite, no text) has
/// no write queue, so no Publish and no VBlank step 2: SCX and SCY stay 0
/// on the ROM while the interpreter scrolls its picture by the camera.
const BARE: &str = r#"game Cam { target: dmg, edition: 1 }
scene S {
  camera = (20, 10)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_scroll_registers_without_a_queue() {
    use ldh_ir::{Address, FieldSpec, FieldType, LayoutItem};
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
    use ldh_tables::Scalar;

    let Some(bin) = crate::support::gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("rv147-bare.ldh", BARE)]));
    let checked = ldh_check::check(parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    assert!(lir.camera.is_some(), "the camera is kept");
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = crate::support::workdir("rv147", "bare");
    let Some(rom) = crate::built_roms::build(&bin, &work, "rv147-bare", &asm) else {
        return;
    };
    let symbols = Symbols::parse(&std::fs::read_to_string(rom.with_extension("sym")).unwrap());
    let mut seen = layout.clone();
    for (name, at) in [("scy", 0xFF42), ("scx", 0xFF43)] {
        seen.items.insert(
            1,
            LayoutItem::Field {
                path: format!("vars.{name}"),
                spec: FieldSpec {
                    address: Address::absolute(at),
                    ty: FieldType::Scalar(Scalar::U8),
                    when: None,
                },
            },
        );
    }
    let wide = Plan::new(&seen, &symbols).unwrap();
    let input = ldh_ir::Input::from_json(&ticks(6)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some(("rv147-bare", &rom))).unwrap();
    let records = run_rom(&mut serve, &wide, &input).unwrap();
    let last = records.last().expect("records");
    assert_eq!(last.camera.x >> 8, 20, "the camera");
    assert_eq!(last.vars["scx"], 20, "SCX follows the camera");
    assert_eq!(last.vars["scy"], 10, "SCY follows the camera");
}

/// `clear_edits` in an `allow tear` scene: the interpreter's queue_write
/// opts the group in (the scene's `allow tear`), as it does a `settile`'s;
/// the ROM's ClearEdits never calls TearOptIn, so 30 cells cleared in one
/// tick (over B = 170: 8 + 30 x 6 = 188) tear in a group not opted in,
/// which the oracle counts as an unallowed tear.
fn tear_source() -> String {
    let mut sets = String::new();
    for i in 0..30 {
        let (c, r) = (i % 15, i / 15);
        if i % 10 == 0 {
            sets.push_str(&format!("    if n == {} {{\n", 2 + i / 10));
        }
        sets.push_str(&format!("      settile(lv, {c}, {r}, t.empty)\n"));
        if i % 10 == 9 {
            sets.push_str("    }\n");
        }
    }
    format!(
        r#"game EditsTear {{ target: dmg, edition: 1 }}
tiles t (empty, coin)
map lv cell 8 edits 30 legend {{ '.': empty, 'o': coin }} """
ooooooooooooooo
ooooooooooooooo
"""
var n: u8 = 0
scene Level allow tear {{
  map lv
  every frame {{
    n += 1
{sets}    if n == 8 {{ clear_edits(lv) }}
  }}
}}
start Level
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_clear_edits_in_an_allow_tear_scene() {
    must_agree("rv147-edtear", &tear_source(), &ticks(14));
}

/// The control: the same 30 settiles, with no `clear_edits`, agree (each
/// `settile` opts its group in on both sides).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_settiles_in_an_allow_tear_scene_agree() {
    let src = tear_source().replace("    if n == 8 { clear_edits(lv) }\n", "");
    must_agree("rv147-edtear0", &src, &ticks(14));
}

/// A scene field's default reading `camera`, after an earlier scene moved
/// it: the interpreter resets the camera before the new scene's fields
/// start (lifecycle.rs ▸ start_scene), so the default reads (0, 0).
const DEFAULT: &str = r#"game Cam { target: dmg, edition: 1 }
var seen: px = 0
scene A {
  camera = (40, 30)
  yield
  goto B
}
scene B {
  cx: px = camera.x + 1
  seen = cx
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_a_scene_field_default_reads_the_reset_camera() {
    agrees_or_is_refused("rv147-default", DEFAULT, &ticks(6), "");
}

/// An `edits` map logged while another map of the array is shown, then
/// shown by the same scene's next start (`map LEVELS[i]`): the chosen
/// option's picture is drawn patched by its log.
const CHOSEN_PICTURE: &str = r#"game EditsPic { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map a cell 8 edits 4 legend { '.': empty, 'o': coin, '#': wall } """
oooo
"""
map b cell 8 edits 4 legend { '.': empty, 'o': coin, '#': wall } """
oooo
"""
let LEVELS: map[2] = [a, b]
var i: u8 = 0
var n: u8 = 0
scene Play {
  map LEVELS[i]
  every frame {
    n += 1
    if i == 0 && n == 2 {
      settile(b, 2, 0, t.wall)
      settile(b, 0, 0, t.empty)
    }
    if i == 0 && n == 3 {
      i = 1
      goto Play
    }
  }
}
start Play
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_a_chosen_edits_map_is_drawn_patched() {
    use gbcli_protocol::{Op, ReadArgs};
    use ldh_ir::Input;
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

    must_agree("rv147-edpic", CHOSEN_PICTURE, &ticks(8));
    let Some(bin) = crate::support::gbcli() else {
        return;
    };
    let parses = vec![ldh_syntax::check("rv147-edpic.ldh", CHOSEN_PICTURE)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let first = lir.maps[1].first_tile;
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = crate::support::workdir("rv147", "edpic-vram");
    let Some(rom) = crate::built_roms::build(&bin, &work, "rv147-edpicv", &asm) else {
        return;
    };
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some(("rv147-edpicv", &rom))).unwrap();
    let input = Input {
        ticks: 8,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap();
    let reads = (0..4).map(|c| format!("u8[${:04X}]", 0x9800 + c)).collect();
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .unwrap();
    let bytes: Vec<u8> = body
        .reads
        .unwrap()
        .into_iter()
        .map(|r| r.value.expect("a byte") as u8)
        .collect();
    let want: Vec<u8> = [0, 1, 2, 1].iter().map(|k| first + k).collect();
    assert_eq!(bytes, want, "map b's picture, patched by its log");
}

/// The new LIR fields (`Program::camera`, `Map::edits`) and ops
/// (`CameraClamp`, `ClearEdits`) survive a JSON round trip.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv147_camera_and_edits_lir_round_trips() {
    let src = CHOSEN_PICTURE.replace(
        "    n += 1\n",
        "    n += 1\n    camera.x += 1\n    if n == 5 { clear_edits(a) }\n",
    );
    let parses = vec![ldh_syntax::check("rv147-rt.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    assert!(lir.camera.is_some());
    assert!(lir.maps.iter().all(|m| m.edits.is_some()));
    let json = serde_json::to_string(&lir).unwrap();
    assert!(
        json.contains("camera_clamp") && json.contains("clear_edits"),
        "{json}"
    );
    let back: ldh_ir::lir::Program = serde_json::from_str(&json).unwrap();
    assert_eq!(back, lir);
}

/// `camera` named only in an assignment's place index, which camera.rs ▸
/// named does not walk: no camera is kept, so the read must be refused
/// (never a read of bytes no one placed), or agree.
const INDEX_ONLY: &str = r#"game Cam { target: dmg, edition: 1 }
var a: u8[4] = [0, 0, 0, 0]
scene S {
  a[(camera.x as i16) as u8] = 7
  loop { yield }
}
start S
"#;

#[test]
fn rv147_camera_named_only_in_a_place_index() {
    agrees_or_is_refused("rv147-index", INDEX_ONLY, &ticks(3), "");
}
