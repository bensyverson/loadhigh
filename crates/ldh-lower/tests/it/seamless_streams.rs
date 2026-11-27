//! Leaf KyXAi0: W-SEAMLESS-STREAMS (04 §7 ▸ Tile data under `seamless`,
//! Revision 26; 08): a `goto X seamless` with no fade whose change
//! streams tiles shows them arriving under the old screen. Whether any
//! stream is the shared tile slots' (ldh-ir tile_slots.rs), so it is a
//! build's warning, [`ldh_lower::seamless_streams`], not `ldh check`'s.

use ldh_lower::{SeamlessStream, seamless_streams};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn tileset(name: &str, kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell 8 legend {{ '.': {name}_0 }} \"\"\"\n.\n\"\"\"\n",
        names.join(", ")
    )
}

fn streams(text: &str) -> Vec<SeamlessStream> {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", text)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    seamless_streams(&c).expect("analyzes")
}

fn two(kinds: usize, goto: &str) -> String {
    format!(
        "{GAME}{}{}scene A {{\n  map m_ta\n  wait 3\n  {goto}\n}}\n\
         scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", kinds),
        tileset("tb", kinds),
    )
}

#[test]
fn an_unfaded_change_that_streams_names_the_scene_the_tiles_and_the_ticks() {
    let s = streams(&two(200, "goto B seamless"));
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].scene, "B");
    assert_eq!(s[0].tiles, 200);
    // Seven tiles a tick when nothing else is written: ⌊(170 − 8) ÷ 21⌋.
    assert_eq!(s[0].ticks, 29);
    assert!(s[0].origin.span.start > 0);
}

#[test]
fn a_faded_change_has_nothing_to_warn_of() {
    assert!(streams(&two(200, "goto B seamless fade 4")).is_empty());
}

#[test]
fn a_change_that_streams_nothing_has_nothing_to_warn_of() {
    // Resident tilesets: nothing streams.
    assert!(streams(&two(40, "goto B seamless")).is_empty());
    // One tileset both scenes hold.
    let text = format!(
        "{GAME}{}map m_two cell 8 tiles ta legend {{ '.': ta_1 }} \"\"\"\n.\n\"\"\"\n\
         scene A {{\n  map m_ta\n  wait 3\n  goto B seamless\n}}\n\
         scene B {{\n  map m_two\n  loop {{ yield }}\n}}\nstart A\n{}",
        tileset("ta", 300),
        tileset("tx", 100),
    );
    assert!(streams(&text).is_empty());
}

#[test]
fn a_goto_in_a_proc_two_scenes_run_warns_for_the_scene_whose_tiles_differ() {
    // A and C hold `ta`, B holds `tb`: the proc's goto streams from B only.
    let text = format!(
        "{GAME}{}{}proc leave() {{\n  goto C seamless\n}}\n\
         scene A {{\n  map m_ta\n  wait 3\n  leave()\n}}\n\
         scene C {{\n  map m_ta\n  wait 3\n  goto B\n}}\n\
         scene B {{\n  map m_tb\n  wait 3\n  leave()\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
    );
    let s = streams(&text);
    assert_eq!(s.len(), 1, "one goto, one warning");
    assert_eq!((s[0].scene.as_str(), s[0].tiles), ("C", 200));
}
