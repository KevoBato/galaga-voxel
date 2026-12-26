//! The 28 by 36 letters and marks of the picture, and writing on them.
use super::Tables;

pub const BLANK: u8 = 0x24;
/// Text goes to the right by this much less.
pub const RIGHT: usize = 0x20;

/// Words in the ROM, by number.
pub mod text {
    pub const PUSH_START: usize = 1;
    pub const GAME_OVER: usize = 2;
    pub const READY: usize = 3;
    pub const PLAYER_1: usize = 4;
    pub const STAGE: usize = 6;
    pub const CHALLENGING: usize = 7;
    pub const HITS: usize = 8;
    pub const BONUS: usize = 9;
    pub const CAPTURED: usize = 10;
    pub const SPACES: usize = 11;
    pub const PERFECT: usize = 12;
    pub const SPECIAL_BONUS: usize = 13;
    pub const GALAGA: usize = 14;
    pub const COPYRIGHT: usize = 19;
    pub const NAMCO: usize = 20;
    pub const RESULTS: usize = 21;
    pub const SHOTS_FIRED: usize = 22;
    pub const HITS_MADE: usize = 24;
    pub const RATIO: usize = 25;
    pub const PERCENT: usize = 26;
    pub const FIRST_BONUS: usize = 27;
    pub const POINTS: usize = 30;
}

/// The field between the bars goes up its columns from the right; the bars
/// go across, from the right too. `place` tells where.
pub struct Screen {
    pub tiles: [u8; 0x400],
    pub colours: [u8; 0x400],
}

impl Default for Screen {
    fn default() -> Self {
        Self { tiles: [0; 0x400], colours: [0; 0x400] }
    }
}

impl Screen {
    /// Where a cell is in `tiles`.
    pub fn place(x: usize, y: usize) -> usize {
        match y {
            0..=1 => 0x3C0 + y * 0x20 + 29 - x,
            2..=33 => 0x40 + (27 - x) * 32 + (y - 2),
            _ => (y - 34) * 0x20 + 29 - x,
        }
    }

    /// The field, between the bars.
    pub fn clear(&mut self) {
        self.tiles[0x40..0x3C0].fill(BLANK);
        self.colours[0x40..0x3C0].fill(0);
        // Each a cell early, which can't be seen.
        self.colours[0x3BF..0x3DF].fill(4);
        self.colours[0x3DF..0x3FF].fill(0x4E);
    }

    pub fn put(&mut self, at: usize, tile: u8) {
        self.tiles[at & 0x3FF] = tile;
    }

    /// Writes one of the ROM's words where it belongs. Gives where it ended.
    pub fn text(&mut self, tables: &Tables, number: usize) -> usize {
        let from = Tables::word(&tables.main, 0x13EF + 2 * number);
        let at = Tables::word(&tables.main, from - 2) & 0x3FF;
        self.text_at(tables, number, at)
    }

    pub fn text_at(&mut self, tables: &Tables, number: usize, mut at: usize) -> usize {
        let from = Tables::word(&tables.main, 0x13EF + 2 * number);
        let colour = tables.main[from];
        for c in tables.main[from + 1..].iter().take_while(|c| **c != 0x2F) {
            let tile = match c.checked_sub(0x30) {
                None => BLANK,
                Some(c) if c < 0x11 => c,
                Some(c) => c - 7,
            };
            self.tiles[at] = tile;
            self.colours[at] = colour;
            at = at.wrapping_sub(RIGHT) & 0x3FF;
        }
        at
    }

    /// A number with no blanks before it. Gives the place after it.
    pub fn number(&mut self, value: u16, mut at: usize) -> usize {
        for c in value.to_string().bytes() {
            self.put(at, c - b'0');
            at -= RIGHT;
        }
        at
    }

    /// A score in one of the bars, with its last digit at `at`: at least two
    /// digits, up to `most`.
    pub fn score(&mut self, value: u32, at: usize, most: usize) {
        for (i, digit) in digits(value).into_iter().enumerate().take(most) {
            self.tiles[at + i] = digit;
        }
    }
}

/// The digits of a score, last first, then blanks.
pub fn digits(value: u32) -> [u8; 7] {
    std::array::from_fn(|i| {
        let above = value / 10u32.pow(i as u32);
        if above == 0 && i > 1 { BLANK } else { (above % 10) as u8 }
    })
}
