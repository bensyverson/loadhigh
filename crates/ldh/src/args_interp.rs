//! The arguments of the verbs that run a game on the interpreter: `ldh
//! run`, `ldh trace` and `ldh test` (07 ▸ Verbs). One flag means one thing
//! on every verb that takes it; a flag 07 designs and this `ldh` has not
//! built (`test --std`) says so rather than reading as unknown.

use std::num::NonZeroU16;

use gbcli_protocol::WallGuardSeconds;
use ldh_help::Verb;
use ldh_target::Target;

use crate::args::UsageError;

/// `ldh run` and `ldh trace`: what to run and how.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    pub json: bool,
    pub logic_ticks: Option<u32>,
    /// Each `--keys` value, in order.
    pub keys: Vec<String>,
    pub keys_file: Option<String>,
    pub scene: Option<String>,
    pub rand_seed: Option<NonZeroU16>,
    pub step_budget: Option<u32>,
    pub wall_guard: Option<WallGuardSeconds>,
    pub allow_debug: bool,
    /// `run --trace FILE`.
    pub trace: Option<String>,
    /// `run --shot FILE`.
    pub shot: Option<String>,
    /// `run --shot-scale N`: the shot's PNG is N times the screen, nearest
    /// neighbour (1, the screen itself, when absent).
    pub shot_scale: Option<u32>,
    /// `run --state`.
    pub state: bool,
    /// `run --on`: the interpreter, or the built ROM for a `--shot` alone.
    pub on: On,
}

/// `ldh test`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    pub json: bool,
    pub only: Option<String>,
    pub step_budget: Option<u32>,
    pub wall_guard: Option<WallGuardSeconds>,
    pub on: On,
}

/// Where `ldh test` runs the tests (07 ▸ `ldh test`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum On {
    #[default]
    Interp,
    /// The built ROM, the interpreter beside it as the judge of its
    /// `expect`s while the two agree (ldh-interp companion.rs).
    Rom,
    /// Both, each test's two outcomes reported.
    Both,
}

impl On {
    /// The word `--on` takes.
    pub const fn word(self) -> &'static str {
        match self {
            On::Interp => "interp",
            On::Rom => "rom",
            On::Both => "both",
        }
    }
}

const END_OF_FLAGS: &str = "--";

fn is_flag(arg: &str) -> bool {
    arg.starts_with('-') && arg.len() > 1
}

/// The arguments after the verb, as positionals and flags with the value
/// `takes_value` says each takes.
struct Args<'s> {
    verb: Verb,
    rest: std::slice::Iter<'s, String>,
    flags_end: bool,
}

enum Arg<'s> {
    Path(&'s str),
    Flag(&'s str),
}

impl<'s> Args<'s> {
    fn new(verb: Verb, rest: &'s [String]) -> Self {
        Args {
            verb,
            rest: rest.iter(),
            flags_end: false,
        }
    }

    fn next(&mut self) -> Option<Arg<'s>> {
        loop {
            let arg = self.rest.next()?;
            if !self.flags_end && arg == END_OF_FLAGS {
                self.flags_end = true;
                continue;
            }
            return Some(if self.flags_end || !is_flag(arg) {
                Arg::Path(arg)
            } else {
                Arg::Flag(arg)
            });
        }
    }

    fn value(&mut self, flag: &str) -> Result<&'s str, UsageError> {
        self.rest
            .next()
            .map(String::as_str)
            .ok_or_else(|| UsageError::MissingValue {
                verb: self.verb,
                flag: flag.to_owned(),
            })
    }

    fn path(&self, slot: &mut Option<String>, arg: &str) -> Result<(), UsageError> {
        if slot.is_some() {
            return Err(UsageError::ExtraArgument {
                verb: self.verb,
                arg: arg.to_owned(),
            });
        }
        *slot = Some(arg.to_owned());
        Ok(())
    }

    fn unknown(&self, flag: &str) -> UsageError {
        UsageError::UnknownFlag {
            verb: self.verb,
            flag: flag.to_owned(),
        }
    }

    fn not_built(&self, flag: &str) -> UsageError {
        UsageError::FlagNotBuilt {
            verb: self.verb,
            flag: flag.to_owned(),
        }
    }
}

fn bad(flag: &str, message: String) -> UsageError {
    UsageError::BadValue {
        flag: flag.to_owned(),
        message,
    }
}

fn target(value: &str) -> Result<Target, UsageError> {
    value.parse().map_err(|_| UsageError::UnknownTarget {
        given: value.to_owned(),
    })
}

fn logic_ticks(value: &str) -> Result<u32, UsageError> {
    value.parse().map_err(|_| {
        bad(
            "--logic-ticks",
            format!("--logic-ticks takes a count of ticks, not `{value}`"),
        )
    })
}

/// `--rand-seed N`: 1 to 65535. 0 is refused as a source `seed 0` is, since
/// the xorshift keeps a zero state at 0 (rulings ▸ Seventy-third round 17).
fn rand_seed(value: &str) -> Result<NonZeroU16, UsageError> {
    match value.parse::<u16>() {
        Ok(0) => Err(bad(
            "--rand-seed",
            "--rand-seed 0 never changes: the default stream at state 0 stays at 0".into(),
        )),
        Ok(n) => Ok(NonZeroU16::new(n).expect("not 0")),
        Err(_) => Err(bad(
            "--rand-seed",
            format!("--rand-seed takes 1 to 65535, not `{value}`"),
        )),
    }
}

fn shot_scale(value: &str) -> Result<u32, UsageError> {
    match value.parse::<u32>() {
        Ok(n) if (1..=8).contains(&n) => Ok(n),
        _ => Err(bad(
            "--shot-scale",
            format!("--shot-scale takes 1 to 8, not `{value}`"),
        )),
    }
}

fn step_budget(value: &str) -> Result<u32, UsageError> {
    match value.parse::<u32>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(bad(
            "--step-budget",
            format!("--step-budget takes a count of steps from 1, not `{value}`"),
        )),
    }
}

fn wall_guard(value: &str) -> Result<WallGuardSeconds, UsageError> {
    value.parse().map_err(|e| bad("--wall-guard", e))
}

/// `ldh run …` (`verb` Run) or `ldh trace …` (Trace).
pub fn play(verb: Verb, rest: &[String]) -> Result<PlayArgs, UsageError> {
    let mut out = PlayArgs::default();
    let mut args = Args::new(verb, rest);
    let run = verb == Verb::Run;
    while let Some(arg) = args.next() {
        let flag = match arg {
            Arg::Path(p) => {
                args.path(&mut out.path, p)?;
                continue;
            }
            Arg::Flag(f) => f,
        };
        match flag {
            "--json" => out.json = true,
            "--allow-debug" => out.allow_debug = true,
            "--state" if run => out.state = true,
            "--target" => out.target = Some(target(args.value(flag)?)?),
            "--logic-ticks" => out.logic_ticks = Some(logic_ticks(args.value(flag)?)?),
            "--keys" => out.keys.push(args.value(flag)?.to_owned()),
            "--keys-file" => out.keys_file = Some(args.value(flag)?.to_owned()),
            "--scene" => out.scene = Some(args.value(flag)?.to_owned()),
            "--rand-seed" => out.rand_seed = Some(rand_seed(args.value(flag)?)?),
            "--step-budget" => out.step_budget = Some(step_budget(args.value(flag)?)?),
            "--wall-guard" => out.wall_guard = Some(wall_guard(args.value(flag)?)?),
            "--trace" if run => out.trace = Some(args.value(flag)?.to_owned()),
            "--shot" if run => out.shot = Some(args.value(flag)?.to_owned()),
            "--shot-scale" if run => out.shot_scale = Some(shot_scale(args.value(flag)?)?),
            "--on" if run => out.on = on_for_run(args.value(flag)?)?,
            _ if verb.flags_not_built().contains(&flag) => return Err(args.not_built(flag)),
            _ => return Err(args.unknown(flag)),
        }
    }
    if out.shot_scale.is_some() && out.shot.is_none() {
        return Err(bad(
            "--shot-scale",
            "--shot-scale scales a shot, so it needs --shot FILE".into(),
        ));
    }
    if out.on == On::Rom {
        rom_run_flags(&out)?;
    }
    if verb == Verb::Trace && out.logic_ticks.is_none() {
        return Err(UsageError::NeedsLogicTicks {
            path: out.path.unwrap_or_else(|| ".".into()),
        });
    }
    Ok(out)
}

/// `ldh run --on VALUE`: the interpreter or the ROM; `both` is `ldh
/// test`'s, since a run prints one machine's outcome.
fn on_for_run(value: &str) -> Result<On, UsageError> {
    match value {
        "interp" => Ok(On::Interp),
        "rom" => Ok(On::Rom),
        other => Err(bad(
            "--on",
            format!("--on takes interp or rom for ldh run, not `{other}` (both is ldh test's)"),
        )),
    }
}

/// What `ldh run --on rom` cannot do: its one output is the screenshot, and
/// the flags that read the interpreter's state or steps mean nothing to a
/// ROM (07 Revision 1870).
fn rom_run_flags(a: &PlayArgs) -> Result<(), UsageError> {
    if a.shot.is_none() {
        return Err(bad(
            "--on",
            "--on rom needs --shot FILE: the ROM run's one output is a screenshot".into(),
        ));
    }
    let given = [
        ("--trace", a.trace.is_some()),
        ("--state", a.state),
        ("--scene", a.scene.is_some()),
        ("--rand-seed", a.rand_seed.is_some()),
        ("--allow-debug", a.allow_debug),
        ("--step-budget", a.step_budget.is_some()),
    ];
    match given.iter().find(|(_, set)| *set) {
        Some((flag, _)) => Err(bad(
            flag,
            format!("{flag} reads the interpreter, so --on rom does not take it"),
        )),
        None => Ok(()),
    }
}

/// `ldh test …`.
pub fn test(rest: &[String]) -> Result<TestArgs, UsageError> {
    let mut out = TestArgs::default();
    let mut args = Args::new(Verb::Test, rest);
    while let Some(arg) = args.next() {
        let flag = match arg {
            Arg::Path(p) => {
                args.path(&mut out.path, p)?;
                continue;
            }
            Arg::Flag(f) => f,
        };
        match flag {
            "--json" => out.json = true,
            "--target" => out.target = Some(target(args.value(flag)?)?),
            "--only" => out.only = Some(args.value(flag)?.to_owned()),
            "--step-budget" => out.step_budget = Some(step_budget(args.value(flag)?)?),
            "--wall-guard" => out.wall_guard = Some(wall_guard(args.value(flag)?)?),
            "--on" => match args.value(flag)? {
                "interp" => out.on = On::Interp,
                "rom" => out.on = On::Rom,
                "both" => out.on = On::Both,
                other => {
                    return Err(bad(
                        "--on",
                        format!("--on takes interp, rom or both, not `{other}`"),
                    ));
                }
            },
            _ if Verb::Test.flags_not_built().contains(&flag) => {
                return Err(args.not_built(flag));
            }
            _ => return Err(args.unknown(flag)),
        }
    }
    Ok(out)
}

/// `ldh play`: what to play and how to show it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveArgs {
    pub path: Option<String>,
    pub target: Option<Target>,
    /// Screen pixels to a Game Boy pixel (the verb's default when absent).
    pub scale: Option<u32>,
    /// Show the tick rate and the slowest recent tick in the title.
    pub fps: bool,
    pub scene: Option<String>,
    pub rand_seed: Option<NonZeroU16>,
    pub step_budget: Option<u32>,
}

fn window_scale(value: &str) -> Result<u32, UsageError> {
    match value.parse::<u32>() {
        Ok(n) if (1..=8).contains(&n) => Ok(n),
        _ => Err(bad(
            "--scale",
            format!("--scale takes 1 to 8, not `{value}`"),
        )),
    }
}

/// `ldh play …`.
pub fn live(rest: &[String]) -> Result<LiveArgs, UsageError> {
    let mut out = LiveArgs::default();
    let mut args = Args::new(Verb::Play, rest);
    while let Some(arg) = args.next() {
        let flag = match arg {
            Arg::Path(p) => {
                args.path(&mut out.path, p)?;
                continue;
            }
            Arg::Flag(f) => f,
        };
        match flag {
            "--fps" => out.fps = true,
            "--target" => out.target = Some(target(args.value(flag)?)?),
            "--scale" => out.scale = Some(window_scale(args.value(flag)?)?),
            "--scene" => out.scene = Some(args.value(flag)?.to_owned()),
            "--rand-seed" => out.rand_seed = Some(rand_seed(args.value(flag)?)?),
            "--step-budget" => out.step_budget = Some(step_budget(args.value(flag)?)?),
            _ => return Err(args.unknown(flag)),
        }
    }
    Ok(out)
}
