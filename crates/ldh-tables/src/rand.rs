//! The `rand` streams: a 16-bit xorshift with shifts (7, 9, 8) per stream
//! (04 ▸ 6, `rand` as drafted; S2 matched `rom/num`).

/// One random stream: the default one or an `rng name seeded N`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RandStream {
    state: u16,
}

/// The default stream's state at power-on, as every frozen trace starts.
pub const DEFAULT_SEED: u16 = 1;

/// One xorshift step.
pub const fn xorshift16(x: u16) -> u16 {
    let x = x ^ (x << 7);
    let x = x ^ (x >> 9);
    x ^ (x << 8)
}

/// A stream seeded 0, which the xorshift would keep at 0 forever: refused
/// (D-RNG-SEED-ZERO; rulings ▸ Twenty-eighth round 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ZeroSeed;

impl RandStream {
    /// The stream at power-on: [`DEFAULT_SEED`].
    pub const DEFAULT: RandStream = RandStream {
        state: DEFAULT_SEED,
    };

    /// A stream seeded `seed`, which must not be 0.
    pub const fn new(seed: u16) -> Result<Self, ZeroSeed> {
        if seed == 0 {
            Err(ZeroSeed)
        } else {
            Ok(RandStream { state: seed })
        }
    }

    /// The state, as the trace's `rng` records it.
    pub const fn state(self) -> u16 {
        self.state
    }

    /// `rand(a, b)`: advance once, then `a + next mod (b - a + 1)` in `i16`,
    /// the modulus a `u16`. The full `i16` range wraps the modulus to 0,
    /// which takes the whole step, as `rom/num`'s divider does.
    pub fn rand(&mut self, a: i16, b: i16) -> i16 {
        self.state = xorshift16(self.state);
        let s = self.state;
        let modulus = (b as u16).wrapping_sub(a as u16).wrapping_add(1);
        let step = if modulus == 0 { s } else { s % modulus };
        a.wrapping_add(step as i16)
    }
}
