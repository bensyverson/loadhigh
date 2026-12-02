//! SameBoy's side of the differential: gbcli's register log and WAV for a
//! session, read from fixtures/apu/, and the model's render of the same log.

use std::fs;
use std::path::PathBuf;

use ldh_apu::{Apu, Config, FRAME_CYCLES};

/// gbcli's elapsed clock: 2^23 ticks a second, two to a T-cycle.
const TICKS_PER_CYCLE: u64 = 2;
/// T-cycles by which gbcli's write timestamps trail the moment the write
/// reaches SameBoy's mixer, measured as the shift that makes a plain NR51
/// edge identical to the WAV (project/2026-12-01-apu-model.md).
const LOG_LAG: u64 = 28;
/// gbcli's WAV rate.
pub const WAV_RATE: u32 = 32_768;

/// One logged register write.
#[derive(Clone, Copy, Debug)]
pub struct Write {
    /// T-cycles from the start of the session's run.
    pub cycle: u64,
    pub address: u16,
    pub value: u8,
}

pub struct Fixture {
    pub writes: Vec<Write>,
    /// Interleaved left and right samples.
    pub wav: Vec<i16>,
}

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/apu")
}

pub fn load(name: &str) -> Fixture {
    let log = fs::read_to_string(dir().join(format!("{name}.log"))).expect("the log fixture");
    let writes = log
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let mut f = l.split(' ');
            let ticks: u64 = f.next().unwrap().parse().unwrap();
            Write {
                cycle: (ticks / TICKS_PER_CYCLE).saturating_sub(LOG_LAG),
                address: u16::from_str_radix(f.next().unwrap(), 16).unwrap(),
                value: u8::from_str_radix(f.next().unwrap(), 16).unwrap(),
            }
        })
        .collect();
    let bytes = fs::read(dir().join(format!("{name}.wav"))).expect("the WAV fixture");
    Fixture {
        writes,
        wav: wav_samples(&bytes),
    }
}

/// The samples of a 16-bit WAV: the bytes of its `data` chunk.
pub fn wav_samples(bytes: &[u8]) -> Vec<i16> {
    assert_eq!(&bytes[..4], b"RIFF");
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if &bytes[at..at + 4] == b"data" {
            let end = (at + 8 + size).min(bytes.len());
            return bytes[at + 8..end]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b))
                .collect();
        }
        at += 8 + size + (size & 1);
    }
    panic!("no data chunk");
}

/// The model rendering `writes` where gbcli logged them, `samples` stereo
/// samples long.
pub fn render_exact(config: Config, writes: &[Write], samples: usize) -> Vec<i16> {
    let mut apu = Apu::new(config);
    let mut out = Vec::new();
    let mut now = 0u64;
    let end = samples as u64 * 4_194_304 / u64::from(config.sample_rate);
    for w in writes {
        if w.cycle > end {
            break;
        }
        step_to(&mut apu, &mut out, &mut now, w.cycle);
        apu.write(w.address, w.value);
    }
    step_to(&mut apu, &mut out, &mut now, end);
    out.truncate(samples * 2);
    out
}

fn step_to(apu: &mut Apu, out: &mut Vec<i16>, now: &mut u64, to: u64) {
    while *now < to {
        let n = (to - *now).min(u64::from(u32::MAX)) as u32;
        apu.run(n, out);
        *now += u64::from(n);
    }
}

/// The model rendering the same writes a frame at a time: each write goes to
/// the frame whose span holds it, and `Apu::frame` lands the lot at one cycle.
/// `origin` is the cycle at which frame 0 begins.
pub fn render_frames(config: Config, origin: i64, writes: &[Write], samples: usize) -> Vec<i16> {
    let mut apu = Apu::new(config);
    let mut out = Vec::new();
    let frames =
        samples as u64 * 4_194_304 / u64::from(config.sample_rate) / u64::from(FRAME_CYCLES) + 2;
    let mut at = 0;
    // Before frame 0 begins the model just plays on.
    if origin > 0 {
        apu.run(origin as u32, &mut out);
    }
    for f in 0..frames {
        let lo = origin + (f * u64::from(FRAME_CYCLES)) as i64;
        let hi = lo + i64::from(FRAME_CYCLES);
        let mut batch = Vec::new();
        while at < writes.len() && (writes[at].cycle as i64) < hi {
            if writes[at].cycle as i64 >= lo {
                batch.push((writes[at].address, writes[at].value));
            }
            at += 1;
        }
        apu.frame(&batch, &mut out);
    }
    out.truncate(samples * 2);
    out
}

/// How far two sample streams are apart.
#[derive(Clone, Copy, Debug)]
pub struct Distance {
    pub exact: f64,
    pub max_abs: i32,
    pub rms: f64,
    /// RMS of the reference alone, for scale.
    pub reference_rms: f64,
}

pub fn distance(model: &[i16], reference: &[i16]) -> Distance {
    let n = model.len().min(reference.len());
    let mut exact = 0usize;
    let mut max_abs = 0;
    let mut sq = 0f64;
    let mut rsq = 0f64;
    for i in 0..n {
        let d = i32::from(model[i]) - i32::from(reference[i]);
        exact += usize::from(d == 0);
        max_abs = max_abs.max(d.abs());
        sq += f64::from(d) * f64::from(d);
        rsq += f64::from(reference[i]) * f64::from(reference[i]);
    }
    Distance {
        exact: exact as f64 / n as f64,
        max_abs,
        rms: (sq / n as f64).sqrt(),
        reference_rms: (rsq / n as f64).sqrt(),
    }
}
