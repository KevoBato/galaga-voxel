//! The game as the rest of the program sees it: `native`'s world, with its
//! picture and sound.
use crate::native::noise::Noise;
use crate::native::panel::Buttons;
use crate::native::screen::Screen;
use crate::native::synth::Synth;
use crate::native::video::Pictures;
use crate::native::{Mode, Options, Sprite, World};
use crate::rom::Roms;

pub const W: usize = 224;
pub const H: usize = 288;
/// Samples each tick makes, and how many play a second.
pub const SAMPLES: usize = 792;
pub const SAMPLE_RATE: u32 = 48_000;

pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const FIRE: u8 = 4;
pub const COIN: u8 = 8;
pub const START1: u8 = 16;
pub const START2: u8 = 32;

/// The score table: five scores of six digits, then five sets of initials.
pub const SCORES: usize = 45;

/// Ships to play with.
pub const LIVES: [u8; 4] = [2, 3, 4, 5];
/// Easiest first, with their places in the ROM's tables.
pub const DIFFICULTIES: [(&str, u8); 4] = [("EASY", 3), ("MEDIUM", 0), ("HARD", 1), ("HARDEST", 2)];

/// For places in `LIVES` and `DIFFICULTIES`.
fn options(lives: usize, difficulty: usize) -> Options {
    let lives = LIVES[lives];
    Options { spare: lives - 1, extra: if lives < 5 { [2, 7] } else { [3, 12] }, rank: DIFFICULTIES[difficulty].1 }
}

/// The sound PROM in the ROM set.
const WAVES: std::ops::Range<usize> = 0x9220..0x9320;

pub struct Game {
    roms: Roms,
    world: World,
    pictures: Pictures,
    synth: Synth,
    noise: Noise,
    picture: Vec<u32>,
    sound: Vec<i16>,
    /// For the next restart.
    options: Options,
}

impl Game {
    /// At its title screen.
    pub fn new(roms: &Roms, lives: usize, difficulty: usize) -> Self {
        let options = options(lives, difficulty);
        Self {
            world: World::new(roms, options),
            pictures: Pictures::new(roms),
            synth: Synth::new(&roms.0[WAVES]),
            noise: Noise::default(),
            picture: vec![0; W * H],
            sound: vec![0; SAMPLES],
            roms: roms.clone(),
            options,
        }
    }

    /// Back to the title screen, with the scores kept.
    pub fn restart(&mut self) {
        let scores = self.scores();
        self.world = World::new(&self.roms, self.options);
        self.world.set_score_table(&scores);
        self.noise = Noise::default();
    }

    /// True when a restart is needed for the new lives and difficulty.
    pub fn is_stale(&self) -> bool {
        self.options != self.world.options
    }

    pub fn set_options(&mut self, lives: usize, difficulty: usize) {
        self.options = options(lives, difficulty);
    }

    /// Runs one tick with these buttons held.
    pub fn tick(&mut self, buttons: u8) {
        let held = |button: u8| buttons & button != 0;
        let buttons = Buttons {
            left: held(LEFT),
            right: held(RIGHT),
            fire: held(FIRE),
            coin: held(COIN),
            start: [held(START1), held(START2)],
        };
        let controls = self.world.panel.read(buttons);
        self.world.tick(controls);
        if self.world.bang != 0 {
            self.noise.explode();
        }
        let mut mix = [0i32; SAMPLES];
        for half in mix.chunks_mut(SAMPLES / 2) {
            self.world.play_sounds();
            self.synth.add(&self.world.voices(), half);
        }
        self.noise.add(&mut mix);
        let loudest = i32::from(i16::MAX);
        self.sound.iter_mut().zip(mix).for_each(|(s, m)| *s = m.clamp(-loudest, loudest) as i16);
    }

    /// The picture as it is now, `W` by `H`.
    pub fn picture(&mut self) -> &[u32] {
        self.pictures.draw(&self.world, &mut self.picture);
        &self.picture
    }

    /// The sound the last tick made.
    pub fn sound(&self) -> &[i16] {
        &self.sound
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Everyone in the picture. The ship and its twin are `native::SHIP` and
    /// `native::TWIN`.
    pub fn sprites(&self) -> &[Sprite] {
        &self.world.shown
    }

    /// The letter or mark in a cell of the picture, 28 by 36, and its colour.
    pub fn cell(&self, x: usize, y: usize) -> (u8, u8) {
        let at = Screen::place(x, y);
        (self.world.screen.tiles[at], self.world.screen.colours[at] & 0x3F)
    }

    /// One of the 8 by 8 letters and marks: 0-9 are its first ten, then A-Z.
    pub fn letter(&self, code: u8) -> [[bool; 8]; 8] {
        self.pictures.letter(code)
    }

    /// A 16 by 16 sprite piece: 0xFFRRGGBB, or 0 where nothing is drawn.
    pub fn sprite_picture(&self, code: u8, colour: u8) -> [u32; 256] {
        self.pictures.sprite(code, colour)
    }

    /// The same for an 8 by 8 tile.
    pub fn tile_picture(&self, code: u8, colour: u8) -> [u32; 64] {
        self.pictures.tile(code, colour)
    }

    /// How far the stars have moved, from 0 to 65534.
    pub fn stars(&self) -> i32 {
        self.world.stars_at
    }

    pub fn playing(&self) -> bool {
        self.world.mode == Mode::Playing
    }

    pub fn scores(&self) -> [u8; SCORES] {
        self.world.score_table()
    }

    /// Puts in a saved table, unless it is nonsense.
    pub fn set_scores(&mut self, table: &[u8]) {
        if good_table(table) {
            self.world.set_score_table(table);
        }
    }
}

/// Digits or blanks, then letters.
fn good_table(table: &[u8]) -> bool {
    table.len() == SCORES && table[..30].iter().all(|v| *v < 10 || *v == 0x24) && table[30..].iter().all(|v| *v < 0x30)
}

/// Puts in the coins and presses start, as a player would.
#[derive(Clone, Copy, Debug)]
pub struct Starter {
    players: u8,
    ticks: u32,
}

impl Starter {
    pub fn new(players: u8) -> Self {
        Self { players, ticks: 0 }
    }

    /// The buttons for this tick, or None once the game has begun (or, after
    /// ten seconds, given up).
    pub fn step(&mut self, playing: bool) -> Option<u8> {
        if playing || self.ticks > 600 {
            return None;
        }
        let t = self.ticks;
        self.ticks += 1;
        let coins = u32::from(self.players) * 30;
        Some(match t {
            _ if t < coins => if t % 30 < 8 { COIN } else { 0 },
            _ if t % 30 < 8 => if self.players > 1 { START2 } else { START1 },
            _ => 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_ships_come_with_later_extra_ones() {
        assert_eq!(options(1, 0), Options { spare: 2, extra: [2, 7], rank: 3 });
        assert_eq!(options(3, 1), Options { spare: 4, extra: [3, 12], rank: 0 });
    }

    #[test]
    fn nonsense_scores_are_refused() {
        assert!(good_table(&[0; SCORES]));
        assert!(!good_table(&[0; 10]));
        assert!(!good_table(&[0x77; SCORES]));
    }
}
