//! `ldh play`'s window: a thin adapter over [`minifb`]. It owns what a
//! player cannot hold without a host (the window, the wall clock, the
//! keyboard) and no decision: the loop, key map, pacing and pixels are
//! ldh-player's, and the setup is [`crate::live`]'s. Nothing here can be
//! run headless, so nothing here is unit-tested; the live run is the check.

use std::path::Path;
use std::time::{Duration, Instant};

use ldh_help::{ErrorCode, ExitCode};
use ldh_interp::{Framebuffer, RunError};
use ldh_player::{KEY_MAP, Live, SCREEN_HEIGHT, SCREEN_WIDTH, argb};
use minifb::{Scale, ScaleMode, Window, WindowOptions};

use crate::Output;
use crate::args::LiveArgs;
use crate::error::CliError;
use crate::{game, live};

/// Screen pixels to a Game Boy pixel when `--scale` is not given.
pub const DEFAULT_SCALE: u32 = 4;

/// How often the `--fps` title is rewritten.
const FPS_WINDOW: Duration = Duration::from_secs(1);

/// How long a stopped game's window sleeps between redraws.
const HELD: Duration = Duration::from_millis(16);

/// `ldh play`: the game in a window until it closes or the game stops.
pub fn play_verb(a: &LiveArgs) -> Result<Output, CliError> {
    let scale = a.scale.unwrap_or(DEFAULT_SCALE) as usize;
    let name = game_name(a.path.as_deref().unwrap_or("."));
    let fps = a.fps;
    live::open(&crate::build::gbcli(), a, |live| {
        let mut window = open_window(&name, scale)?;
        let end = run(live, &mut window, &name, scale, fps);
        Ok(match end {
            None => Output {
                stdout: String::new(),
                // The window plays no sound yet; a song the player could
                // not play, or stopped, is told here rather than silently.
                stderr: live
                    .music_error()
                    .map_or_else(String::new, |e| format!("ldh: {e}\n")),
                exit: ExitCode::Success,
            },
            Some(RunError::Debug { tick, check }) => Output {
                stdout: String::new(),
                stderr: format!("ldh: the game stopped at tick {tick}: {check}\n"),
                exit: ExitCode::No,
            },
            Some(e) => {
                let e = game::run_error(&e);
                Output {
                    stdout: String::new(),
                    stderr: e.text(),
                    exit: e.exit_code(),
                }
            }
        })
    })
}

/// The window's name: the game's folder or file, without its `.ldh`.
fn game_name(path: &str) -> String {
    let p = Path::new(path);
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_owned());
    p.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("game")
        .to_owned()
}

fn open_window(name: &str, scale: usize) -> Result<Window, CliError> {
    Window::new(
        &format!("ldh play: {name}"),
        SCREEN_WIDTH * scale,
        SCREEN_HEIGHT * scale,
        WindowOptions {
            // The buffer is already `scale` times the screen: the window
            // shows it one to one and the pixels stay square.
            scale: Scale::X1,
            scale_mode: ScaleMode::Stretch,
            resize: false,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| {
        CliError::new(
            ErrorCode::IoFailed,
            format!("could not open a window: {e}"),
            "ldh play needs a desktop session; ldh run --shot FILE draws a frame without one",
        )
    })
}

/// The minifb key for ldh-player's.
fn key_of(k: ldh_player::Key) -> minifb::Key {
    use ldh_player::Key;
    match k {
        Key::Left => minifb::Key::Left,
        Key::Right => minifb::Key::Right,
        Key::Up => minifb::Key::Up,
        Key::Down => minifb::Key::Down,
        Key::X => minifb::Key::X,
        Key::Z => minifb::Key::Z,
        Key::Enter => minifb::Key::Enter,
        Key::Backspace => minifb::Key::Backspace,
    }
}

/// What `--fps` measures over one [`FPS_WINDOW`].
struct Rate {
    since: Instant,
    ticks: u32,
    /// The slowest tick of the window, in time per tick.
    worst: Duration,
}

impl Rate {
    fn new() -> Self {
        Rate {
            since: Instant::now(),
            ticks: 0,
            worst: Duration::ZERO,
        }
    }

    /// Notes `ticks` ticks that took `took` between them; when a window of
    /// time has passed, the title's text and a fresh window.
    fn note(&mut self, ticks: u32, took: Duration) -> Option<String> {
        if ticks > 0 {
            self.ticks += ticks;
            self.worst = self.worst.max(took / ticks);
        }
        let span = self.since.elapsed();
        if span < FPS_WINDOW {
            return None;
        }
        let rate = f64::from(self.ticks) / span.as_secs_f64();
        let text = format!(
            "{rate:.1} ticks/s, slowest tick {:.1} ms",
            self.worst.as_secs_f64() * 1000.0
        );
        *self = Rate::new();
        Some(text)
    }
}

/// The loop: keys and time to the player, its frames to the window. Ends
/// `None` when the window closes (or Escape), `Some` when the game stops,
/// after the window closes with its last frame held.
fn run(
    live: &mut Live<'_>,
    window: &mut Window,
    name: &str,
    scale: usize,
    fps: bool,
) -> Option<RunError> {
    let (w, h) = (SCREEN_WIDTH * scale, SCREEN_HEIGHT * scale);
    let mut pixels = vec![0x00FF_FFFF_u32; w * h];
    let mut rate = Rate::new();
    let mut last = Instant::now();
    let mut stopped = None;
    while window.is_open() && !window.is_key_down(minifb::Key::Escape) {
        if stopped.is_none() {
            for (key, _) in KEY_MAP {
                live.key(key, window.is_key_down(key_of(key)));
            }
            let now = Instant::now();
            let before = live.ticks();
            let result = live.update(now - last);
            last = now;
            match result {
                Ok(Some(frame)) => {
                    show(&frame, scale, &mut pixels);
                    if fps {
                        let took = now.elapsed();
                        if let Some(text) = rate.note(live.ticks() - before, took) {
                            window.set_title(&format!("ldh play: {name} ({text})"));
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    window.set_title(&format!("ldh play: {name} (stopped: {e})"));
                    stopped = Some(e);
                }
            }
        }
        // Every pass presents the held frame, which also pumps the
        // window's events; a frame is drawn here only once complete.
        if window.update_with_buffer(&pixels, w, h).is_err() {
            break;
        }
        let nap = if stopped.is_some() { HELD } else { live.wait() };
        std::thread::sleep(nap);
    }
    stopped
}

fn show(frame: &Framebuffer, scale: usize, pixels: &mut Vec<u32>) {
    *pixels = argb(frame, scale);
}
