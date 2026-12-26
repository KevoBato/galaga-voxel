//! The 256 stars. They come from a shift register that goes round, which
//! starts each picture a little further on or back.

/// Steps until the register is as it was.
pub const PERIOD: i32 = 65_535;
/// Its steps before the first of the picture.
const FIRST: i32 = 40_198;
pub const AT_START: i32 = 1579;

#[derive(Clone, Copy, Debug)]
pub struct Star {
    pub step: i32,
    /// Shown while this bit of `World::star_bits` is so.
    pub bit: u8,
    pub on: bool,
    pub rgb: u32,
}

pub fn all() -> Vec<Star> {
    let mut stars = Vec::with_capacity(256);
    let mut s = 1u32;
    for t in 0..PERIOD {
        if s & 0x429 == 0 && s >> 12 == 15 {
            let level = |high: u32, low: u32| (((!s >> high & 1) << 1) | (!s >> low & 1)) as usize;
            const LEVELS: [u32; 4] = [0, 0x47, 0x97, 0xDE];
            const BLUES: [u32; 4] = [0, 0x51, 0xAE, 0xFF];
            stars.push(Star {
                step: (t - FIRST).rem_euclid(PERIOD),
                bit: 3 + (s >> 11 & 1) as u8,
                on: s >> 9 & 1 != 0,
                rgb: LEVELS[level(7, 6)] << 16 | LEVELS[level(1, 8)] << 8 | BLUES[level(4, 2)],
            });
        }
        s = s >> 1 | ((s & 0x429).count_ones() & 1) << 15;
    }
    stars
}

/// Where the stars are a tick later, at the speed `bits` tells.
pub fn advance(at: i32, bits: u8) -> i32 {
    const STEPS: [i32; 8] = [-1, -2, -3, -4, 3, 2, 1, 0];
    (at + STEPS[usize::from(bits & 7)]).rem_euclid(PERIOD)
}
