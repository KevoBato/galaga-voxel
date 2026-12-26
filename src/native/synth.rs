//! Three voices, each a loop of 32 samples from the ROM set.

pub const RATE: usize = 48_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    pub pitch: u16,
    pub volume: u8,
    pub wave: u8,
}

pub struct Synth {
    waves: [[i32; 32]; 8],
    /// How far each voice is through its wave, in 2^20ths.
    at: [u32; 3],
}

impl Synth {
    /// `waves`: the sound PROM's 256 samples.
    pub fn new(waves: &[u8]) -> Self {
        let waves = std::array::from_fn(|w| std::array::from_fn(|i| i32::from(waves[32 * w + i] & 15) - 8));
        Self { waves, at: [0; 3] }
    }

    pub fn add(&mut self, voices: &[Voice; 3], out: &mut [i32]) {
        for (voice, at) in voices.iter().zip(&mut self.at) {
            let wave = &self.waves[usize::from(voice.wave & 7)];
            for sample in out.iter_mut() {
                for _ in 0..2 {
                    *at = (*at + (u32::from(voice.pitch) << 4)) & 0xF_FFFF;
                    *sample += wave[(*at >> 15) as usize] * i32::from(voice.volume & 15) * 24;
                }
            }
        }
    }
}
