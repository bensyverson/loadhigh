//! Review rv78's F1: a pool whose kind is an imported name that is no
//! actor kind (a std module's record or protocol, or a member of a module
//! ldh-std does not embed) is refused, and its uses are poison (part 12 ▸
//! Unknown is poison; 12 Revision 75).

/// Every diagnostic of `src`, as `CODE :line message`, and whether it has
/// a runnable typed AST.
fn verdict(src: &str) -> (Vec<String>, bool) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let ds = checked
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect();
    (ds, checked.runnable().is_some())
}

/// `decls` then a scene whose script is `body`.
fn game(decls: &str, body: &str) -> String {
    format!(
        "game T {{ target: dmg, edition: 1 }}\n{decls}scene S {{\n{body}  wait 1\n}}\nstart S\n"
    )
}

/// The line of `src` that starts with `prefix`, 1-based.
fn line_of(src: &str, prefix: &str) -> usize {
    src.lines().position(|l| l.starts_with(prefix)).unwrap() + 1
}

/// Each imported name that is no actor kind, as (`use` line, the name, a
/// field it has or would have): embedded records and protocols of every
/// std module that exports one, an enum, and an unembedded module's name.
const IMPORTED: [(&str, &str, &str); 9] = [
    ("use std.grid { Cell }", "Cell", "x"),
    ("use std.grid { Gridded }", "Gridded", "cell"),
    ("use std.racer { Rival }", "Rival", "gap"),
    ("use std.racer { Car }", "Car", "speed"),
    ("use std.shmup { Projectile }", "Projectile", "vel"),
    ("use std.sound { Env }", "Env", "level"),
    ("use std.sequencer { Step }", "Step", "note"),
    ("use std.sequencer { Scale }", "Scale", "note"),
    ("use std.blocks { Playfield }", "Playfield", "a"),
];

/// F1: every use of a pool of an imported name that is no actor kind is
/// poison, leaving the pool's declaration the program's one report.
#[test]
#[ignore = "pre-release: about 1.9 s alone; a 12-body by import matrix; the sibling rv78 tests stay warm"]
fn prerelease_every_use_of_a_pool_of_an_imported_non_kind_is_poison() {
    let bodies = [
        "  for p in ps {\n    p.F = 3\n  }\n",
        "  for p in ps {\n    let y = p.F\n  }\n",
        "  spawn X() in ps\n",
        "  spawn X(F: 1) in ps\n",
        "  spawn W() in ps\n",
        "  let n = ps.count\n",
        "  if let f = ps.first {\n    f.F = 1\n  }\n",
        "  if let f = ps[0] {\n    kill f\n  }\n",
        "  let r = ps[0]\n",
        "  ps[1]?.F = 2\n",
        "  for p in ps {\n    kill p\n  }\n",
        "  each(ps)\n",
    ];
    let mut wrong = Vec::new();
    for (using, name, field) in IMPORTED {
        let decls = format!(
            "{using}\npool ps: {name}[2]\nactor W 8x8 {{\n  hp: u8 = 0\n}}\n\
             proc each(into: pool W) {{\n  for w in into {{\n    w.hp = 1\n  }}\n}}\n"
        );
        for body in bodies {
            let body = body.replace('F', field).replace('X', name);
            let src = game(&decls, &body);
            let (ds, runs) = verdict(&src);
            let pool = line_of(&src, "pool");
            let only_decl = ds.len() == 1 && ds[0].contains(&format!(" :{pool} "));
            if runs || !only_decl {
                wrong.push(format!("{src}runnable {runs} {ds:#?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

/// F1: beside such a pool, a fault that does not depend on it keeps its
/// own report, and a pool of an actor kind that conforms to an imported
/// protocol, holding an imported record, is still clean and runs.
#[test]
fn a_pool_of_an_imported_non_kind_beside_an_own_fault_and_a_real_kind() {
    let mut wrong = Vec::new();
    for (using, name, _) in IMPORTED {
        let decls = format!("{using}\npool ps: {name}[2]\n");
        let src = game(&decls, "  for p in ps {\n    let y: u8 = true\n  }\n");
        let (ds, _) = verdict(&src);
        let own = line_of(&src, "    let y");
        let mine = ds
            .iter()
            .any(|d| d.starts_with(&format!("D-TYPE-MISMATCH :{own} ")));
        let elsewhere = ds
            .iter()
            .any(|d| !d.contains(" :3 ") && !d.contains(&format!(" :{own} ")));
        if !mine || elsewhere {
            wrong.push(format!("{src}{ds:#?}"));
        }
    }
    let control = game(
        "use std.grid { Cell, Gridded }\nactor Crate: Gridded 8x8 {\n  cell: Cell = Cell(x: 0, y: 0)\n}\n\
         pool crates: Crate[2]\nvar n: i8 = 0\n",
        "  spawn Crate(cell: Cell(x: 1, y: 2)) in crates\n  for c in crates {\n    n = c.cell.x\n  }\n",
    );
    let (ds, runs) = verdict(&control);
    if !ds.is_empty() || !runs {
        wrong.push(format!("control: {control}runnable {runs} {ds:#?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}
