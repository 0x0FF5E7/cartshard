//! The AY-3-8910: three square waves, one noise, one envelope. One step lasts eight clocks of the chip.
//!
//! Eight clocks are the longest step that loses nothing: a wave has two halves of `8 x period` clocks. Noise and envelope
//! need sixteen, so they advance every second step.
//!
//! Source: *AY-3-8910/8912 Programmable Sound Generator Data Manual*, General Instrument, sections 3.1 to 3.7. The
//! length of the noise and its feedback are not in it. They are common knowledge about this chip, which cc65 notes for
//! the Gamate too.

/// Loudness of each volume. A step is half the power of the next one, as in the data sheet of the chip.
const LEVELS: [f32; 16] = [
    0.0,
    0.007_812_5,
    0.011_048_543,
    0.015_625,
    0.022_097_087,
    0.031_25,
    0.044_194_174,
    0.062_5,
    0.088_388_35,
    0.125,
    0.176_776_7,
    0.25,
    0.353_553_4,
    0.5,
    0.707_106_77,
    1.0,
];

/// In a volume register: the envelope decides, not the four bits below.
const BY_ENVELOPE: u8 = 0x10;

#[derive(Clone, Default)]
struct Tone {
    count: u16,
    high: bool,
}

/// The chip. It only knows its registers and its own time.
#[derive(Clone)]
pub struct Ay {
    registers: [u8; 16],
    tones: [Tone; 3],
    noise_count: u8,
    /// Seventeen bits. The lowest one is heard.
    noise: u32,
    envelope_count: u16,
    /// Position in the envelope. It repeats over the last 32 of its 48 steps.
    envelope_step: u8,
    /// Noise and envelope advance at half the speed of the tones.
    odd: bool,
}

/// What one channel does now.
pub struct Source {
    /// The wave is high, or no source closes the channel.
    pub open: bool,
    /// Loudness, from 0 to 1.
    pub volume: f32,
    /// Steps between two changes that the chip makes to the volume by itself.
    pub volume_steps: f32,
}

impl Ay {
    pub fn new() -> Self {
        Self {
            registers: [0; 16],
            tones: Default::default(),
            noise_count: 0,
            noise: 1,
            envelope_count: 0,
            envelope_step: 0,
            odd: false,
        }
    }

    /// Writes a register. A write to the shape starts the envelope again, even with the same value: games use it to
    /// play the same note twice.
    pub fn write(&mut self, register: u8, value: u8) {
        self.registers[usize::from(register % 16)] = value;
        if register % 16 == 13 {
            self.envelope_step = 0;
            self.envelope_count = 0;
        }
    }

    fn pair(&self, low: usize) -> u16 {
        u16::from_le_bytes([self.registers[low], self.registers[low + 1]])
    }

    /// Advances by one step and gives the level of each channel, from 0 to 1.
    pub fn step(&mut self) -> [f32; 3] {
        self.advance();
        [0, 1, 2].map(|channel| {
            let source = self.source(channel);
            if source.open { source.volume } else { 0.0 }
        })
    }

    /// Advances by one step. The modes that shape the waves themselves then ask for each [`Source`].
    pub fn advance(&mut self) {
        for channel in 0..3 {
            let period = (self.pair(2 * channel) & 0xFFF).max(1);
            let tone = &mut self.tones[channel];
            tone.count += 1;
            if tone.count >= period {
                tone.count = 0;
                tone.high = !tone.high;
            }
        }
        self.odd = !self.odd;
        if self.odd {
            self.noise_count += 1;
            if self.noise_count >= (self.registers[6] & 0x1F).max(1) {
                self.noise_count = 0;
                let bit = (self.noise ^ self.noise >> 3) & 1;
                self.noise = self.noise >> 1 | bit << 16;
            }
            self.envelope_count = self.envelope_count.saturating_add(1);
            // What a period of 0 does is unknown. It acts like 1, as for the tones.
            if self.envelope_count >= self.pair(11).max(1) {
                self.envelope_count = 0;
                self.envelope_step = match self.envelope_step + 1 {
                    48 => 16,
                    step => step,
                };
            }
        }
    }

    /// Steps in half a wave, for a channel whose tone is on.
    pub fn tone_period(&self, channel: usize) -> Option<u16> {
        let on = self.registers[7] >> channel & 1 == 0;
        on.then(|| (self.pair(2 * channel) & 0xFFF).max(1))
    }

    /// Position in the wave of a channel, from 0 to 1. The second half is the high one.
    pub fn tone_position(&self, channel: usize) -> f32 {
        let period = (self.pair(2 * channel) & 0xFFF).max(1);
        let tone = &self.tones[channel];
        let half = f32::from(tone.count.min(period)) / f32::from(period);
        0.5 * (half + f32::from(u8::from(tone.high)))
    }

    pub fn has_noise(&self, channel: usize) -> bool {
        self.registers[7] >> channel & 8 == 0
    }

    /// The bit heard now, one that comes eight bits later, and their period. A bit lasts two steps for each unit.
    pub fn noise(&self) -> ([bool; 2], u8) {
        let bits = [1, 1 << 8].map(|bit| self.noise & bit != 0);
        (bits, (self.registers[6] & 0x1F).max(1))
    }

    /// What a channel does now.
    pub fn source(&self, channel: usize) -> Source {
        // In the mixer, a set bit turns the source off, which leaves the channel open.
        let mixer = self.registers[7] >> channel;
        let tone = self.tones[channel].high || mixer & 1 != 0;
        let noise = self.noise & 1 != 0 || mixer & 8 != 0;
        let volume = self.registers[8 + channel];
        let (volume, volume_steps) = if volume & BY_ENVELOPE != 0 {
            // The envelope advances every second step.
            (self.envelope(), 2.0 * f32::from(self.pair(11).max(1)))
        } else {
            (volume & 0xF, f32::INFINITY)
        };
        Source {
            open: tone && noise,
            volume: LEVELS[usize::from(volume)],
            volume_steps,
        }
    }

    /// The volume that the envelope gives now, from its four shape bits.
    fn envelope(&self) -> u8 {
        let shape = self.registers[13];
        let [carry_on, attack, alternate, hold] = [8, 4, 2, 1].map(|bit| shape & bit != 0);
        let (round, position) = (self.envelope_step / 16, self.envelope_step % 16);
        let up = |up: bool| if up { position } else { 15 - position };
        match round {
            0 => up(attack),
            _ if !carry_on => 0,
            _ if hold => 15 * u8::from(attack != alternate),
            _ => up(attack ^ (alternate && round == 1)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All sources off and full volume on channel 0.
    fn open() -> Ay {
        let mut ay = Ay::new();
        ay.write(7, 0x3F);
        ay.write(8, 15);
        ay
    }

    fn changes(ay: &mut Ay, channel: usize, steps: usize) -> usize {
        let levels: Vec<f32> = (0..steps).map(|_| ay.step()[channel]).collect();
        levels.windows(2).filter(|pair| pair[0] != pair[1]).count()
    }

    #[test]
    fn a_tone_lasts_sixteen_clocks_for_each_unit_of_its_period() {
        for (channel, period, same_as) in
            [(0, 100u16, 100), (1, 0xFFF, 0xFFF), (2, 1, 1), (0, 0, 1)]
        {
            let mut ay = Ay::new();
            ay.write(7, 0x3F & !(1 << channel));
            ay.write(8 + channel, 15);
            let [low, high] = period.to_le_bytes();
            ay.write(2 * channel, low);
            // The four highest bits do not exist.
            ay.write(2 * channel + 1, high | 0xF0);
            // Two changes per wave of 2 x period steps.
            let changes = changes(&mut ay, channel.into(), same_as * 200 + 1);
            assert!((199..=200).contains(&changes), "{period}: {changes}");
        }
    }

    #[test]
    fn a_closed_volume_is_silent_and_two_steps_double_the_level() {
        let mut ay = open();
        let levels = [0, 1, 7, 13, 15].map(|volume| {
            ay.write(8, volume);
            ay.step()[0]
        });
        assert_eq!(levels, [0.0, 1.0 / 128.0, 1.0 / 16.0, 0.5, 1.0]);
        assert!(LEVELS.is_sorted());
        assert_eq!(
            ay.step()[1],
            0.0,
            "the other channels have their own volume"
        );
    }

    #[test]
    fn the_noise_repeats_after_all_its_values() {
        let mut ay = Ay::new();
        ay.write(7, 0b11_0111);
        ay.write(8, 15);
        ay.write(6, 3);
        let mut bits = |count: usize| -> Vec<bool> {
            (0..count)
                .map(|_| (0..6).map(|_| ay.step()[0]).last() == Some(1.0))
                .collect()
        };
        let first = bits(131_071);
        assert_eq!(first, bits(131_071));
        assert_eq!(first.iter().filter(|&&bit| bit).count(), 65_536);
    }

    #[test]
    fn a_channel_with_tone_and_noise_needs_both() {
        let mut ay = Ay::new();
        ay.write(7, 0b11_0110);
        ay.write(8, 15);
        ay.write(0, 50);
        ay.write(6, 1);
        for _ in 0..10_000 {
            let level = ay.step()[0];
            assert_eq!(level > 0.0, ay.tones[0].high && ay.noise & 1 != 0);
        }
    }

    #[test]
    fn each_envelope_shape_is_the_one_of_the_data_sheet() {
        let (up, down): (Vec<u8>, Vec<u8>) = ((0..16).collect(), (0..16).rev().collect());
        let (low, high) = (vec![0; 16], vec![15; 16]);
        for (shapes, rounds) in [
            (0..=3, [&down, &low, &low]),
            (4..=7, [&up, &low, &low]),
            (8..=8, [&down, &down, &down]),
            (9..=9, [&down, &low, &low]),
            (10..=10, [&down, &up, &down]),
            (11..=11, [&down, &high, &high]),
            (12..=12, [&up, &up, &up]),
            (13..=13, [&up, &high, &high]),
            (14..=14, [&up, &down, &up]),
            (15..=15, [&up, &low, &low]),
        ] {
            for shape in shapes {
                let mut ay = open();
                ay.write(8, 0x10);
                ay.write(11, 5);
                ay.write(13, shape);
                let mut expected: Vec<u8> = rounds.into_iter().flatten().copied().collect();
                expected.extend_from_within(16..);
                for (step, volume) in expected.into_iter().enumerate() {
                    assert_eq!(ay.envelope(), volume, "shape {shape}, step {step}");
                    // Sixteen clocks for each unit of the period.
                    for _ in 0..10 {
                        ay.step();
                    }
                }
            }
        }
    }
}
