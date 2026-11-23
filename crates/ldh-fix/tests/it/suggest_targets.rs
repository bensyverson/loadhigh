//! The suggestions of the diagnostics audit ▸ Part 1 §12, Targets,
//! editions and asm, and of ruling 1's nearest names (rulings ▸
//! Hundred-twenty-first round 1: correcting a name to its one nearest
//! match is a suggestion, never a default fix) for a target, a voice and a
//! raster's target: each is left by plain `ldh fix`, applied by `--all`,
//! and the game then checks without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

#[test]
fn a_misspelled_target_takes_its_nearest() {
    assert_eq!(
        suggested(
            Code::UnknownTarget,
            "game G { target: dgm, edition: 1 }\nscene Main { wait 1 }\n"
        ),
        "game G { target: dmg, edition: 1 }\nscene Main { wait 1 }\n"
    );
}

#[test]
fn a_target_near_none_takes_no_edit() {
    let src = "game G { target: snes, edition: 1 }\nscene Main { wait 1 }\n";
    assert_eq!(suggestions_of(Code::UnknownTarget, src), 0);
}

#[test]
fn an_edition_not_built_takes_the_one_that_is() {
    assert_eq!(
        suggested(
            Code::UnknownEdition,
            "game G { target: dmg, edition: 2 }\nscene Main { wait 1 }\n"
        ),
        "game G { target: dmg, edition: 1 }\nscene Main { wait 1 }\n"
    );
}

#[test]
fn an_edition_in_kibibytes_takes_the_one_built() {
    assert_eq!(
        suggested(
            Code::UnknownEdition,
            "game G { target: dmg, edition: 1k }\nscene Main { wait 1 }\n"
        ),
        "game G { target: dmg, edition: 1 }\nscene Main { wait 1 }\n"
    );
}

fn stage(voices: &str) -> String {
    format!("scene Stage {{\n  voices {voices}\n  wait 1\n}}\nstart Stage\n")
}

#[test]
fn a_misspelled_voice_takes_its_nearest() {
    assert_eq!(
        suggested(Code::VoiceUnknown, &stage("pulse1, wav")),
        stage("pulse1, wave")
    );
}

#[test]
fn a_voice_with_two_nearest_takes_no_edit() {
    // pulse1 and pulse2 are both one edit from pulse3.
    assert_eq!(suggestions_of(Code::VoiceUnknown, &stage("pulse3")), 0);
}

fn road(target: &str) -> String {
    format!("raster road {target} {{\n  lines 0..144: 0\n}}\nscene Main {{ wait 1 }}\n")
}

#[test]
fn a_misspelled_raster_target_takes_its_nearest() {
    assert_eq!(
        suggested(Code::RasterTarget, &road("scroll.xx")),
        road("scroll.x")
    );
}

#[test]
fn a_raster_target_with_two_nearest_takes_no_edit() {
    // scroll.x and scroll.y are both one edit from scroll.z.
    assert_eq!(suggestions_of(Code::RasterTarget, &road("scroll.z")), 0);
}
