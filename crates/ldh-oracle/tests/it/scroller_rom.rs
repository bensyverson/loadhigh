//! Leaf s0NPO7, the last of R7's acceptance: spike S4's scroller
//! (examples/scroller/scroller.ldh), lowered and emitted, builds through gbcli,
//! and the built ROM agrees with the interpreter at every tick boundary
//! under the key scripts of its own tests X1 to X7. A test's `hold … until`
//! and `expect within` wait on the game's state, so each script is played
//! on the interpreter first, statement by statement as ldh-interp's
//! harness plays it (a `hold … until` ticks at least once and tests after
//! each tick, an `expect within` tests first, a `set` or a statement of
//! the body writes between ticks), and recorded as the held set at each
//! tick and the writes as pokes: the input both sides then run. The
//! tests' `expect`s are not judged here (`ldh test` judges them on the
//! interpreter); the compare reads every traced field instead.

use std::collections::BTreeSet;

use ldh_interp::{Interp, RunOptions};
use ldh_ir::{Button, Input, KeyChange, Poke, PokeGroup, RawValue, TraceRecord};

use crate::rv114_probes::must_agree;
use crate::support::repo;

fn scroller() -> String {
    std::fs::read_to_string(repo().join("examples/scroller/scroller.ldh"))
        .expect("examples/scroller/scroller.ldh")
}

/// A px or fx value in raw 256ths.
fn px(v: f64) -> RawValue {
    (v * 256.0).round() as RawValue
}

/// The state a test's conditions read.
struct State<'r>(&'r TraceRecord);

impl State<'_> {
    fn of(&self, kind: &str) -> impl Iterator<Item = &ldh_ir::ActorRecord> {
        self.0.actors.iter().filter(move |a| a.kind == kind)
    }
    fn hero(&self, field: &str) -> RawValue {
        self.of("Hero")
            .next()
            .map_or(RawValue::MIN, |h| h.fields[field])
    }
    fn var(&self, name: &str) -> RawValue {
        self.0.vars[name]
    }
    fn camera_x(&self) -> RawValue {
        self.0.camera.x
    }
    /// `any(walkers, it.pos.x > Hero.pos.x && it.pos.x <= Hero.pos.x + d)`.
    fn walker_ahead_within(&self, d: f64) -> bool {
        let x = self.hero("pos.x");
        self.of("Walker")
            .any(|w| w.fields["pos.x"] > x && w.fields["pos.x"] <= x + px(d))
    }
}

/// A test's statements played on the interpreter and recorded as an input.
struct Script {
    interp: Interp<'static>,
    held: BTreeSet<Button>,
    keys: Vec<KeyChange>,
    pokes: Vec<PokeGroup>,
    pending: Vec<Poke>,
}

impl Script {
    fn new() -> Self {
        // Leaked so the interpreter can borrow it for the script's life;
        // a test process plays a handful.
        let source: &'static str = Box::leak(scroller().into_boxed_str());
        let parses: &'static [ldh_syntax::Parse] =
            Box::leak(vec![ldh_syntax::check("scroller.ldh", source)].into_boxed_slice());
        let checked = Box::leak(Box::new(ldh_check::check(parses)));
        let interp = Interp::start(checked, &RunOptions::default()).expect("power-on");
        Script {
            interp,
            held: BTreeSet::new(),
            keys: Vec::new(),
            pokes: Vec::new(),
            pending: Vec::new(),
        }
    }

    fn tick(&mut self) {
        let t = self.interp.ticks();
        let held: Vec<Button> = self.held.iter().copied().collect();
        let last = self.keys.last().map_or(&[][..], |k| &k.held[..]);
        if last != held.as_slice() {
            self.keys.push(KeyChange {
                tick: t,
                held: held.clone(),
            });
        }
        if !self.pending.is_empty() {
            let pokes = std::mem::take(&mut self.pending);
            for p in &pokes {
                self.interp.poke(p).expect("a poke");
            }
            self.pokes.push(PokeGroup { tick: t, pokes });
        }
        self.interp.tick(&held).expect("a tick");
    }

    fn ticks(&mut self, n: u32) -> &mut Self {
        for _ in 0..n {
            self.tick();
        }
        self
    }

    fn holds(&self, cond: &dyn Fn(&State<'_>) -> bool) -> bool {
        cond(&State(&self.interp.record()))
    }

    /// `hold b for n`.
    fn hold_for(&mut self, b: Button, n: u32) -> &mut Self {
        self.held.insert(b);
        self.ticks(n);
        self.held.remove(&b);
        self
    }

    /// `hold b until cond within n`: b stays held until a `release`.
    fn hold_until(&mut self, b: Button, n: u32, cond: &dyn Fn(&State<'_>) -> bool) -> &mut Self {
        self.held.insert(b);
        for _ in 0..n {
            self.tick();
            if self.holds(cond) {
                return self;
            }
        }
        panic!(
            "hold {b:?} until: still false after {n} ticks, at tick {}",
            self.interp.ticks()
        );
    }

    /// `expect within n: cond`.
    fn within(&mut self, n: u32, cond: &dyn Fn(&State<'_>) -> bool) -> &mut Self {
        for _ in 0..=n {
            if self.holds(cond) {
                return self;
            }
            self.tick();
        }
        panic!(
            "expect within {n}: still false at tick {}",
            self.interp.ticks()
        );
    }

    fn release(&mut self, b: Button) -> &mut Self {
        self.held.remove(&b);
        self
    }

    /// `set` or a body statement's write: a poke before the next tick,
    /// applied to the interpreter here too, so the conditions that follow
    /// read it.
    fn set(&mut self, path: &str, raw: RawValue) -> &mut Self {
        let p = Poke {
            path: path.into(),
            raw,
        };
        self.interp.poke(&p).expect("a poke");
        self.pending.push(p);
        self
    }

    fn check(&mut self, cond: &dyn Fn(&State<'_>) -> bool, what: &str) -> &mut Self {
        assert!(
            self.holds(cond),
            "{what} is false at tick {}",
            self.interp.ticks()
        );
        self
    }

    /// The input both sides run: the ticks played, and a pending write's
    /// tick if the script ended on one.
    fn input(&mut self) -> String {
        if !self.pending.is_empty() {
            self.tick();
        }
        let input = Input {
            ticks: self.interp.ticks(),
            keys: self.keys.clone(),
            pokes: self.pokes.clone(),
        };
        serde_json::to_string(&input).expect("an input")
    }
}

const HERO: &str = "actors.Hero[0].";

fn x1() -> String {
    let mut s = Script::new();
    s.hold_for(Button::Right, 40)
        .check(&|st| st.camera_x() == 0, "camera.x == 0")
        .hold_until(Button::Right, 200, &|st| {
            st.hero("pos.x") + px(8.0) > px(96.0)
        })
        .ticks(30);
    s.input()
}

/// X2's and X7's run of level 1 at full speed, jumping each hazard.
fn run_level1() -> String {
    let mut s = Script::new();
    let hero_x = |v: f64| move |st: &State<'_>| st.hero("pos.x") >= px(v);
    s.hold_until(Button::Right, 200, &hero_x(94.75))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 400, &hero_x(417.25))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 400, &hero_x(610.0))
        .release(Button::Right)
        .within(400, &|st| {
            st.of("Walker")
                .any(|w| w.fields["dir"] < 0 && w.fields["pos.x"] <= px(640.0))
        })
        .hold_until(Button::Right, 60, &|st| st.walker_ahead_within(30.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 200, &hero_x(706.75))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 300, &|st| st.walker_ahead_within(30.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 200, &hero_x(1000.0))
        .check(&|st| st.var("lives") == 3, "lives == 3");
    s.input()
}

fn x3() -> String {
    let mut s = Script::new();
    s.ticks(2)
        .set(&format!("{HERO}pos.x"), px(80.0))
        .set(&format!("{HERO}pos.y"), px(40.0))
        .within(4, &|st| st.var("coins") >= 1)
        .hold_for(Button::Right, 220)
        .hold_for(Button::Left, 220);
    s.input()
}

fn x4() -> String {
    let mut s = Script::new();
    let hero_x_ge = |v: f64| move |st: &State<'_>| st.hero("pos.x") >= px(v);
    let hero_x_le = |v: f64| move |st: &State<'_>| st.hero("pos.x") <= px(v);
    let camera_ge = |st: &State<'_>| st.camera_x() >= px(248.0);
    let camera_0 = |st: &State<'_>| st.camera_x() == 0;
    let none_near = |st: &State<'_>| {
        st.hero("dead") == 0 && !st.of("Walker").any(|w| w.fields["pos.x"] <= px(160.0))
    };
    s.ticks(2)
        .check(
            &|st| st.of("Walker").any(|w| w.fields["pos.x"] == px(97.0)),
            "a walker at 97",
        )
        .within(100, &|st| st.of("Walker").any(|w| w.fields["dir"] < 0))
        .hold_until(Button::Right, 100, &|st| st.walker_ahead_within(38.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 100, &hero_x_ge(140.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 300, &camera_ge)
        .check(&none_near, "despawned by distance")
        .release(Button::Right)
        .hold_until(Button::Left, 300, &hero_x_le(196.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Left, 100, &|st| {
            st.of("Walker").any(|w| w.fields["pos.x"] <= px(104.0))
        });
    // `for w in walkers { if w.pos.x <= 104 { w.squashed = true } }`
    let near: Vec<u8> = {
        let r = s.interp.record();
        State(&r)
            .of("Walker")
            .filter(|w| w.fields["pos.x"] <= px(104.0))
            .map(|w| w.slot)
            .collect()
    };
    assert!(!near.is_empty(), "the walker is back");
    for slot in near {
        s.set(&format!("actors.Walker[{slot}].squashed"), 1);
    }
    s.hold_until(Button::Left, 200, &camera_0)
        .release(Button::Left)
        .hold_until(Button::Right, 100, &hero_x_ge(140.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 300, &camera_ge)
        .release(Button::Right)
        .hold_until(Button::Left, 200, &hero_x_le(196.0))
        .hold_for(Button::A, 20)
        .hold_until(Button::Left, 200, &camera_0)
        .ticks(2)
        .check(&none_near, "a squashed walker stays gone")
        .check(&|st| st.var("lives") == 3, "lives == 3");
    s.input()
}

fn x5() -> String {
    let mut s = Script::new();
    s.set("vars.lives", 99)
        .ticks(2)
        .hold_until(Button::Right, 200, &|st| st.hero("pos.x") >= px(109.75))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 600, &|st| {
            let x = st.hero("pos.x");
            st.hero("dead") == 0 && st.of("Lift").any(|l| l.fields["pos.x"] <= x + px(16.0))
        })
        .release(Button::Right);
    let (lx, ly) = {
        let r = s.interp.record();
        let st = State(&r);
        let l = st.of("Lift").find(|l| l.slot == 0).expect("lifts[0]");
        (l.fields["pos.x"], l.fields["pos.y"])
    };
    s.set(&format!("{HERO}pos.x"), lx)
        .set(&format!("{HERO}pos.y"), ly - px(16.0))
        .set(&format!("{HERO}vel.x"), 0)
        .set(&format!("{HERO}vel.y"), 0)
        .ticks(2)
        .ticks(120);
    s.input()
}

fn x6() -> String {
    let mut s = Script::new();
    s.set("vars.lives", 99)
        .ticks(2)
        .hold_until(Button::Right, 200, &|st| st.hero("pos.x") >= px(109.75))
        .hold_for(Button::A, 20)
        .hold_until(Button::Right, 400, &|st| {
            st.hero("respawn.x") == px(344.0) && st.hero("respawn.y") == px(88.0)
        })
        .release(Button::Right)
        .set(&format!("{HERO}killed"), 1)
        .within(160, &|st| {
            st.hero("dead") == 0 && st.hero("pos.x") == px(344.0) && st.hero("pos.y") == px(88.0)
        });
    s.input()
}

/// X1: the dead zone, 85 ticks; the warm suite's one scroller case.
#[test]
fn scroller_x1_agrees_with_the_built_rom() {
    must_agree("scroll-x1", &scroller(), &x1());
}

/// X2 (and X7, whose key script is X2's): level 1 run at full speed,
/// columns streamed every few ticks, walkers spawned into the band.
#[test]
#[ignore = "pre-release: 842 ticks of gbcli requests"]
fn prerelease_scroller_x2_agrees_with_the_built_rom() {
    must_agree("scroll-x2", &scroller(), &run_level1());
}

/// X3: a coin collected, 40 tiles right and back: the `edits` log.
#[test]
#[ignore = "pre-release: 443 ticks of gbcli requests"]
fn prerelease_scroller_x3_agrees_with_the_built_rom() {
    must_agree("scroll-x3", &scroller(), &x3());
}

/// X4: a walker despawned by distance and spawned again; one squashed and
/// spent.
#[test]
#[ignore = "pre-release: 955 ticks of gbcli requests"]
fn prerelease_scroller_x4_agrees_with_the_built_rom() {
    must_agree("scroll-x4", &scroller(), &x4());
}

/// X5: the hero set on a moving lift, carried 120 ticks.
#[test]
#[ignore = "pre-release: 607 ticks of gbcli requests"]
fn prerelease_scroller_x5_agrees_with_the_built_rom() {
    must_agree("scroll-x5", &scroller(), &x5());
}

/// X6: a death after the checkpoint, the respawn `cut fade 16` with its
/// camera jump, and the hero back at the checkpoint.
#[test]
#[ignore = "pre-release: 341 ticks of gbcli requests"]
fn prerelease_scroller_x6_agrees_with_the_built_rom() {
    must_agree("scroll-x6", &scroller(), &x6());
}
