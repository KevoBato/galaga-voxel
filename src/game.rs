//! The arcade machine: the C core in `core/`, and what this game does
//! around it (skipping the self-test, high scores, putting in coins).
use std::ptr::NonNull;

use crate::rom::{Roms, SIZE};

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
const SCORES_AT: u16 = 0x8A20;
/// The top of the screen's HIGH SCORE, lowest digit first.
const TOP_SCORE_AT: u16 = 0x83ED;
/// 0 while it tests itself, 1 for the title and demo, 2 with a coin in, 3 in
/// a game.
const STATE_AT: u16 = 0x9201;

#[repr(C)]
struct Gx {
    _private: [u8; 0],
}

extern "C" {
    fn gx_new(roms: *const u8, dswa: u8, dswb: u8) -> *mut Gx;
    fn gx_free(x: *mut Gx);
    fn gx_restart(x: *mut Gx);
    fn gx_frame(x: *mut Gx, in0: u8, in1: u8);
    fn gx_switches(x: *mut Gx, dswa: u8, dswb: u8);
    fn gx_draw(x: *mut Gx) -> *const u32;
    fn gx_audio(x: *const Gx) -> *const i16;
    fn gx_peek(x: *const Gx, addr: u16) -> u8;
    fn gx_poke(x: *mut Gx, addr: u16, value: u8);
    fn gx_tile(x: *const Gx, code: i32) -> *const u8;
    fn gx_sprite_rgb(x: *const Gx, code: i32, colour: i32, out: *mut u32);
    fn gx_tile_rgb(x: *const Gx, code: i32, colour: i32, out: *mut u32);
    fn gx_latch(x: *const Gx, n: i32) -> u8;
    fn gx_star_origin(x: *const Gx) -> i32;
    fn gx_unported(x: *const Gx) -> u16;
}

/// Lives as the cabinet's switch gives them, and difficulties, easiest first.
pub const LIVES: [(u8, u8); 4] = [(2, 0x00), (3, 0x80), (4, 0x40), (5, 0xC0)];
pub const DIFFICULTIES: [(&str, u8); 4] = [("EASY", 3), ("MEDIUM", 0), ("HARD", 1), ("HARDEST", 2)];

/// The cabinet's switches for places in `LIVES` and `DIFFICULTIES`.
fn switches(lives: usize, difficulty: usize) -> (u8, u8) {
    (0xF4 | DIFFICULTIES[difficulty].1, 0x17 | LIVES[lives].1)
}

/// Only one may run at a time (see `core/glue.h`).
pub struct Game {
    core: NonNull<Gx>,
    /// The switches were changed since it was switched on, when it reads them.
    stale: bool,
}

// SAFETY: these are plain calls into the core. `core` is alive from
// `power_on` to `drop`, and the core keeps no state outside it.
impl Game {
    /// A machine just switched on, at the start of its self-test.
    pub fn power_on(roms: &Roms, lives: usize, difficulty: usize) -> Self {
        assert_eq!(roms.0.len(), SIZE);
        let (a, b) = switches(lives, difficulty);
        let x = unsafe { gx_new(roms.0.as_ptr(), a, b) };
        Self { core: NonNull::new(x).expect("enough memory for the game"), stale: false }
    }

    /// A machine at its title screen, past the self-test.
    pub fn new(roms: &Roms, lives: usize, difficulty: usize) -> Self {
        let mut game = Self::power_on(roms, lives, difficulty);
        game.pass_self_test();
        game
    }

    fn pass_self_test(&mut self) {
        for _ in 0..3000 {
            self.tick(0);
            if self.table_is_fresh() {
                break;
            }
        }
    }

    /// Off and on again, to the title screen, with the scores kept. Takes
    /// about a tenth of a second.
    pub fn restart(&mut self) {
        let scores = self.scores();
        unsafe { gx_restart(self.core.as_ptr()) };
        self.stale = false;
        self.pass_self_test();
        self.set_scores(&scores);
    }

    /// True when a restart is needed for the new lives and difficulty.
    pub fn is_stale(&self) -> bool {
        self.stale
    }

    pub fn set_switches(&mut self, lives: usize, difficulty: usize) {
        let (a, b) = switches(lives, difficulty);
        self.stale = true;
        unsafe { gx_switches(self.core.as_ptr(), a, b) }
    }

    /// Runs one tick with these buttons held.
    pub fn tick(&mut self, buttons: u8) {
        // Both players' controls: the machine takes turns with one set.
        let press = |port: u8, button: u8, bits: u8| if buttons & button != 0 { port & !bits } else { port };
        let in0 = press(press(0xFF, LEFT, 0x88), RIGHT, 0x22);
        let in1 = press(press(press(press(0xFF, FIRE, 0x03), START1, 0x04), START2, 0x08), COIN, 0x10);
        unsafe { gx_frame(self.core.as_ptr(), in0, in1) }
    }

    /// The picture as it is now, `W` by `H`.
    pub fn picture(&mut self) -> &[u32] {
        unsafe { std::slice::from_raw_parts(gx_draw(self.core.as_ptr()), W * H) }
    }

    /// The sound the last tick made.
    pub fn sound(&self) -> &[i16] {
        unsafe { std::slice::from_raw_parts(gx_audio(self.core.as_ptr()), SAMPLES) }
    }

    /// A byte of the machine's memory, from $8000 to $9FFF.
    pub fn peek(&self, at: u16) -> u8 {
        unsafe { gx_peek(self.core.as_ptr(), at) }
    }

    fn poke(&mut self, at: u16, value: u8) {
        unsafe { gx_poke(self.core.as_ptr(), at, value) }
    }

    /// One of the 8 by 8 letters and marks: 0-9 are its first ten, then A-Z.
    pub fn letter(&self, code: u8) -> [[bool; 8]; 8] {
        let pens = unsafe { std::slice::from_raw_parts(gx_tile(self.core.as_ptr(), i32::from(code)), 64) };
        std::array::from_fn(|y| std::array::from_fn(|x| pens[y * 8 + x] != 0))
    }

    /// A 16 by 16 sprite piece: 0xFFRRGGBB, or 0 where nothing is drawn.
    pub fn sprite_picture(&self, code: u8, colour: u8) -> [u32; 256] {
        let mut out = [0; 256];
        unsafe { gx_sprite_rgb(self.core.as_ptr(), i32::from(code), i32::from(colour), out.as_mut_ptr()) };
        out
    }

    /// The same for an 8 by 8 tile.
    pub fn tile_picture(&self, code: u8, colour: u8) -> [u32; 64] {
        let mut out = [0; 64];
        unsafe { gx_tile_rgb(self.core.as_ptr(), i32::from(code), i32::from(colour), out.as_mut_ptr()) };
        out
    }

    /// Whether the picture is turned round, for a second player across a table.
    pub fn turned(&self) -> bool {
        unsafe { gx_latch(self.core.as_ptr(), 7) != 0 }
    }

    /// How far the stars have moved (0 to 65534), or None while they are off.
    pub fn stars(&self) -> Option<i32> {
        unsafe { (gx_latch(self.core.as_ptr(), 5) != 0).then(|| gx_star_origin(self.core.as_ptr())) }
    }

    /// Where the program went that the core lacks: always None, we hope.
    pub fn lost_at(&self) -> Option<u16> {
        Some(unsafe { gx_unported(self.core.as_ptr()) }).filter(|at| *at != 0)
    }

    pub fn playing(&self) -> bool {
        self.peek(STATE_AT) == 3
    }

    pub fn scores(&self) -> [u8; SCORES] {
        std::array::from_fn(|i| self.peek(SCORES_AT + i as u16))
    }

    /// Puts in a saved table, unless it is nonsense.
    pub fn set_scores(&mut self, table: &[u8]) {
        if !good_table(table) {
            return;
        }
        for (i, v) in table.iter().enumerate() {
            self.poke(SCORES_AT + i as u16, *v);
        }
        for (i, v) in table[..6].iter().enumerate() {
            self.poke(TOP_SCORE_AT + i as u16, *v);
        }
    }

    /// The self-test is over and the table has its first scores.
    fn table_is_fresh(&self) -> bool {
        let table = self.scores();
        self.peek(STATE_AT) == 1
            && (0..6).all(|i| self.peek(TOP_SCORE_AT + i) == table[usize::from(i)])
            && table[30..].chunks(3).all(|name| name[1] == 0x2A && name[0] == name[2])
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        unsafe { gx_free(self.core.as_ptr()) }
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
    fn the_usual_switches_are_the_cabinets_own() {
        assert_eq!(switches(1, 0), (0xF7, 0x97));
    }

    #[test]
    fn nonsense_scores_are_refused() {
        assert!(good_table(&[0; SCORES]));
        assert!(!good_table(&[0; 10]));
        assert!(!good_table(&[0x77; SCORES]));
    }
}
