//! The model against SameBoy: the register logs of three std.sound programs
//! (fixtures/apu/*.ldh, recorded on their ROMs through gbcli by
//! scripts/apu_fixtures.py) are fed to the model and its audio is held to
//! the WAV SameBoy played for the same session. The tolerances here are the
//! measured ones recorded in project/2026-12-01-apu-model.md; a figure that
//! moves is a finding, not a threshold to loosen.

use ldh_apu::Config;

use crate::oracle::*;

/// The sequencer's place in its 65,536-cycle turn at gbcli's boot handoff,
/// the one value that lines length, sweep and envelope clocks up with
/// SameBoy's (measured by scanning it against the WAVs).
const HANDOFF_PHASE: u32 = 5632;
/// The sample before which every fixture's registers are still as the
/// handoff left them (the first note is struck near sample 6,900).
const QUIET_SAMPLES: usize = 6_900;
/// A frame of the program's sound step lands at this cycle of the video
/// frame: line 144 (vblank) plus the step's own run time, the value that
/// matched best (project/2026-12-01-apu-model.md).
const SOUND_STEP_OFFSET: u32 = 65_664;
/// Line 144 of the frame holding the first logged write, in the run's cycles.
const FIRST_VBLANK: i64 = 816_124 - 28;

fn config(write_offset: u32) -> Config {
    Config {
        sample_rate: WAV_RATE,
        sequencer_phase: HANDOFF_PHASE,
        write_offset,
    }
}

fn exact(name: &str) -> (Vec<i16>, Vec<i16>) {
    let fx = load(name);
    let n = fx.wav.len() / 2;
    (render_exact(config(0), &fx.writes, n), fx.wav)
}

/// Share of 128-sample windows whose RMS error is under `fraction` of the
/// whole recording's RMS.
fn windows_within(model: &[i16], reference: &[i16], fraction: f64) -> f64 {
    let scale = distance(model, reference).reference_rms;
    let windows = model.len() / 256;
    let good = (0..windows)
        .filter(|w| {
            distance(
                &model[w * 256..(w + 1) * 256],
                &reference[w * 256..(w + 1) * 256],
            )
            .rms < fraction * scale
        })
        .count();
    good as f64 / windows as f64
}

#[test]
fn before_any_note_the_mix_is_exact_to_four_units() {
    // The plain NR50/NR51 mix, the DAC ramp and the band-limited edges.
    // SameBoy freezes a channel whose output moves by 4 or less for a
    // while, which the model does not, so "exact" means within 4.
    for name in ["pulse", "noise", "wave"] {
        let (model, wav) = exact(name);
        let d = distance(&model[..2 * QUIET_SAMPLES], &wav[..2 * QUIET_SAMPLES]);
        assert!(d.max_abs <= 4, "{name}: {d:?}");
        assert!(d.exact > 0.9, "{name}: {d:?}");
    }
}

#[test]
fn the_wave_channel_follows_sameboy_to_a_third_of_a_percent_rms() {
    let (model, wav) = exact("wave");
    let d = distance(&model, &wav);
    assert!(d.rms < 0.005 * d.reference_rms, "{d:?}");
    assert!(windows_within(&model, &wav, 0.02) > 0.95);
}

#[test]
fn the_pulse_channels_follow_sameboy_to_under_two_percent_rms() {
    // The swept pulse-one note was 10% off while the sweep clock ran with
    // the length clock; SameBoy's runs 1,792 cycles ahead of it
    // (project/2026-12-01-apu-model.md).
    let (model, wav) = exact("pulse");
    let d = distance(&model, &wav);
    assert!(d.rms < 0.02 * d.reference_rms, "{d:?}");
    assert!(windows_within(&model, &wav, 0.02) > 0.97);
}

#[test]
fn the_noise_channel_follows_sameboy_to_under_two_percent_rms() {
    // The model keeps SameBoy's free-running divider, its strike countdown
    // and its feedback latch; what is left is the NR43 write glitches it
    // does not model and a few steps at a note's end.
    let (model, wav) = exact("noise");
    let d = distance(&model, &wav);
    assert!(d.rms < 0.02 * d.reference_rms, "{d:?}");
    assert!(windows_within(&model, &wav, 0.02) > 0.95);
}

#[test]
fn a_host_with_only_frames_of_writes_stays_within_fifteen_percent_rms() {
    // What a player has: the writes of each tick landed at one cycle of the
    // frame, not where the ROM made them.
    let origin = (FIRST_VBLANK - 65_664).rem_euclid(70_224);
    for name in ["pulse", "noise", "wave"] {
        let fx = load(name);
        let n = fx.wav.len() / 2;
        let model = render_frames(config(SOUND_STEP_OFFSET), origin, &fx.writes, n);
        let d = distance(&model, &fx.wav);
        assert!(d.rms < 0.15 * d.reference_rms, "{name}: {d:?}");
    }
}

#[test]
fn the_model_is_deterministic() {
    let (a, _) = exact("pulse");
    let (b, _) = exact("pulse");
    assert_eq!(a, b);
}

/// Prints the figures project/2026-12-01-apu-model.md quotes:
/// `cargo test --release -p ldh-apu --test it -- --ignored --nocapture prerelease_report`.
#[test]
#[ignore = "pre-release: prints the doc's figures; asserts nothing"]
fn prerelease_report_figures() {
    let origin = (FIRST_VBLANK - 65_664).rem_euclid(70_224);
    for name in ["pulse", "noise", "wave"] {
        let fx = load(name);
        let n = fx.wav.len() / 2;
        let model = render_exact(config(0), &fx.writes, n);
        let quiet = distance(&model[..2 * QUIET_SAMPLES], &fx.wav[..2 * QUIET_SAMPLES]);
        let d = distance(&model, &fx.wav);
        println!(
            "{name}: quiet max {} exact {:.3} | rms {:.1} of {:.0} ({:.2}%) | windows within 0.5%/2%/10%: {:.2} {:.2} {:.2}",
            quiet.max_abs,
            quiet.exact,
            d.rms,
            d.reference_rms,
            100.0 * d.rms / d.reference_rms,
            windows_within(&model, &fx.wav, 0.005),
            windows_within(&model, &fx.wav, 0.02),
            windows_within(&model, &fx.wav, 0.10),
        );
        for offset in [65_664, 65_864, 66_664] {
            let framed = render_frames(config(offset), origin, &fx.writes, n);
            let f = distance(&framed, &fx.wav);
            println!(
                "  frames at offset {offset}: rms {:.1} ({:.1}%)",
                f.rms,
                100.0 * f.rms / f.reference_rms
            );
        }
    }
}
