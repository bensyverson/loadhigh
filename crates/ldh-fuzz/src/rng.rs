//! A seeded pseudo-random generator: SplitMix64 (Steele, Lea and Flood,
//! 2014), small, fast and the same on every host, so a seed names one run.

/// SplitMix64's increment, the golden ratio's 64-bit fraction.
const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// SplitMix64's state.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng { state: seed }
    }

    /// The generator of case `case` of the run seeded `seed`, so one case
    /// is reproduced alone: the case number mixed through one output, so
    /// neighboring cases share no stretch of sequence.
    pub fn for_case(seed: u64, case: u64) -> Rng {
        let mut r = Rng::new(seed ^ case.wrapping_mul(GAMMA).rotate_left(17));
        Rng::new(r.next_u64() ^ case)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `0..n`; 0 when `n` is 0. Lemire's multiply-shift, whose
    /// bias at these sizes is far below anything a fuzzer notices.
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next_u64()) * n as u128) >> 64) as usize
    }

    /// True `num` times in `den`.
    pub fn chance(&mut self, num: u32, den: u32) -> bool {
        (self.below(den as usize) as u32) < num
    }

    /// One of `xs`, or None when it is empty.
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> Option<&'a T> {
        if xs.is_empty() {
            None
        } else {
            xs.get(self.below(xs.len()))
        }
    }
}
