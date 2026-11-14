//! Review rv51's probes of b39078a and b2f4b9d: event payload relay
//! classes, the self-building relay, untyped payloads, a second manifest.
//! Each probe asserts what 04:30, part 12 Revisions 14 to 18 or the rulings
//! `--features ldh-check/core-typing` `ldh_check::check` carries the
//! elaborator's diagnostics too, so `check_all` is no oracle for today's
//! checker there; the elaborator dedups identical diagnostics
//! (`Elab::report`), so counts here are of distinct ones.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).
// file-length: exempt (one review's probes, each red one a finding's reproduction)

use super::core_elab_stmts::probe;

// ---- F1: a relay through a local or an `if` is no relay ------------------------

// ---- F2: a self-relay through a local, with no other emit, is silent ---------

// ---- F3: the self-building relay through a local -----------------------------

// ---- F4: a class's type chosen by hash order ---------------------------------

// ---- F5: an untyped event's binder through a local ---------------------------

// ---- guards, green -----------------------------------------------------------

// ---- random relay graphs -------------------------------------------------------

// ---- F7: an early literal into a class is refused at itself --------------------

// ---- F8: a self-building value's provisional type cascades -------------------

/// A doc comment and a title that say "game" do not move the second
/// manifest's report off its keyword.
#[test]
fn rv51_a_second_manifest_with_game_in_its_text() {
    let src = "game A { edition: 1 }\n// the game\ngame B { title: \"game\", edition: 1 }\nscene S {\n  wait 1\n}\nstart S";
    let p = probe(src);
    assert!(
        p.diags.len() == 1 && p.diags[0].starts_with("D-MEMBER-TWICE [game]"),
        "{:?}",
        p.diags
    );
}

// ---- random relay graphs through locals and ifs (leaf qxjUwv) ---------------
