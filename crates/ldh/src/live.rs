//! `ldh play`'s setup, as `ldh run --shot` sets a run up: the game read and
//! checked, its art converted by gbcli before the first tick, and the
//! interpreter started with the placement the art gives it. What it hands
//! the caller is the player library's [`Live`] loop, which owns no window
//! and no clock; the window is [`crate::window`]'s, a test's host is a
//! script.

use std::path::Path;

use ldh_interp::{Interp, RunOptions, STEPS_PER_TICK};
use ldh_player::{DEFAULT_SAMPLE_RATE, Live, Player};

use crate::error::CliError;
use crate::game;
use crate::shot;

pub use crate::args_interp::LiveArgs;

/// What the art's conversion errors call this verb.
const PURPOSE: &str = "ldh play";

/// Loads, checks and starts the game `args` names, converting its art with
/// the gbcli at `gbcli`, and gives `f` the running [`Live`]. The game lives
/// only as long as `f` runs, since the interpreter borrows its checked
/// program.
///
/// # Errors
/// A game that is missing, unreadable or does not check, art gbcli refuses,
/// or a game that stops at power-on, before `f` is called; then `f`'s own.
pub fn open<R>(
    gbcli: &Path,
    args: &LiveArgs,
    f: impl FnOnce(&mut Live<'_>) -> Result<R, CliError>,
) -> Result<R, CliError> {
    let path = args.path.as_deref().unwrap_or(".");
    let game = game::load(path, args.target)?;
    let checked = game::check(path, &game)?;
    // Converted before the first tick, so a gbcli that is missing or
    // refuses the art stops the verb before a window opens.
    let art = shot::art_for(gbcli, path, &checked, PURPOSE)?;
    let songs = shot::songs_for(gbcli, path, checked.runnable(), PURPOSE)?;
    let placement = shot::placement_for(path, &checked, Some(&art))?;
    let options = RunOptions {
        scene: args.scene.clone(),
        rand_seed: args.rand_seed,
        step_budget: args.step_budget.unwrap_or(STEPS_PER_TICK),
        battery: None,
        save_glyphs: checked.runnable().map(ldh_ir::sav::save_glyphs),
        arrays: false,
    };
    let mut interp = Interp::start(&checked, &options).map_err(|e| game::run_error(&e))?;
    interp.set_placement(placement);
    // The sound is rendered, effects and songs, so a host that plays it has
    // only to take `Live::pcm`; the window does not yet (a decision leaf is
    // open), and the render costs a few percent of a core.
    let mut live = Live::new(Player::new(interp, art))
        .with_audio(DEFAULT_SAMPLE_RATE)
        .with_songs(&songs);
    f(&mut live)
}
