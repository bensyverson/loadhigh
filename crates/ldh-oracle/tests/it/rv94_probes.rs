//! Review rv94's probes (leaf Tl7b7A) of 1a5dee9b (the platformer's
//! `$display`, `$measured`, `$scoped` and camera in ldh-oracle) and
//! 0093b91a (S7's ruled animation counter). Each says what it shows.

use std::fs;
use std::path::{Path, PathBuf};

use gbcli_protocol::{BuildArgs, Op};
use ldh_ir::{Layout, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, key_events, run_rom};
use ldh_oracle::{Scope, compare, scoped_by};

use crate::support::{Case, case, gbcli, interpret, program_source, repo, workdir};

// ---- gbcli-free -----------------------------------------------------------

#[test]
fn rv94_scoped_by_does_not_match_a_longer_name() {
    assert!(scoped_by("maps.level.r3c2", "maps.level."));
    assert!(!scoped_by("maps.levelx.r3c2", "maps.level."));
    assert!(!scoped_by("scene_fields.wonder", "scene_fields.won"));
    assert!(!scoped_by("maps.level", "maps.level."));
}

const SYM: &str =
    "00:0200 MainLoop\n00:C000 wTicks\n00:C002 wScene\n00:C003 wCamX\n00:C005 wTear\n";

fn plan(layout: &str) -> Result<Plan, ldh_oracle::gbcli::HarnessError> {
    Plan::new(&Layout::from_json(layout).unwrap(), &Symbols::parse(SYM))
}

/// A `$scoped` entry may not name `scene` or `ticks`, the fields that
/// guard every record: scoping `scene` hid a scene divergence, and every
/// scoped path with it (rv94 F2).
#[test]
fn rv94_scoping_the_scene_or_ticks_field_is_refused() {
    for entry in ["scene", "ticks"] {
        let layout = format!(
            r#"{{
      "$ready": "pc == MainLoop",
      "ticks": {{"address": "wTicks", "type": "u16"}},
      "scene": {{"address": "wScene", "type": "enum:Level,GameOver"}},
      "$scoped": {{"{entry}": "Level"}}
    }}"#
        );
        let Err(err) = plan(&layout) else {
            panic!("`$scoped` on `{entry}` was accepted")
        };
        assert!(err.to_string().contains(entry), "{err}");
    }
}

/// A whole-pixel camera at the ends of i16, and an unsigned one, decode
/// to px raw with the right sign and scale.
#[test]
fn rv94_camera_extremes_decode_with_sign_and_scale() {
    let layout = |ty: &str| {
        format!(
            r#"{{"$ready": "pc == MainLoop",
              "ticks": {{"address": "wTicks", "type": "u16"}},
              "camera.x": {{"address": "wCamX", "type": "{ty}"}}}}"#
        )
    };
    let p = plan(&layout("i16")).unwrap();
    let x = |v: &[i64]| p.decode(&[[0, 0].as_slice(), v].concat()).unwrap().camera.x;
    assert_eq!(x(&[0x00, 0x80]), -32768 * 256);
    assert_eq!(x(&[0xFF, 0x7F]), 32767 * 256);
    assert_eq!(x(&[0xFF, 0xFF]), -256);
    let u = plan(&layout("u8")).unwrap();
    assert_eq!(u.decode(&[0, 0, 200]).unwrap().camera.x, 200 * 256);
    let f = plan(&layout("fx")).unwrap();
    assert_eq!(f.decode(&[0, 0, 0x80, 0xFF]).unwrap().camera.x, -128);
}

/// An `empty` field hides a count difference by design: 1 against 9
/// agrees.
#[test]
fn rv94_an_empty_field_agrees_on_any_two_nonzero_counts() {
    let base = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "display": {"backlog": {"double": 0, "visible": 1}, "pending": 0, "shown": 0, "tear": 0}, "measured": null, "pools": {}, "rng": {}, "scene": "Level", "scene_fields": {}, "tick": 1, "vars": {}}"#;
    let ours = vec![TraceRecord::from_json_line(base).unwrap()];
    let mut theirs = ours.clone();
    theirs[0].display.as_mut().unwrap().backlog.visible = 9;
    let mut s = Scope::default();
    s.fields.insert("display.backlog.visible".into());
    s.empty.insert("display.backlog.visible".into());
    assert!(compare(&ours, &theirs, &s, "rom").agrees());
}

// ---- through gbcli --------------------------------------------------------

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            fs::copy(e.path(), t).unwrap();
        }
    }
}

/// S7's platformer ROM built from main.asm with `edits` applied, each
/// `(from, to)` replacing exactly one occurrence; None without gbcli.
fn build_plat(test: &str, c: &Case, edits: &[(&str, &str)]) -> Option<(PathBuf, PathBuf)> {
    let bin = gbcli()?;
    let work = workdir(test, &c.name);
    let s = work.join("spikes");
    copy_dir(&repo().join("spikes/s7/include"), &s.join("s7/include"));
    copy_dir(&repo().join("spikes/s7/rom/plat"), &s.join("s7/rom/plat"));
    for sib in ["s1", "s3"] {
        copy_dir(
            &repo().join("spikes").join(sib).join("include"),
            &s.join(sib).join("include"),
        );
    }
    let main = s.join("s7/rom/plat/main.asm");
    let mut text = fs::read_to_string(&main).unwrap();
    for (from, to) in edits {
        assert_eq!(text.matches(from).count(), 1, "edit site `{from}`");
        text = text.replacen(from, to, 1);
    }
    fs::write(&main, text).unwrap();
    let rom = work.join(format!("{}.gb", c.name));
    let mut serve = Serve::start(&bin, &work, None).unwrap();
    serve
        .build(BuildArgs {
            dir: Some(s.join("s7").display().to_string()),
            src: vec!["rom/plat".into()],
            include: ["include", "../s1/include", "../s3/include"]
                .map(String::from)
                .to_vec(),
            out: Some(rom.display().to_string()),
            ..BuildArgs::default()
        })
        .unwrap_or_else(|e| panic!("build: {e}"));
    Some((bin, rom))
}

fn rom_run(test: &str, c: &Case, edits: &[(&str, &str)]) -> Option<(Vec<TraceRecord>, Scope)> {
    let (bin, rom) = build_plat(test, c, edits)?;
    let work = rom.parent().unwrap().to_path_buf();
    let sym = fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&c.layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((&format!("{test}-{}", c.name), &rom))).unwrap();
    let recs = run_rom(&mut serve, &plan, &c.input).unwrap();
    Some((recs, plan.scope()))
}

const FREEZE: &str =
    "\tld a, [wSuspend]        ; frozen: the counter stops\n\tand a\n\tjp nz, DrawActor16Box\n";
const HERO_RESTART: &str =
    "\tXRARG an_h              ;   (a different animation restarts the cycle)\n\tXS5R 13, 0\n";
const WALK_RESTART: &str = "\tS5 12, A_WALK\n\tS5 13, 0\n";

/// Mutations of the ROM's new counter, each against the interpreter on
/// all three plat cases: which ones the frozen inputs catch.
#[test]
#[ignore = "rv94 probe: 15 ROM builds and runs through gbcli"]
fn rv94_which_counter_mutations_the_plat_cases_catch() {
    let mutants: [(&str, Vec<(&str, &str)>); 5] = [
        ("none", vec![]),
        ("no freeze test", vec![(FREEZE, "")]),
        ("no hero restart", vec![(HERO_RESTART, "")]),
        (
            "no walker restart",
            vec![(WALK_RESTART, "\tS5 12, A_WALK\n")],
        ),
        ("wrap at 256", vec![("\tinc a\n\tand 15\n", "\tinc a\n")]),
    ];
    let mut report = Vec::new();
    for name in ["plat-run", "plat-exit", "plat-mash"] {
        let c = case(name);
        let ours = interpret(&c, &program_source(&c));
        for (i, (label, edits)) in mutants.iter().enumerate() {
            let Some((rom, scope)) = rom_run(&format!("rv94m{i}"), &c, edits) else {
                return;
            };
            let v = compare(&ours, &rom, &scope, "rom");
            let first = v
                .first()
                .map(|d| format!("{} at {}", d.path, d.tick))
                .unwrap_or_default();
            report.push(format!(
                "{name} / {label}: agrees {} divergences {} {first}",
                v.agrees(),
                v.divergences
            ));
        }
    }
    eprintln!("{}", report.join("\n"));
    // As run 2026-11-14: the freeze test is caught by plat-exit alone, the
    // hero's restart by all three, the walker's restart and the wrap by
    // none (both equivalent on these inputs).
    let caught = |case: &str, label: &str| {
        report
            .iter()
            .any(|l| l.starts_with(&format!("{case} / {label}: agrees false")))
    };
    assert!(caught("plat-exit", "no freeze test"));
    assert!(!caught("plat-run", "no freeze test") && !caught("plat-mash", "no freeze test"));
    for c in ["plat-run", "plat-exit", "plat-mash"] {
        assert!(!caught(c, "none"));
        assert!(caught(c, "no hero restart"));
        assert!(!caught(c, "no walker restart"));
        assert!(!caught(c, "wrap at 256"));
    }
}

/// The ROM read without the late boundary (record k's `display` from
/// record k's own stop, as before 1a5dee9b would have had it): if this
/// agrees too, no plat case tells the shift from its absence.
#[test]
#[ignore = "rv94 probe: 3 ROM builds and runs through gbcli"]
fn rv94_the_plat_cases_agree_without_the_late_boundary_too() {
    let mut out = Vec::new();
    for name in ["plat-run", "plat-exit", "plat-mash"] {
        let c = case(name);
        let ours = interpret(&c, &program_source(&c));
        let Some((bin, rom)) = build_plat("rv94late", &c, &[]) else {
            return;
        };
        let work = rom.parent().unwrap().to_path_buf();
        let sym = fs::read_to_string(rom.with_extension("sym")).unwrap();
        let plan = Plan::new(&c.layout, &Symbols::parse(&sym)).unwrap();
        let mut serve =
            Serve::start(&bin, &work, Some((&format!("rv94late-{name}"), &rom))).unwrap();
        serve.call(Op::Run(plan.ready())).unwrap();
        let mut recs = Vec::new();
        let mut nonzero = 0;
        for (tick, keys) in (0..c.input.ticks).zip(key_events(&c.input)) {
            let pokes: Vec<_> = c
                .input
                .pokes
                .iter()
                .filter(|g| g.tick == tick)
                .flat_map(|g| g.pokes.iter().cloned())
                .collect();
            let r = serve
                .call(Op::Run(plan.boundary(tick, keys, &pokes).unwrap()))
                .unwrap();
            let vals: Vec<i64> = r
                .reads
                .unwrap()
                .into_iter()
                .map(|x| x.value.unwrap())
                .collect();
            let rec = plan.decode(&vals).unwrap();
            let d = rec.display.unwrap();
            if d.tear != 0 || d.shown != 0 || d.backlog.visible != 0 {
                nonzero += 1;
            }
            recs.push(rec);
        }
        let v = compare(&ours, &recs, &plan.scope(), "rom");
        out.push(format!(
            "{name}: unshifted agrees {} divergences {}; ROM display nonzero at {nonzero} boundaries",
            v.agrees(),
            v.divergences
        ));
        assert!(v.agrees() && nonzero == 0, "{name}: {v}");
    }
    eprintln!("{}", out.join("\n"));
}
