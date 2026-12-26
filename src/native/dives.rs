//! Who leaves the formation to dive at the ship, and when.
use super::*;

const BOMBING: usize = 0x0909;
const BOSS_PACES: usize = 0x0929;
const MOTH_PACES: usize = 0x08CD;
const BEE_PACES: usize = 0x08EB;
const ESCORTS: usize = 0x1D32;
const BOSS_WORTH: usize = 0x1D03;
const TRIO_WORTH: usize = 0x1B5F;
const TRIO_PATHS: usize = 0x1B65;

/// Where flight paths begin.
mod path {
    pub const BEE: u16 = 0x034F;
    pub const MOTH: u16 = 0x03A9;
    pub const BOSS: u16 = 0x0411;
    pub const BOSS_IN_DEMO: u16 = 0x00F1;
    pub const LONE_SHIP: u16 = 0x0444;
    pub const CAPTURE: u16 = 0x0454;
}

/// How a boss dives.
#[derive(Clone, Copy, PartialEq)]
enum Company {
    Two = 0,
    One = 1,
    None = 2,
}

impl World {
    /// The byte of `things` that the captor or the bee stands for.
    pub(super) fn state_of(&self, twice: u8) -> u8 {
        let thing = self.things[usize::from(twice / 2) % THINGS];
        if twice & 1 == 0 { thing.state as u8 } else { thing.link }
    }

    fn is_home(&self, i: usize) -> bool {
        self.things[i].state == State::Home
    }

    /// The fewer are left, the more they do.
    pub(super) fn pace_dives(&mut self) {
        let left = self.timers[2];
        if left < 0x3C {
            self.stage.divers = self.stage.late_divers;
        }
        let main = &self.tables.main;
        let by_alive = |table: usize, pace: u8| main[table + 4 * usize::from(pace) + usize::from(self.alive / 10)];
        let by_time = |table: usize, pace: u8| {
            main[table + 3 * usize::from(pace) + usize::from(left < 0x28) + usize::from(left == 0)]
        };
        self.bomb_bits = by_alive(BOMBING, self.stage.bombing);
        if self.nonstop {
            self.dive_waits = [2; 3];
            self.cues[cue::PULSE] = 0;
            return;
        }
        self.dive_waits = [
            by_alive(BOSS_PACES, self.stage.boss_pace),
            by_time(MOTH_PACES, self.stage.moth_pace),
            by_time(BEE_PACES, self.stage.bee_pace),
        ];
    }

    /// One leaves its place on a flight path.
    fn begin_dive(&mut self, who: usize, mirrored: bool, path: u16) {
        let Some(slot) = self.flights.iter().position(|f| !f.flying) else { return };
        let sprite = self.sprites[who];
        let half = |odd: bool| if odd { 0x80 } else { 0 };
        self.flights[slot] = Flight {
            flying: true,
            mirrored,
            homing: false,
            levelling: false,
            who,
            y: u16::from(((sprite.y >> 1) as u8).wrapping_add(0x50).wrapping_neg()) << 8 | half(sprite.y & 1 == 0),
            x: u16::from(sprite.x >> 1) << 8 | half(sprite.x & 1 != 0),
            angle: 0x100,
            path,
            left: 1,
            bomb_wait: 0x1E,
            bomb_bits: if self.enemies_on { self.bomb_bits } else { 0 },
            ..self.flights[slot]
        };
        self.things[who] = Thing { state: State::Diving, link: (slot * FLIGHT_STEP) as u8 };
    }

    /// Those on the right side of a pair of places turn the other way.
    fn dive(&mut self, who: usize, path: u16) {
        self.begin_dive(who, who & 1 != 0, path);
    }

    pub(super) fn launch_dives(&mut self) {
        if self.enemies_on && (!self.jobs.firing || self.jobs.rescue) {
            return;
        }
        if let Some(launch) = self.launches.iter_mut().find_map(Option::take) {
            let who = usize::from(launch.who & 0x7F) / 2;
            if self.is_home(who) {
                self.begin_dive(who, launch.who & 0x80 != 0, launch.path);
                self.cues[cue::DIVE] = 1;
            }
            return;
        }
        if self.ticks & 15 != 0 {
            return;
        }
        for kind in 0..3 {
            self.dive_timers[kind] = self.dive_timers[kind].wrapping_sub(1);
            if self.dive_timers[kind] != 0 {
                continue;
            }
            if self.flying >= self.stage.divers {
                self.dive_timers[kind] = 1;
                return;
            }
            self.dive_timers[kind] = self.dive_waits[kind];
            match kind {
                0 => self.launch_boss(),
                1 => self.launch_one(MOTHS, path::MOTH),
                _ => self.launch_one(BEES, path::BEE),
            }
            return;
        }
    }

    fn launch_one(&mut self, mut among: std::ops::Range<usize>, path: u16) {
        let bee = usize::from(self.player.bee);
        if let Some(i) = among.find(|i| self.is_home(*i) && 2 * i != bee) {
            self.cues[cue::DIVE] = self.player.bee;
            self.dive(i, path);
        }
    }

    fn launch_boss(&mut self) {
        if !self.player.no_capture {
            self.player.boss_dives = self.player.boss_dives.wrapping_add(1);
            // Every other one tries the beam.
            if self.player.boss_dives & 1 == 0 {
                if let Some(boss) = BOSSES.into_iter().find(|b| self.is_home(*b)) {
                    self.player.no_capture = true;
                    self.player.captor = 2 * boss as u8;
                    self.send_boss(boss, Company::None, path::CAPTURE, &[]);
                }
                return;
            }
        }
        let escorts: [usize; 6] = std::array::from_fn(|i| usize::from(self.tables.main[ESCORTS + i]) / 2);
        let bee = usize::from(self.player.bee);
        let free = escorts.map(|e| self.is_home(e) && 2 * e != bee);
        let usual = if self.enemies_on { path::BOSS } else { path::BOSS_IN_DEMO };
        for company in [Company::Two, Company::One] {
            for turn in (1..=4).rev() {
                // The three moths under this boss.
                let near: Vec<usize> = (turn - 1..=turn + 1).rev().filter(|e| free[*e]).map(|e| escorts[e]).collect();
                let boss = BOSSES.start + (if turn & 2 != 0 { turn ^ 1 } else { turn } & 3);
                let wanted = if company == Company::Two { 2 } else { 1 };
                if near.len() >= wanted && self.is_home(boss) {
                    return self.send_boss(boss, company, usual, &near[..wanted]);
                }
            }
        }
        if let Some(boss) = BOSSES.into_iter().find(|b| self.is_home(*b)) {
            self.send_boss(boss, Company::None, usual, &[]);
        } else if let Some(ship) = CAPTURED.into_iter().find(|s| self.is_home(*s)) {
            self.dive(ship, path::LONE_SHIP);
        }
    }

    fn send_boss(&mut self, boss: usize, company: Company, path: u16, escorts: &[usize]) {
        let turn = if boss & 1 != 0 { 0x80 } else { 0 };
        let launch = |who: usize| Some(Launch { who: (2 * who as u8) | turn, path });
        self.launches[0] = launch(boss);
        let worth = BOSS_WORTH + 2 * company as usize;
        self.player.boss_worth[boss & 3] = [self.tables.main[worth], self.tables.main[worth + 1]];
        for (slot, escort) in self.launches[1..].iter_mut().zip(escorts) {
            *slot = launch(*escort);
        }
        let ship = boss & 3;
        if self.is_home(ship) {
            if let Some(slot) = self.launches[1..].iter_mut().find(|l| l.is_none()) {
                *slot = launch(ship);
            }
        }
    }

    /// With few enemies left, one of them flashes and splits in three.
    pub(super) fn bonus_bee(&mut self) {
        if self.alive >= self.stage.bonus_bee_below {
            return;
        }
        if self.player.bee_wait == 0 {
            let Some(i) = BEES.chain(MOTHS).find(|i| self.is_home(*i)) else { return };
            self.player.bee_wait = 0xC0;
            self.player.bee = 2 * i as u8;
            let kind = (self.player.stage >> 2) % 3 + 4;
            self.player.bee_colours = [self.sprites[i].colour, kind];
            self.cues[cue::BONUS_BEE] = kind;
            return;
        }
        let bee = usize::from(self.player.bee / 2);
        let home = self.state_of(self.player.bee) == State::Home as u8;
        let wait = self.player.bee_wait.wrapping_add(1);
        let [usual, special] = self.player.bee_colours;
        if wait != 0 {
            self.player.bee_wait = wait;
            if home {
                self.sprites[bee].colour = if wait & 0x10 != 0 { special } else { usual };
            } else {
                self.jobs.bonus_bee = false;
            }
            return;
        }
        if !self.jobs.firing {
            self.player.bee_wait = 0xE0;
            return;
        }
        if home && self.notices[bee] & 0x80 == 0 {
            let kind = usize::from(special - 4);
            let main = &self.tables.main;
            self.trio = [3, main[TRIO_WORTH + 2 * kind], main[TRIO_WORTH + 2 * kind + 1]];
            let path = Tables::word(main, TRIO_PATHS + 2 * kind) as u16;
            let look = std::mem::replace(&mut self.sprites[bee].code, 0x56 + 8 * kind as u8);
            self.player.bee_colours[0] = look & 0xF8 | usual & 7;
            self.dive(bee, path);
        }
        self.jobs.bonus_bee = false;
    }
}
