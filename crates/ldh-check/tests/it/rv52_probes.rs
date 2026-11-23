//! Review rv52's probes of std module merging into the typed AST (403299b),
//! std.grid's embedding and imported std types (54638fe), and std.racer's
//! embedding (cc9af25). `diags` is today's checker only without
//! `--features ldh-check/core-typing`; under shadow mode `ldh_check::check`
//! also carries the elaborator's judges. Each red probe is ignored with its
//! finding's number; the green ones hold what was checked and found sound.
// file-length: exempt (one review's probes, each red one a finding's reproduction)

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};
use ldh_ir::ast::FileId;

fn parse_named(name: &str, src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check(name, src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    [parse_named("t.ldh", src)]
}

/// `ldh_check::check`'s error diagnostics, as `CODE :line message`.
fn diags(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

fn probe(src: &str) -> ProgramProbe {
    elaborated(&parse(src))
}

fn typed(src: &str) -> ldh_ir::ast::Program {
    let parses = parse(src);
    let c = ldh_check::check(&parses);
    c.runnable()
        .cloned()
        .unwrap_or_else(|| panic!("no typed AST: {:?}\n{src}", c.diagnostics))
}

// ---- names: no shadowing, no leak ---------------------------------------------

/// 03 ▸ How `use std.m` resolves: `sound.stop` is distinct from a program's
/// own `stop`, and each call names its own.
#[test]
fn rv52_a_programs_own_name_beside_a_std_member_keeps_its_own_declaration() {
    let src =
        "use std.sound\nproc stop(v: u8) {\n}\nproc go() {\n  stop(3)\n  sound.stop(.wave)\n}\n";
    let p = probe(src);
    assert!(p.defects.is_empty() && p.diags.is_empty(), "{p:?}");
    let t = p.program.expect("typed");
    assert!(t.contains("    proc stop(3u8)\n"), "{t}");
    assert!(t.contains("    proc sound.stop(sound.Voice.wave)\n"), "{t}");
    let prog = typed(src);
    let own = prog.callables.iter().find(|c| c.name == "stop").unwrap();
    assert_eq!(own.origin.file, FileId(0));
    let std = prog
        .callables
        .iter()
        .find(|c| c.name == "sound.stop")
        .unwrap();
    assert_eq!(std.origin.file, FileId(1));
}

/// A std member is not reachable bare without `use std.m { x }`.
#[test]
fn rv52_a_std_member_does_not_leak_unqualified() {
    for src in [
        "use std.sound\nproc go() {\n  stop(.wave)\n}\n",
        "use std.grid\nvar c: Cell? = none\n",
        "use std.grid\nactor Rock: Gridded 16x16 {\n  hp: u8 = 1\n}\n",
    ] {
        let d = diags(src);
        assert!(
            d.iter().any(|d| d.starts_with("D-UNKNOWN-NAME")),
            "{d:?}\n{src}"
        );
    }
}

/// A program's own `Cell` beside `use std.grid` (no braces) is its own
/// type, and grid's bodies keep theirs.
#[test]
fn rv52_a_programs_own_type_beside_a_std_type_of_its_name() {
    let src = "use std.grid\nrecord Cell { a: u8 }\nvar c: Cell = Cell(a: 1)\nvar g: grid.Cell = grid.Cell(x: 1, y: 2)\nproc p() {\n  c.a = 300\n}\n";
    let d = diags(src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].contains(":6") && d[0].contains("u8"), "{d:?}");
}

// ---- a module reached twice ---------------------------------------------------

/// `sound` used directly and through `sequencer`, in a program of two
/// files: each module's callables point into its own module file, and the
/// file each origin names holds that callable's source. `sound` is merged
/// once (rulings ▸ Sixty-seventh round 8).
#[test]
fn rv52_a_module_reached_twice_keeps_each_copys_file() {
    let files = [
        parse_named("a.ldh", "use std.sound\nvar x: u8 = 0\n"),
        parse_named(
            "b.ldh",
            // Its own `use std.sound`: a `use` reaches only its own file
            // (rulings ▸ Seventieth round 1).
            "use std.sequencer\nuse std.sound\nproc go() {\n  sound.stop(.wave)\n}\n",
        ),
    ];
    let c = ldh_check::check(&files);
    let prog = c
        .runnable()
        .cloned()
        .unwrap_or_else(|| panic!("{:?}", c.diagnostics));
    // Files after the program's, in the order std_merge gives them, a
    // module after the modules it uses (rulings ▸ Hundred-fifth round 1):
    // sound., sequencer.
    let sources = [
        ldh_std::Module::Sound.source(),
        ldh_std::Module::Sequencer.source(),
    ];
    let prefixes = ["sound.", "sequencer."];
    let mut seen = 0;
    for cl in &prog.callables {
        let Some(i) = prefixes
            .iter()
            .enumerate()
            .filter(|(_, p)| cl.name.starts_with(**p))
            .map(|(i, p)| (i, p.len()))
            .max_by_key(|(_, l)| *l)
            .map(|(i, _)| i)
        else {
            assert!(cl.origin.file.0 < 2, "{}", cl.name);
            continue;
        };
        assert_eq!(cl.origin.file, FileId(2 + i as u32), "{}", cl.name);
        let bare = &cl.name[prefixes[i].len()..];
        let text = &sources[i][cl.origin.span.start as usize..cl.origin.span.end as usize];
        let head = text.split('(').next().unwrap_or("");
        assert!(
            head.ends_with(&format!(" {bare}")),
            "{} -> {head:?}",
            cl.name
        );
        seen += 1;
    }
    assert!(seen > 30, "{seen}");
}

/// S1: a module reached twice is one instance (rulings ▸ Sixty-seventh
/// round 8). The music app (05-kernel-sequencer ▸ :115) uses `std.sound`
/// and `std.sequencer`; its own `sound.stop` and the sequencer's notes
/// write the one `sound.pending`.
#[test]
fn rv52_a_module_reached_twice_is_one_state() {
    let prog = typed("use std.sound\nuse std.sequencer\n");
    let copies: Vec<&str> = prog
        .globals
        .iter()
        .map(|g| g.name.as_str())
        .filter(|n| n.ends_with("sound.pending"))
        .collect();
    assert_eq!(copies, ["sound.pending"], "{copies:?}");
}

/// Today's checker declares a module std.sequencer reaches under its own
/// name, as the program's `use std.sound` does: one `sound.pending`.
#[test]
fn rv52_todays_checker_declares_a_nested_module_once() {
    let parses = parse("use std.sequencer\n");
    let c = ldh_check::check(&parses);
    let syms = &c.program.symbols;
    assert!(syms.global("sound.pending").is_some());
    assert!(syms.global("sequencer.sound.pending").is_none());
}

// ---- origins -----------------------------------------------------------------

/// F1: a std record's field takes the origin of a program item that shares
/// its name (program_decls.rs ▸ skeleton's `field` looks fields up among
/// top-level item names), so `sound.Tone.length` points at the program's
/// `var length` in file 0; std_merge.rs ▸ place sets the record's origin,
/// never its fields'. A program record has the same fault (`R.x` at
/// `var x`).
#[test]
fn rv52_a_std_record_fields_origin_is_in_its_module() {
    let prog = typed("var length: u8 = 0\nuse std.sound\n");
    let tone = prog
        .records
        .iter()
        .find(|r| r.name == "sound.Tone")
        .unwrap();
    assert_eq!(tone.origin.file, FileId(1));
    for f in &tone.fields {
        assert_eq!(f.origin.file, FileId(1), "{} {:?}", f.name, f.origin);
    }
}

#[test]
fn rv52_a_program_record_fields_origin_is_not_a_global_of_its_name() {
    let src = "var x: u8 = 0\nrecord R { x: u8 = 1 }\n";
    let prog = typed(src);
    let r = prog.records.iter().find(|r| r.name == "R").unwrap();
    let x = prog.globals.iter().find(|g| g.name == "x").unwrap();
    assert_ne!(r.fields[0].origin, x.origin);
}

/// F2: a std protocol keeps the skeleton's hidden origin in file 0, the
/// program's file: std_merge.rs ▸ place sets origins for records, enums,
/// unions, tables, globals and callables only (protocols, kinds, scenes,
/// pools and assets are left).
#[test]
fn rv52_a_std_protocols_origin_is_in_its_module() {
    let prog = typed("use std.racer\n");
    let rival = prog
        .protocols
        .iter()
        .find(|p| p.name == "racer.Rival")
        .unwrap();
    assert_eq!(rival.origin.file, FileId(1), "{:?}", rival.origin);
}

// ---- assets ------------------------------------------------------------------

/// F3: a name declared twice means its first declaration (03 ▸ Scopes and
/// names, Revision 42/45), but asset_members.rs ▸ with_assets keeps the
/// later sprite's frames, so the elaborator calls the first sprite's
/// `hero.walk1` undeclared.
#[test]
fn rv52_a_refused_sprites_frames_do_not_replace_the_firsts() {
    let src = "sprite hero 8x8 (stand, walk1)\nsprite hero 8x8 (zap)\nactor A 8x8 sprite hero {\n  every frame {\n    frame = hero.walk1\n  }\n}\n";
    let p = probe(src);
    assert!(
        !p.diags.iter().any(|d| d.starts_with("D-UNKNOWN-NAME")),
        "{:?}",
        p.diags
    );
}

// ---- imported std types in today's checker -------------------------------------

/// Sound: an imported protocol is grid's. Conformance is checked against
/// grid's fields, and a non-conformer is refused at the call.
#[test]
fn rv52_imported_protocol_conformance_is_checked() {
    let d = diags("use std.grid { Gridded }\nactor Rock: Gridded 16x16 {\n  cell: u8 = 0\n}\n");
    assert!(
        d.iter()
            .any(|d| d.starts_with("D-PROTOCOL-FIELD-MISSING :2") && d.contains("grid.Cell")),
        "{d:?}"
    );
    let d = diags(
        "use std.grid { Gridded }\nuse std.topdown { Gridded }\nactor Rock: Gridded 16x16 {\n  hp: u8 = 1\n  every frame { grid.face(self, Dir.left) }\n}\n",
    );
    assert!(
        d.iter().any(|d| d.starts_with("D-TYPE-MISMATCH :5")),
        "{d:?}"
    );
}

/// F4: an embedded module's protocol walked as a set leaves its binder
/// untyped in today's checker, so `g.cell = 3` is accepted, where the same
/// loop over a program's protocol is D-TYPE-MISMATCH (03 ▸ How `use std.m`
/// resolves: each item is the program's `m.item` with its real type;
/// Revision 107: an imported type is the module's type). Fixed (leaf
/// PxjVjO) in today's checker (imports.rs ▸ imported_value, std_members.rs
/// ▸ std_value) and in the elaborator (flow.rs ▸ for_source). The `any`
/// case moved to its own probe below: its predicate is untyped over a
/// program's protocol too.
#[test]
fn rv52_a_std_protocol_walked_as_a_set_types_its_binder() {
    let own = "record C { x: u8 }\nprotocol G { cell: C }\nproc f() {\n  for g in G {\n    g.cell = 3\n  }\n}\n";
    assert!(
        diags(own)
            .iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH :5")),
        "the control"
    );
    for src in [
        "use std.grid { Gridded }\nproc f() {\n  for g in Gridded {\n    g.cell = 3\n  }\n}\n",
        "use std.grid\nproc f() {\n  for g in grid.Gridded {\n    g.cell = 3\n  }\n}\n",
    ] {
        let d = diags(src);
        assert!(
            d.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
            "{d:?}\n{src}"
        );
    }
}

/// Split from F4 (leaf PxjVjO): `any(P, it.cell == 3)` compares a record
/// with 3, but neither checker refuses it, over an imported protocol or a
/// program's own (`protocol G { cell: C }` with `any(G, it.cell == 3)`
/// checks clean in both builds), so it is no import fault: `it`'s type in
/// a protocol's `any` predicate is the open part.
#[test]
fn rv52_a_protocols_any_predicate_is_typed() {
    for src in [
        "record C { x: u8 }\nprotocol G { cell: C }\nproc f() {\n  let b = any(G, it.cell == 3)\n}\n",
        "use std.grid { Gridded }\nproc f() {\n  let b = any(Gridded, it.cell == 3)\n}\n",
    ] {
        let d = diags(src);
        assert!(
            d.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
            "{d:?}\n{src}"
        );
        // The elaborator's own verdict, in both builds.
        let p = probe(src);
        assert!(
            p.diags.iter().any(|d| d.starts_with("D-TYPE-MISMATCH")),
            "{p:?}\n{src}"
        );
    }
}

/// NZfZoP: a well-typed predicate over a protocol, the program's own or an
/// imported one, types `it` as a reference of the protocol in both checkers,
/// and the typed AST names the protocol's live conformers.
#[test]
fn nzf_a_protocols_any_predicate_that_fits_is_clean() {
    for (src, name) in [
        (
            "record C { x: u8 }\nprotocol G { cell: C }\nproc f() {\n  let b = any(G, it.cell.x == 3)\n}\n",
            "G",
        ),
        (
            "use std.grid { Gridded }\nproc f() {\n  let b = all(Gridded, it.cell.x == 3)\n}\n",
            "grid.Gridded",
        ),
    ] {
        assert!(diags(src).is_empty(), "{:?}\n{src}", diags(src));
        let p = probe(src);
        assert!(p.defects.is_empty() && p.diags.is_empty(), "{p:?}");
        let t = p.program.expect("typed");
        assert!(t.contains(&format!("({name}, ")), "{t}");
    }
}

/// F5: a name two modules bring is D-AMBIGUOUS-NAME at each use (03 ▸
/// Scopes and names, Revision 38). As a written type, and in a
/// conformance, it is used and nothing is reported: imported_type returns
/// None and the name stays quietly untyped.
#[test]
fn rv52_an_ambiguous_imported_type_is_reported_where_it_is_used() {
    for (src, line) in [
        (
            "use std.grid { Cell }\nuse std.topdown { Cell }\nvar c: Cell? = none\n",
            3,
        ),
        (
            "use std.grid { Gridded }\nuse std.topdown { Gridded }\nactor Rock: Gridded 16x16 {\n  hp: u8 = 1\n}\n",
            3,
        ),
    ] {
        let d = diags(src);
        assert!(
            d.iter()
                .any(|d| d.starts_with(&format!("D-AMBIGUOUS-NAME :{line}"))),
            "{d:?}\n{src}"
        );
    }
}

/// Sound: one module's name brought by two `use` lines is one name, and
/// stays the module's type.
#[test]
fn rv52_one_modules_type_imported_twice_is_still_its_type() {
    let d = diags("use std.grid { Cell }\nuse std.grid { Cell }\nvar c: Cell = 3\n");
    assert!(
        d.iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH :3") && d.contains("grid.Cell")),
        "{d:?}"
    );
}

/// F6 (shadow mode only): the elaborator gives a defect for a bare
/// imported std record's construction (a known gap, core_elab_corpus.rs ▸
/// KNOWN), and the judge's D-LITERAL-RANGE today's checker gives there is
/// then dropped, so the program reads clean.
#[test]
fn rv52_an_imported_records_literal_range_survives_shadow_mode() {
    for src in [
        "use std.grid { Cell }\nvar c: Cell = Cell(x: 1, y: 300)\n",
        "use std.sound { Tone }\nvar t: Tone = Tone(length: 300)\n",
    ] {
        let d = diags(src);
        assert!(
            d.iter().any(|d| d.starts_with("D-LITERAL-RANGE :2")),
            "{d:?}\n{src}"
        );
    }
}

// ---- every embedded module merges --------------------------------------------

/// Each embedded module, used alone, merges with no elaborator diagnostic
/// (a diagnostic inside a module is a defect naming the module). grid's
/// protocol walks are a known gap (core_elab_corpus.rs ▸ KNOWN), and so is
/// bigsprite's `tile_at` through a bare `map` parameter in a module with no
/// tileset (05-kernel-rogue.md Revision 1650).
#[test]
fn rv52_each_embedded_module_merges_without_a_diagnostic_defect() {
    for m in ldh_std::Module::ALL {
        let src = format!("use {}\n", m.path());
        let p = probe(&src);
        assert!(p.diags.is_empty(), "{}: {:?}", m.path(), p.diags);
        for d in &p.defects {
            assert!(
                d.contains("not yet elaborated: the name Pushable")
                    || d.contains("not yet elaborated: the name Blocking")
                    || (m == ldh_std::Module::Bigsprite
                        && (d.contains("not yet elaborated: the result of tile_at")
                            || d.contains("no type for parameter tile of settile"))),
                "{}: {d}",
                m.path()
            );
            assert!(!d.contains(": D-"), "{}: {d}", m.path());
        }
    }
}
