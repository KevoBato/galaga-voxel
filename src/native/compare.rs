//! For checking the game against the arcade's own program, which the old core
//! in `core/` runs: the same things, where that program keeps them.
use std::ptr::NonNull;

use super::panel::Controls;
use super::synth::Voice;
use super::*;
use crate::rom::SIZE;

#[repr(C)]
struct Gx {
    _private: [u8; 0],
}

extern "C" {
    fn gx_new(roms: *const u8, dswa: u8, dswb: u8) -> *mut Gx;
    fn gx_free(x: *mut Gx);
    fn gx_frame(x: *mut Gx, in0: u8, in1: u8);
    fn gx_draw(x: *mut Gx) -> *const u32;
    fn gx_audio(x: *const Gx) -> *const i16;
    fn gx_peek(x: *const Gx, addr: u16) -> u8;
    fn gx_poke(x: *mut Gx, addr: u16, value: u8);
    fn gx_star_origin(x: *const Gx) -> i32;
    fn gx_still(x: *mut Gx);
    fn gx_rolls(x: *mut Gx, all: *const u8, count: i32);
    fn gx_begin(x: *mut Gx, c: i32);
    fn gx_next(x: *mut Gx, c: i32) -> i32;
    fn gx_onward(x: *mut Gx) -> i32;
    fn gx_panel(x: *mut Gx, credits: u8, one: u8, two: u8) -> i32;
    fn gx_sound_step(x: *mut Gx) -> i32;
    fn gx_voice(x: *const Gx, reg: i32) -> u8;
}

/// The old core. Only one may be used at a time.
pub struct Machine(NonNull<Gx>);

const MAIN: i32 = 0;
const SUB: i32 = 1;

// SAFETY: plain calls into the core, which is alive until `drop`.
impl Machine {
    pub fn new(roms: &Roms, dswa: u8, dswb: u8) -> Self {
        assert_eq!(roms.0.len(), SIZE);
        Self(NonNull::new(unsafe { gx_new(roms.0.as_ptr(), dswa, dswb) }).unwrap())
    }

    /// A tick with the board's own timing. The switches are active low.
    pub fn frame(&mut self, in0: u8, in1: u8) {
        unsafe { gx_frame(self.0.as_ptr(), in0, in1) }
    }

    pub fn sound(&self) -> &[i16] {
        unsafe { std::slice::from_raw_parts(gx_audio(self.0.as_ptr()), 792) }
    }

    pub fn picture(&mut self) -> &[u32] {
        unsafe { std::slice::from_raw_parts(gx_draw(self.0.as_ptr()), 224 * 288) }
    }

    pub fn peek(&self, at: u16) -> u8 {
        unsafe { gx_peek(self.0.as_ptr(), at) }
    }

    pub fn poke(&mut self, at: u16, value: u8) {
        unsafe { gx_poke(self.0.as_ptr(), at, value) }
    }

    pub fn stars_at(&self) -> i32 {
        unsafe { gx_star_origin(self.0.as_ptr()) }
    }

    /// From here on only `tick` works.
    pub fn hold_still(&mut self) {
        unsafe { gx_still(self.0.as_ptr()) }
    }

    /// A tick with its routines one after another, in the game's order.
    /// `rolls` is what chance gave the game in the same tick.
    /// Gives whether the ship's explosion was started.
    pub fn tick(&mut self, rolls: &[u8], c: Controls) -> bool {
        let x = self.0.as_ptr();
        // Here the program would hold up everything until all have landed.
        // The game only holds up its demo.
        let held = self.peek(0x9002) == 1 && matches!(self.peek(0x9203), 8 | 10) && self.peek(0x9287) != 0;
        if held {
            self.poke(0x9002, 0);
        }
        let bang = unsafe {
            gx_rolls(x, rolls.as_ptr(), rolls.len() as i32);
            let run_to = |cpu: i32, next: &mut i32, end: i32| {
                while *next != -1 && *next < end {
                    *next = gx_next(x, cpu);
                    assert_ne!(*next, -2, "the core is stuck");
                }
            };
            gx_begin(x, SUB);
            let mut sub = gx_next(x, SUB);
            run_to(SUB, &mut sub, 2);
            gx_begin(x, MAIN);
            let mut main = gx_next(x, MAIN);
            run_to(MAIN, &mut main, 4);
            run_to(SUB, &mut sub, 4);
            run_to(MAIN, &mut main, 0x0C);
            run_to(SUB, &mut sub, 5);
            run_to(MAIN, &mut main, i32::MAX);
            run_to(SUB, &mut sub, i32::MAX);
            let credits = ((c.credits / 10) << 4) | (c.credits % 10);
            let panel = 0xC0
                | if c.stick.left { 0 } else { 8 }
                | if c.stick.right { 0 } else { 2 }
                | if c.fire { 0 } else { 0x10 };
            let bang = gx_panel(x, credits, panel, panel);
            gx_onward(x);
            bang != 0
        };
        if held {
            self.poke(0x9002, 1);
        }
        bang
    }

    pub fn play_sounds(&mut self) {
        assert_eq!(unsafe { gx_sound_step(self.0.as_ptr()) }, 1);
    }

    /// The voices, but for the waves of silent ones.
    pub fn voices(&self) -> [Voice; 3] {
        let reg = |r: i32| u16::from(unsafe { gx_voice(self.0.as_ptr(), r) } & 15);
        [(0x11, 0x05), (0x16, 0x0A), (0x1B, 0x0F)].map(|(at, wave)| Voice {
            pitch: (0..4).fold(0, |v, i| v | reg(at + i) << (4 * i)),
            volume: reg(at + 4) as u8,
            wave: reg(wave) as u8 & 7,
        })
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        unsafe { gx_free(self.0.as_ptr()) }
    }
}

struct Memory(Vec<(u16, u8)>);

impl Memory {
    fn byte(&mut self, at: u16, v: impl Into<u8>) {
        self.0.push((at, v.into()));
    }

    fn word(&mut self, at: u16, v: u16) {
        self.byte(at, v as u8);
        self.byte(at + 1, (v >> 8) as u8);
    }

    fn sprites(&mut self, sprites: &[Sprite], shown: u16) {
        for (i, s) in sprites.iter().enumerate() {
            let at = shown + 2 * i as u16;
            self.byte(0x8B00 + at, s.code);
            self.byte(0x8B01 + at, s.colour);
            self.byte(0x9300 + at, s.x);
            self.byte(0x9301 + at, s.y as u8);
            self.byte(0x9B00 + at, s.flags);
            self.byte(0x9B01 + at, (s.y >> 8) as u8);
        }
    }

    fn player(&mut self, at: u16, p: &Player) {
        let hits = p.hits.to_le_bytes();
        let shots = p.shots.to_le_bytes();
        if p.wave_at > 0 {
            self.word(at + 2, 0x8920 + p.wave_at as u16);
        }
        for (i, v) in [
            (0x00, p.ships), (0x01, p.stage), (0x04, p.sway_ends.into()), (0x05, p.stage_kind), (0x06, p.wave),
            (0x07, p.double.into()), (0x08, p.captor), (0x09, p.captor_flight), (0x0A, p.beam_pause),
            (0x0B, p.no_capture.into()), (0x0C, p.boss_dives), (0x0D, p.bee), (0x0E, p.bee_colours[0]),
            (0x0F, p.bee_colours[1]), (0x1E, p.next_ship), (0x1F, p.saved_wait), (0x20, p.number), (0x21, p.bee_wait),
            (0x22, p.launching.into()), (0x23, p.saved_count), (0x24, hits[0]), (0x25, hits[1]), (0x26, shots[0]),
            (0x27, shots[1]), (0x28, p.saved_pulse),
        ] {
            self.byte(at + i, v);
        }
        p.boss_worth.iter().flatten().enumerate().for_each(|(i, v)| self.byte(at + 0x10 + i as u16, *v));
    }

    fn jobs(&mut self, at: u16, j: &Jobs) {
        for (i, on) in [
            (0x02, j.demo), (0x03, j.demo_ship), (0x04, j.bonus_bee), (0x05, j.pacing), (0x08, j.waves),
            (0x09, j.breathing), (0x0A, j.swaying), (0x0B, j.hits), (0x0E, j.marching), (0x10, j.dives),
            (0x11, j.captured), (0x12, j.stars), (0x14, j.steering), (0x15, j.firing), (0x18, j.beam),
            (0x19, j.beam_aim), (0x1C, j.pulling), (0x1D, j.rescue),
        ] {
            self.byte(at + i, on);
        }
    }

    fn flight(&mut self, at: u16, f: &Flight) {
        self.byte(at + 0x13, u8::from(f.flying) | u8::from(f.mirrored) << 7 | u8::from(f.homing) << 6 | u8::from(f.levelling) << 5);
        if !f.flying {
            return;
        }
        self.word(at, f.y);
        self.word(at + 2, f.x);
        self.word(at + 4, f.angle);
        self.word(at + 8, f.path);
        for (i, v) in [
            (0x06, f.to_y), (0x07, f.to_x), (0x0A, f.speeds[0]), (0x0B, f.speeds[1]), (0x0C, f.turn), (0x0D, f.left),
            (0x0E, f.bomb_wait), (0x0F, f.bomb_bits), (0x10, 2 * f.who as u8), (0x11, f.drift_x), (0x12, f.drift_y),
        ] {
            self.byte(at + i, v);
        }
    }
}

impl World {
    /// All that the program keeps, by its address.
    pub fn as_memory(&self) -> Vec<(u16, u8)> {
        let mut m = Memory(Vec::with_capacity(5000));
        for i in 0..0x400 {
            m.byte(0x8000 + i, self.screen.tiles[usize::from(i)]);
            m.byte(0x8400 + i, self.screen.colours[usize::from(i)]);
        }
        for (i, thing) in self.things.iter().enumerate() {
            m.byte(0x8800 + 2 * i as u16, thing.state as u8);
            m.byte(0x8801 + 2 * i as u16, thing.link);
        }
        for (i, best) in self.best.iter().enumerate() {
            let i = i as u16;
            screen::digits(best.score).iter().take(6).zip(0..).for_each(|(d, k)| m.byte(0x8A20 + 6 * i + k, *d));
            best.name.iter().zip(0..).for_each(|(c, k)| m.byte(0x8A3E + 3 * i + k, *c));
        }
        m.sprites(&self.sprites, 0);
        m.sprites(&self.shown, 0x80);
        self.flights.iter().zip(0..).for_each(|(f, i)| m.flight(0x9100 + 20 * i, f));
        for (i, line) in self.columns.iter().chain(&self.rows).enumerate() {
            let at = 2 * i as u16;
            if i < 10 {
                m.byte(0x9800 + at, line.at as u8);
            } else {
                m.word(0x9800 + at, line.at);
            }
            m.byte(0x9900 + at, line.shift);
            m.byte(0x9901 + at, line.start);
        }
        m.jobs(0x9000, &self.jobs);
        m.jobs(0x98E0, &self.other_jobs);
        m.byte(0x9025, self.ship_hits);
        m.player(0x9820, &self.player);
        m.player(0x9860, &self.other);
        self.notices.iter().zip(0..).for_each(|(n, i)| m.byte(0x9200 + 2 * i, *n));
        let s = &self.stage;
        let v = &self.star_speed;
        let c = &self.capture;
        for (at, v) in [
            (0x9201, self.mode as u8), (0x9203, self.demo_step), (0x9205, self.demo_line), (0x9207, self.demo_wait),
            (0x9209, self.demo_target), (0x920D, c.done.into()), (0x920F, self.breath), (0x9211, self.breath_way),
            (0x9213, self.restart), (0x9284, self.group_bonus[0]), (0x9285, self.group_bonus[1]),
            (0x9286, self.flying_now), (0x9287, self.flying), (0x9288, self.group_hits), (0x928A, c.x),
            (0x928B, c.step), (0x928C, c.wait), (0x928E, c.docked.into()), (0x92A0, self.ticks),
            (0x92A1, self.clocks[0]), (0x92A2, self.clocks[1]), (0x92A3, self.half_step.into()),
            (0x92A4, self.shot_ways[0]), (0x92A5, self.shot_ways[1]), (0x92A6, self.alive_now), (0x92A7, self.alive),
            (0x92A8, self.group_left), (0x92C8, self.bomb_bits), (0x99B3, self.two_players.into()),
            (0x99B4, self.march), (0x99B0, self.trio[0]), (0x99B1, self.trio[1]), (0x99B2, self.trio[2]), (0x99B8, ((self.credits_seen / 10) << 4) | (self.credits_seen % 10)),
            (0x99B9, v.ship_shown.into()), (0x99BA, v.backward.into()), (0x99BB, v.most), (0x99BC, v.now),
            (0x99BD, v.rest), (0x99BE, v.pace), (0x99C0, s.bombing), (0x99C1, s.boss_pace), (0x99C2, s.moth_pace),
            (0x99C3, s.bee_pace), (0x99C4, s.divers), (0x99C5, s.late_divers), (0x99C6, s.beam_pause),
            (0x99C7, s.nonstop_below), (0x99C8, s.loops[0]), (0x99C9, s.loops[1]),
            (0x99CA, s.bonus_bee_below), (0x9A79, self.coins_heard), (0x92AA, self.nonstop.into()),
        ] {
            m.byte(at, v);
        }
        for i in 0..16u16 {
            m.byte(0x9290 + i, self.worth[usize::from(i)]);
        }
        self.timers.iter().zip(0..).for_each(|(t, i)| m.byte(0x92AC + i, *t));
        for i in 0..3u16 {
            m.byte(0x92C0 + i, self.dive_timers[usize::from(i)]);
            m.byte(0x92C4 + i, self.dive_waits[usize::from(i)]);
        }
        for (launch, i) in self.launches.iter().zip(0..) {
            m.byte(0x92CA + 3 * i, launch.map_or(0xFF, |l| l.who));
            if let Some(launch) = launch {
                m.word(0x92CB + 3 * i, launch.path);
            }
        }
        (0..24u16).for_each(|i| m.byte(0x9AA0 + i, self.cues[usize::from(i)]));
        let used = self.wave_list.iter().position(|v| *v == waves::END).unwrap_or(0);
        self.wave_list[..used].iter().zip(0x8920..).for_each(|(v, at)| m.byte(at, *v));
        m.0
    }

    /// Takes over what the program counts from its start, and its luck.
    /// What the self-test left in the rest of its memory is wiped.
    pub fn begin_like(&mut self, machine: &mut Machine) {
        self.ticks = machine.peek(0x92A0);
        self.clocks = [machine.peek(0x92A1), machine.peek(0x92A2)];
        self.stars_at = machine.stars_at();
        self.as_memory().into_iter().filter(|(at, _)| *at >= 0x8800).for_each(|(at, v)| machine.poke(at, v));
    }
}
