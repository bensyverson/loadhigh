//! R7's optimization passes over LIR (design part 06 ▸ Optimization
//! passes over LIR): each rewrites a lowered [`Program`] into one the
//! backend emits with fewer cycles and the same behavior, between
//! ldh-lower and ldh-gb. They are target-neutral: they read the LIR and
//! nothing of the SM83 (the temporaries' count is LIR's own,
//! [`ldh_ir::lir::TEMP_BYTES`]).
//!
//! Each pass is switchable ([`Passes`]), so each one's gain is measured
//! against the program without it (`ldh build --passes …`, `ldh ir
//! --passes …`). They run in 06's order whatever order they are named in.
//!
//! What every pass keeps: every op with an effect beyond its destination
//! (a call, an `emit`, a queue write, a spawn, a random draw, a store to
//! state) stays, in its order, so the traced fields' values at each tick's
//! end and the write queue's records, which the drain's B and E costs
//! price, are what the unoptimized program makes. Only the values in
//! temporaries and in routines' private frames ([`ops::Private`]) move.
//!
//! A core crate: it does no I/O (design part 07 ▸ Portability).

#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod forward;
mod inline;
mod live;
pub mod ops;

use ldh_ir::lir::Program;

pub use inline::INLINE_OPS;

/// One pass, in 06's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pass {
    /// 06's pass 1: a small routine's body expanded at each call.
    Inline,
    /// What makes inlining pay (06 ▸ pass 1: "removing the call's argument
    /// copies and return"): a value copied into a frame slot, or an
    /// address stored for `rarg`, carried to its reads; stores no read
    /// needs removed; a value computed into a slot only to be copied on
    /// computed into the copy's destination; and each call's and emit's
    /// saved temporaries cut to those live across it.
    Forward,
}

impl Pass {
    /// Every pass, in the order they run.
    pub const ALL: [Pass; 2] = [Pass::Inline, Pass::Forward];

    /// Its name on the command line.
    pub const fn name(self) -> &'static str {
        match self {
            Pass::Inline => "inline",
            Pass::Forward => "forward",
        }
    }

    pub fn from_name(s: &str) -> Option<Pass> {
        Pass::ALL.into_iter().find(|p| p.name() == s)
    }
}

/// The passes to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passes(Vec<Pass>);

impl Passes {
    pub fn all() -> Passes {
        Passes(Pass::ALL.to_vec())
    }

    pub fn none() -> Passes {
        Passes(Vec::new())
    }

    pub fn only(list: &[Pass]) -> Passes {
        let mut v = list.to_vec();
        v.sort();
        v.dedup();
        Passes(v)
    }

    pub fn has(&self, p: Pass) -> bool {
        self.0.contains(&p)
    }

    /// `all`, `none`, or pass names joined by commas (`inline,forward`).
    pub fn parse(s: &str) -> Result<Passes, String> {
        match s {
            "all" => return Ok(Passes::all()),
            "none" => return Ok(Passes::none()),
            _ => {}
        }
        let mut list = Vec::new();
        for name in s.split(',') {
            list.push(Pass::from_name(name.trim()).ok_or_else(|| {
                format!(
                    "`{name}` is not a pass: all, none, or some of {}",
                    Pass::ALL.map(Pass::name).join(", ")
                )
            })?);
        }
        Ok(Passes::only(&list))
    }
}

impl Default for Passes {
    fn default() -> Passes {
        Passes::all()
    }
}

/// `p` rewritten by each pass of `passes`, in 06's order.
pub fn optimize(p: &mut Program, passes: &Passes) {
    for pass in Pass::ALL {
        if !passes.has(pass) {
            continue;
        }
        match pass {
            Pass::Inline => inline::run(p),
            Pass::Forward => forward::run(p),
        }
    }
    if passes.has(Pass::Inline) {
        inline::drop_uncalled(p);
    }
}
