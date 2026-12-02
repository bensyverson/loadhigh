//! The APU: register decode, the frame sequencer, the mix and the sampler.

use crate::noise::Noise;
use crate::output::Output;
use crate::pulse::Pulse;
use crate::wave::Wave;
use crate::{CLOCK_HZ, Channel, ChannelState, Config, FRAME_CYCLES};

/// T-cycles between frame-sequencer steps (512 Hz).
const STEP_CYCLES: u32 = 8192;
/// T-cycles by which the sweep clock runs ahead of the sequencer step it
/// belongs to (2 and 6). Read from SameBoy's own sweep events against the
/// model's: its sweep ticks land 1,787 to 1,823 cycles earlier than a clock
/// shared with length; any lead from about 1,700 to 1,900 fits the fixtures
/// equally (the whole-file error is flat across it), and this is the middle.
const SWEEP_LEAD: u32 = 1792;

pub struct Apu {
    config: Config,
    power: bool,
    nr50: u8,
    nr51: u8,
    pulse1: Pulse,
    pulse2: Pulse,
    wave: Wave,
    noise: Noise,
    /// T-cycles since the last sequencer step.
    phase: u32,
    /// The next sequencer step to run.
    step: u8,
    /// Sampler: `rate` added per cycle, a sample out each time it passes the
    /// clock, so any rate keeps exact time.
    owed: u64,
    output: Output,
    /// Each channel's last sample while its DAC was on; a DAC switched off
    /// keeps feeding the mixer this while its gain fades.
    held: [u8; 4],
}

impl Apu {
    /// A model in the DMG's post-boot state (what gbcli's boot handoff leaves).
    pub fn new(config: Config) -> Apu {
        let mut pulse1 = Pulse::new(true);
        let mut pulse2 = Pulse::new(false);
        let mut noise = Noise::new();
        pulse1.write(1, 0xBF, false);
        pulse1.write(2, 0xF3, false);
        pulse1.write(3, 0xFF, false);
        pulse1.write(4, 0x3F, false);
        pulse2.write(1, 0x3F, false);
        noise.write(1, 0xFF, false);
        // The boot ROM's note has died away: pulse one is on, at volume 0.
        pulse1.on = true;
        pulse1.envelope.volume = 0;
        let mut wave = Wave::new();
        wave.write(1, 0xFF, false);
        wave.write(2, 0x9F, false);
        wave.write(3, 0xFF, false);
        Apu {
            config,
            power: true,
            // gbcli's boot handoff leaves both clear (a real DMG's boot ROM
            // sets $77 and $F3, but every ROM writes its own).
            nr50: 0,
            nr51: 0,
            pulse1,
            pulse2,
            wave,
            noise,
            phase: config.sequencer_phase % STEP_CYCLES,
            step: ((config.sequencer_phase / STEP_CYCLES + 1) & 7) as u8,
            owed: 0,
            output: Output::new(config.sample_rate),
            held: [0; 4],
        }
    }

    fn next_step_odd(&self) -> bool {
        self.step & 1 == 1
    }

    /// A write to a sound register or wave RAM, made on the current cycle.
    pub fn write(&mut self, address: u16, value: u8) {
        let odd = self.next_step_odd();
        if (0xFF30..=0xFF3F).contains(&address) {
            self.wave.write_ram((address - 0xFF30) as u8, value);
            return;
        }
        if address == 0xFF26 {
            self.write_nr52(value);
            return;
        }
        if !self.power {
            // A DMG still takes the length half of NR11, NR21, NR31 and NR41.
            match address {
                0xFF11 => self.pulse1.length.load(value & 0x3F),
                0xFF16 => self.pulse2.length.load(value & 0x3F),
                0xFF1B => self.wave.length.load(value),
                0xFF20 => self.noise.length.load(value & 0x3F),
                _ => {}
            }
            return;
        }
        match address {
            0xFF10..=0xFF14 => self.pulse1.write((address - 0xFF10) as u8, value, odd),
            0xFF16..=0xFF19 => self.pulse2.write((address - 0xFF15) as u8, value, odd),
            0xFF1A..=0xFF1E => self.wave.write((address - 0xFF1A) as u8, value, odd),
            0xFF20..=0xFF23 => self.noise.write((address - 0xFF1F) as u8, value, odd),
            0xFF24 => self.nr50 = value,
            0xFF25 => self.nr51 = value,
            _ => {}
        }
    }

    fn write_nr52(&mut self, value: u8) {
        let power = value & 0x80 != 0;
        if power == self.power {
            return;
        }
        self.power = power;
        if power {
            self.step = 0;
        } else {
            self.nr50 = 0;
            self.nr51 = 0;
            self.pulse1.power_off();
            self.pulse2.power_off();
            self.wave.power_off();
            self.noise.power_off();
        }
    }

    /// NR52 as read: power, the unused bits, and each channel's status.
    pub fn nr52(&self) -> u8 {
        let mut value = 0x70 | u8::from(self.power) << 7;
        for (i, on) in [self.pulse1.on, self.pulse2.on, self.wave.on, self.noise.on]
            .into_iter()
            .enumerate()
        {
            value |= u8::from(on) << i;
        }
        value
    }

    /// What `channel` is doing now.
    pub fn channel(&self, channel: Channel) -> ChannelState {
        match channel {
            Channel::Pulse1 => pulse_state(&self.pulse1),
            Channel::Pulse2 => pulse_state(&self.pulse2),
            Channel::Wave => ChannelState {
                on: self.wave.on,
                dac: self.wave.dac(),
                level: self.wave.level(),
                volume: self.wave.volume(),
                frequency: self.wave.frequency(),
            },
            Channel::Noise => ChannelState {
                on: self.noise.on,
                dac: self.noise.dac(),
                level: self.noise.level(),
                volume: self.noise.envelope.volume,
                frequency: 0,
            },
        }
    }

    fn run_step(&mut self) {
        if !self.power {
            return;
        }
        let step = self.step;
        if step & 1 == 0 {
            self.pulse1.clock_length();
            self.pulse2.clock_length();
            self.wave.clock_length();
            self.noise.clock_length();
        }
        if step == 7 {
            self.pulse1.clock_envelope();
            self.pulse2.clock_envelope();
            self.noise.clock_envelope();
        }
        self.step = (step + 1) & 7;
    }

    /// Each channel's DAC value for the mixer: the sample (or the held one
    /// while the DAC is off) as a signed step count, scaled by the master
    /// volume of each side it is panned to.
    fn dac_values(&mut self) -> [[i32; 2]; 4] {
        let levels = [
            (self.pulse1.dac(), self.pulse1.level()),
            (self.pulse2.dac(), self.pulse2.level()),
            (self.wave.dac(), self.wave.level()),
            (self.noise.dac(), self.noise.level()),
        ];
        let left = i32::from(self.nr50 >> 4 & 7) + 1;
        let right = i32::from(self.nr50 & 7) + 1;
        let mut values = [[0; 2]; 4];
        for (i, (dac, level)) in levels.into_iter().enumerate() {
            if dac {
                self.held[i] = level;
            }
            let analog = 15 - 2 * i32::from(self.held[i]);
            if self.nr51 & (0x10 << i) != 0 {
                values[i][0] = analog * left;
            }
            if self.nr51 & (1 << i) != 0 {
                values[i][1] = analog * right;
            }
        }
        values
    }

    fn dacs(&self) -> u8 {
        u8::from(self.pulse1.dac())
            | u8::from(self.pulse2.dac()) << 1
            | u8::from(self.wave.dac()) << 2
            | u8::from(self.noise.dac()) << 3
    }

    /// Runs `cycles` T-cycles, appending each finished sample as a left and a
    /// right 16-bit value.
    pub fn run(&mut self, cycles: u32, out: &mut Vec<i16>) {
        for _ in 0..cycles {
            self.phase += 1;
            if (self.step == 2 || self.step == 6) && self.phase == STEP_CYCLES - SWEEP_LEAD {
                self.pulse1.clock_sweep();
            }
            if self.phase == STEP_CYCLES {
                self.phase = 0;
                self.run_step();
            }
            self.pulse1.tick();
            self.pulse2.tick();
            self.wave.tick();
            self.noise.tick();
            let phase = (self.owed * 256 / u64::from(CLOCK_HZ)) as usize;
            for (channel, value) in self.dac_values().into_iter().enumerate() {
                if value != self.output.input(channel) {
                    self.output.update(channel, value, phase);
                }
            }
            self.owed += u64::from(self.config.sample_rate);
            if self.owed >= u64::from(CLOCK_HZ) {
                self.owed -= u64::from(CLOCK_HZ);
                let [left, right] = self.output.render(self.dacs());
                out.push(left);
                out.push(right);
            }
        }
    }

    /// Runs one video frame, landing `writes` (in order) at
    /// [`Config::write_offset`].
    pub fn frame(&mut self, writes: &[(u16, u8)], out: &mut Vec<i16>) {
        let offset = self.config.write_offset.min(FRAME_CYCLES);
        self.run(offset, out);
        for &(address, value) in writes {
            self.write(address, value);
        }
        self.run(FRAME_CYCLES - offset, out);
    }
}

fn pulse_state(p: &Pulse) -> ChannelState {
    ChannelState {
        on: p.on,
        dac: p.dac(),
        level: p.level(),
        volume: p.envelope.volume,
        frequency: p.frequency(),
    }
}
