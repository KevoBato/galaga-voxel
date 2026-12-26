//! The ship's explosion: noise at two levels that die away, each through its
//! own filter.
use std::f64::consts::TAU;

use super::synth::RATE;

/// How often the noise takes a new value, a second.
const STEPS: usize = 2364;

/// How loud a part is and for how many steps, then how long each level of
/// its fading lasts.
struct Fade {
    levels: &'static [(u8, u16)],
    each: u16,
}

const FADES: [Fade; 2] =
    [Fade { levels: &[(13, 80), (15, 528)], each: 528 }, Fade { levels: &[(13, 64), (0, 64), (15, 784)], each: 784 }];

#[derive(Clone, Copy, Default)]
struct Part {
    level: u8,
    left: u16,
    /// Its place in `Fade::levels`.
    next: usize,
}

impl Part {
    fn step(&mut self, fade: &Fade) {
        if self.left > 0 {
            self.left -= 1;
            return;
        }
        if let Some((level, long)) = fade.levels.get(self.next) {
            (self.level, self.left) = (*level, long - 1);
            self.next += 1;
        } else if self.level > 0 {
            self.level = (self.level / 2 + self.level) / 2;
            self.left = fade.each - 1;
        }
    }
}

/// Lets a band of tones through: the middle one, how narrow, how loud.
#[derive(Clone, Copy)]
struct Band {
    gain: f64,
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Band {
    fn new(tone: f64, narrow: f64, loud: f64) -> Self {
        let turn = TAU * tone / RATE as f64;
        let alpha = turn.sin() / (2.0 * narrow);
        let a0 = 1.0 + alpha;
        Self { gain: alpha * loud / a0, a: [-2.0 * turn.cos() / a0, (1.0 - alpha) / a0], x: [0.0; 2], y: [0.0; 2] }
    }

    fn pass(&mut self, x: f64) -> f64 {
        let y = self.gain * (x - self.x[1]) - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

pub struct Noise {
    parts: [Part; 2],
    bands: [Band; 2],
    bits: u32,
    /// The second part's noise is half as fast.
    slow: bool,
    clock: usize,
}

impl Default for Noise {
    fn default() -> Self {
        let done = Part { next: usize::MAX, ..Part::default() };
        let bands = [Band::new(181.97, 2.125, 4124.7), Band::new(517.13, 1.597, 985.7)];
        Self { parts: [done; 2], bands, bits: 0x4CD6, slow: false, clock: 0 }
    }
}

impl Noise {
    pub fn explode(&mut self) {
        self.parts = Default::default();
    }

    pub fn add(&mut self, out: &mut [i32]) {
        for sample in out {
            self.clock += STEPS;
            if self.clock >= RATE {
                self.clock -= RATE;
                let was = self.bits;
                let new = !(was >> 1 ^ was >> 12) & 1;
                self.bits = was >> 1 | new << 15;
                self.slow ^= was & 1 == 0 && self.bits & 1 != 0;
                self.parts.iter_mut().zip(&FADES).for_each(|(part, fade)| part.step(fade));
            }
            let on = [self.bits & 1 != 0, self.slow];
            for ((part, band), on) in self.parts.iter().zip(&mut self.bands).zip(on) {
                *sample += band.pass(if on { f64::from(part.level) } else { 0.0 }).round() as i32;
            }
        }
    }
}
