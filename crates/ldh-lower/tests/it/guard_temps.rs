//! A `guard let` keeps its binder's temporaries for the rest of its block
//! and no others: what its `else` or its value held is free again.

use crate::support::lower_text;

/// A scene of `guards` guards, each `else` holding sixteen bytes of locals:
/// past 255 bytes of temporaries if they are kept.
fn guards(value: &str, guards: usize) -> String {
    let body: String = (0..guards)
        .map(|i| {
            let lets: String = (0..8).map(|j| format!("let a{i}_{j}: u16 = w\n")).collect();
            let sum: Vec<String> = (0..8).map(|j| format!("a{i}_{j}")).collect();
            format!(
                "guard let g{i} = {value} else {{\n{lets}w = {}\nreturn }}\n",
                sum.join(" +% ")
            )
        })
        .collect();
    format!(
        r"game GuardTemps {{ target: dmg, edition: 1 }}
var w: u16 = 5
actor T 8x8 {{ loop {{ yield }} }}
actor One 8x8 {{ loop {{ yield }} }}
pool ts: T[2]
scene S {{
{body}loop {{ yield }}
}}
start S
"
    )
}

#[track_caller]
fn lowers(text: &str) {
    if let Err(e) = lower_text("guard_temps", text) {
        panic!("refused: {e}");
    }
}

#[test]
fn a_reference_guards_else_locals_are_free_past_it() {
    lowers(&guards("ts.first", 18));
}

#[test]
fn a_spawn_guard_binds_no_temporary_to_keep() {
    lowers(&guards("spawn One()", 18));
}
