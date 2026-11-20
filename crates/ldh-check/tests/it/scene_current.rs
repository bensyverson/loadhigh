//! D-SCENE-NOT-CURRENT (03 ▸ Naming a scene's field; rulings ▸ Sixth round
//! 2; checker gap audit unit 6, leaf `6rUrBq`): an actor that names a
//! scene's field from outside (`Level.won`, `Level.map`) must only ever be
//! live in that scene; a map legend's spawns, an actor's spawns and the
//! spawns of the procs and tasks a scene calls count. Callables and
//! scenes (rulings ▸ Forty-eighth round 6): round48_scene_fields.rs.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn refused(at: &str, actor: &str, scene: &str, field: &str, owner: &str) -> String {
    format!(
        "{at} D-SCENE-NOT-CURRENT: {actor} can be spawned in {scene}, where {field} does not exist | move the field to a program-wide var, or read it only from {owner}'s own code"
    )
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// Scene Level with a field `won`, and an empty scene Bonus.
const LEVEL: &str = "scene Level {
  won: bool = false
  spawn Coin(pos: (8, 8))
}
";

#[test]
fn the_audit_probe_a_write_from_an_actor_also_spawned_in_bonus_is_refused() {
    let src = format!(
        "actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n  }}\n}}\n{LEVEL}scene Bonus {{\n  spawn Coin(pos: (8, 8))\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![refused("3:5", "Coin", "Bonus", "Level.won", "Level")]
    );
}

#[test]
fn a_read_from_an_actor_a_map_legend_spawns_in_bonus_is_refused() {
    let src = format!(
        "tiles ts (empty)\nactor Coin 8x8 {{\n  every frame {{\n    if Level.won {{ kill self }}\n  }}\n}}\nmap bonus cell 8 legend {{ '.': empty, 'c': empty spawn Coin }} \"\"\"c.\"\"\"\n{LEVEL}scene Bonus {{\n  map bonus\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![refused("4:8", "Coin", "Bonus", "Level.won", "Level")]
    );
}

#[test]
fn a_spawn_in_a_proc_bonus_calls_counts() {
    let src = format!(
        "actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n  }}\n}}\nproc drop_coin() {{\n  spawn Coin(pos: (8, 8))\n}}\n{LEVEL}scene Bonus {{\n  drop_coin()\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![refused("3:5", "Coin", "Bonus", "Level.won", "Level")]
    );
}

#[test]
fn a_spawn_by_an_actor_bonus_spawns_counts() {
    let src = format!(
        "actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n  }}\n}}\nactor Chest 8x8 {{\n  spawn Coin(pos: (8, 8))\n}}\n{LEVEL}scene Bonus {{\n  spawn Chest(pos: (8, 8))\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![refused("3:5", "Coin", "Bonus", "Level.won", "Level")]
    );
}

#[test]
fn a_scenes_map_named_from_outside_is_a_field_too() {
    let src = format!(
        "tiles ts (empty)\nmap lvl cell 8 legend {{ '.': empty }} \"\"\".\"\"\"\nactor Coin 8x8 {{\n  every frame {{\n    let p = props_at(Level.map, 0, 0)\n  }}\n}}\n{LEVEL}scene Bonus {{\n  spawn Coin(pos: (8, 8))\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![refused("5:22", "Coin", "Bonus", "Level.map", "Level")]
    );
}

#[test]
fn each_actor_and_field_is_reported_once_naming_the_first_other_scene() {
    let src = format!(
        "actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n    if Level.won {{ kill self }}\n  }}\n}}\n{LEVEL}scene Bonus {{\n  spawn Coin(pos: (8, 8))\n}}\nscene Extra {{\n  spawn Coin(pos: (8, 8))\n}}\n"
    );
    assert_eq!(
        all(&src),
        // Once per actor and field since the Forty-seventh round 5 (leaf
        // `UdWh4z`); it was at each use.
        vec![
            refused("3:5", "Coin", "Bonus", "Level.won", "Level").replace(
                "does not exist |",
                "does not exist; and 1 more place in actor Coin |"
            )
        ]
    );
}

#[test]
fn pin_an_actor_live_only_in_the_scene_may_name_its_fields() {
    clean(&format!(
        "actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n    if Level.won {{ kill self }}\n  }}\n}}\n{LEVEL}scene Bonus {{\n  wait 1\n}}\n"
    ));
}

#[test]
fn pin_an_actor_spawned_nowhere_is_not_judged() {
    clean(
        "actor Coin 8x8 {\n  every frame {\n    Level.won = true\n  }\n}\nscene Level {\n  won: bool = false\n  wait 1\n}\n",
    );
}

#[test]
fn pin_an_actor_in_two_scenes_may_name_vars_and_its_own_fields() {
    clean(&format!(
        "var score: u8 = 0\nactor Coin 8x8 {{\n  got: bool = false\n  every frame {{\n    score = 1\n    got = true\n  }}\n}}\n{LEVEL}scene Bonus {{\n  spawn Coin(pos: (8, 8))\n}}\n"
    ));
}

#[test]
fn procs_an_actor_calls_and_scenes_naming_another_scenes_field_are_judged() {
    // This pinned both as not judged until rulings ▸ Forty-eighth round 6
    // (question 222): a callable names what its body names, so the actor
    // is judged at its call, and a scene naming another scene's field is
    // refused outright. Tests stay free (round48_scene_fields.rs).
    let src = format!(
        "actor Coin 8x8 {{\n  every frame {{\n    win()\n  }}\n}}\nproc win() {{\n  Level.won = true\n}}\n{LEVEL}scene Bonus {{\n  spawn Coin(pos: (8, 8))\n  if Level.won {{ wait 1 }}\n}}\n"
    );
    assert_eq!(
        all(&src),
        vec![
            refused("3:5", "Coin", "Bonus", "Level.won", "Level"),
            "15:6 D-SCENE-NOT-CURRENT: Bonus names Level.won, which exists only while Level is current | move the field to a program-wide var, or read it only from Level's own code".to_owned(),
        ]
    );
}

/// The fastest of three checks of `src`.
fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_scenes_and_actors_naming_scene_fields_are_linear() {
    // Scene k spawns actor Ak, which names scene k's field and is also
    // spawned by scene k + 1: every actor is refused once, and the scene
    // pass reads each scene's holdings once.
    let mk = |n: usize| {
        let mut s = String::new();
        for k in 0..n {
            s.push_str(&format!(
                "actor A{k} 8x8 {{\n  every frame {{\n    S{k}.f = true\n  }}\n}}\nscene S{k} {{\n  f: bool = false\n  spawn A{k}(pos: (8, 8))\n"
            ));
            if k > 0 {
                s.push_str(&format!("  spawn A{}(pos: (8, 8))\n", k - 1));
            }
            s.push_str("}\n");
        }
        s
    };
    let (small, large) = (mk(100), mk(400));
    assert_eq!(all(&small).len(), 99);
    let (a, b) = (time(&small), time(&large));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
