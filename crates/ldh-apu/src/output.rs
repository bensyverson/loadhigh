//! The output stage: each channel's DAC value is band-limited, scaled by its
//! DAC's smoothed gain, and summed, as SameBoy does it (Core/apu.c: "Band
//! limited synthesis loosely based on blip", MIT-licensed). Following the
//! oracle's own output stage is what makes the model's audio comparable
//! sample for sample (project/2026-12-01-apu-model.md).

const WIDTH: usize = 64;
const PHASES: usize = 256;
/// Fixed-point 1.0 of the filter steps.
const ONE: i64 = 0x10000;
/// One DAC step at master volume 1 (SameBoy: 0xFF0 / 15 / 8).
pub(crate) const CH_STEP: f64 = 34.0;
/// How fast a DAC's gain moves, in gain units a second (full scale is 1).
const DAC_SPEED: f64 = 20000.0;

/// The step response of the band-limited filter at every sub-sample phase:
/// a Blackman-windowed sinc cut at 15/16 of Nyquist, integrated.
fn steps() -> Vec<[i32; WIDTH]> {
    let size = WIDTH * PHASES;
    let lowpass = 15.0 / 16.0;
    let to_angle = std::f64::consts::PI / PHASES as f64 * lowpass;
    let mut master = vec![0f64; size];
    let mut sum = 0.0;
    for (i, slot) in master.iter_mut().enumerate() {
        let window_angle = 2.0 * std::f64::consts::PI * i as f64 / size as f64;
        let window = 7938.0 / 18608.0 - 9240.0 / 18608.0 * window_angle.cos()
            + 1430.0 / 18608.0 * (2.0 * window_angle).cos();
        let angle = (i as f64 - (size / 2) as f64) * to_angle;
        let sinc = if angle == 0.0 {
            1.0
        } else {
            angle.sin() / angle
        };
        *slot = sinc * window;
        sum += *slot;
    }
    // prefix[k] = master[0..k] summed, so any run of PHASES taps is a difference.
    let mut prefix = vec![0f64; size + 1];
    for i in 0..size {
        prefix[i + 1] = prefix[i] + master[i] / sum;
    }
    let mut table = vec![[0i32; WIDTH]; PHASES];
    for (phase, row) in table.iter_mut().enumerate() {
        let mut error = ONE as i32;
        for (i, cell) in row.iter_mut().enumerate() {
            // taps index = i * PHASES - phase + j for j in 0..PHASES, those >= 0
            let lo = (i * PHASES) as i64 - phase as i64;
            let first = lo.max(0) as usize;
            let last = (lo + PHASES as i64).max(0) as usize;
            let total = prefix[last.min(size)] - prefix[first.min(size)];
            let cur = (total * ONE as f64) as i32;
            error -= cur;
            *cell = cur;
        }
        row[WIDTH / 2] += error;
    }
    table
}

#[derive(Clone, Copy, Default)]
struct Delayed {
    gain: [u8; 4],
    enabled: u8,
}

pub(crate) struct Output {
    steps: Vec<[i32; WIDTH]>,
    /// Per channel: pending contributions to the next samples.
    buffer: [[[i64; 2]; WIDTH * 2]; 4],
    pos: usize,
    input: [[i32; 2]; 4],
    running: [[i64; 2]; 4],
    discharge: [f64; 4],
    delay: [Delayed; WIDTH / 2],
    delay_pos: usize,
    sample_rate: u32,
}

impl Output {
    pub(crate) fn new(sample_rate: u32) -> Output {
        Output {
            steps: steps(),
            buffer: [[[0; 2]; WIDTH * 2]; 4],
            pos: 0,
            input: [[0; 2]; 4],
            running: [[0; 2]; 4],
            discharge: [0.0; 4],
            delay: [Delayed::default(); WIDTH / 2],
            delay_pos: 0,
            sample_rate,
        }
    }

    pub(crate) fn input(&self, channel: usize) -> [i32; 2] {
        self.input[channel]
    }

    /// Channel `channel`'s DAC value changed to `value` at sub-sample `phase`
    /// (0..255) of the sample being gathered.
    pub(crate) fn update(&mut self, channel: usize, value: [i32; 2], phase: usize) {
        let delta = [
            i64::from(value[0] - self.input[channel][0]),
            i64::from(value[1] - self.input[channel][1]),
        ];
        self.input[channel] = value;
        let mask = WIDTH * 2 - 1;
        for i in 0..WIDTH {
            let step = i64::from(self.steps[phase][i]);
            let at = (i + self.pos) & mask;
            self.buffer[channel][at][0] += delta[0] * step;
            self.buffer[channel][at][1] += delta[1] * step;
        }
    }

    /// Finishes one sample. `dacs` has bit `i` set while channel `i`'s DAC is
    /// powered. Returns the left and right values.
    pub(crate) fn render(&mut self, dacs: u8) -> [i16; 2] {
        let mut out = [0i32; 2];
        for channel in 0..4 {
            let discharge = &mut self.discharge[channel];
            let mut gain = CH_STEP;
            let step = DAC_SPEED / f64::from(self.sample_rate);
            if dacs & (1 << channel) == 0 {
                *discharge -= step;
                if *discharge < 0.0 {
                    gain = 0.0;
                    *discharge = 0.0;
                } else {
                    gain *= smooth(*discharge);
                }
            } else {
                *discharge += step;
                if *discharge > 1.0 {
                    *discharge = 1.0;
                } else {
                    gain *= smooth(*discharge);
                }
            }
            // The DAC's gain is applied after synthesis, so it waits out the
            // filter's midpoint delay with the waveform.
            let slot = &mut self.delay[self.delay_pos];
            let delayed = slot.gain[channel];
            slot.gain[channel] = gain as u8;
            let at = self.pos;
            for side in 0..2 {
                self.running[channel][side] += self.buffer[channel][at][side];
                self.buffer[channel][at][side] = 0;
                // Floor division, as the oracle's unsigned arithmetic gives.
                let value = (self.running[channel][side] * i64::from(delayed)) >> 16;
                out[side] = i32::from((out[side] + value as i32) as i16);
            }
        }
        let slot = &mut self.delay[self.delay_pos];
        let enabled = slot.enabled;
        slot.enabled = dacs;
        self.delay_pos = (self.delay_pos + 1) % (WIDTH / 2);
        self.pos = (self.pos + 1) & (WIDTH * 2 - 1);
        if enabled == 0 {
            return [0, 0];
        }
        [out[0] as i16, out[1] as i16]
    }
}

fn smooth(x: f64) -> f64 {
    3.0 * x * x - 2.0 * x * x * x
}
