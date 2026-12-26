//! The enemies in their rows, and what each thing on the screen looks like.
use super::*;

/// Steps in from the middle to where each line stands, and which lines take
/// the first steps of a breath.
const STARTS: usize = 0x1321;
const MASKS: usize = 0x1E6A;
const SWAY: u8 = 0x20;

impl World {
    /// The row and column of an enemy's place.
    pub(super) fn home_of(&self, who: usize) -> (usize, usize) {
        let at = 0x100 + 2 * who;
        (usize::from(self.tables.main[at] - 0x14) / 2, usize::from(self.tables.main[at + 1]) / 2)
    }

    /// Everyone's places, with the formation this far up from them.
    pub(super) fn place_formation(&mut self, up: u8) {
        let start = |i: usize| self.tables.main[STARTS + i];
        self.columns = std::array::from_fn(|i| Line { at: u16::from(start(i)), shift: 0, start: start(i) });
        self.rows = std::array::from_fn(|i| {
            let y = !start(10 + i).wrapping_add(up).wrapping_add(0x4F);
            Line { at: u16::from(y) << 1, shift: 0, start: start(10 + i) }
        });
        self.breath = 0;
    }

    /// From side to side while the waves come in.
    pub(super) fn sway(&mut self) {
        if self.ticks & 3 != 1 {
            return;
        }
        if self.alive == 0 && !self.jobs.waves {
            self.jobs.swaying = false;
            return;
        }
        let by = if self.breath == 0 { 1 } else { -1 };
        self.columns.iter_mut().for_each(|c| shift(c, by));
        let aside = self.columns[0].shift;
        if self.player.sway_ends && aside == 0 {
            self.breath = 0;
            self.jobs.swaying = false;
            self.jobs.breathing = true;
            self.cues[cue::PULSE] = 1;
        } else if aside == SWAY {
            self.breath = 1;
        } else if aside == SWAY.wrapping_neg() {
            self.breath = 0;
        }
    }

    /// In and out, once the waves are in.
    pub(super) fn breathe(&mut self) {
        if self.ticks & 3 != 0 {
            return;
        }
        // Counts 32 steps out, then with the high bit 32 back.
        let before = self.breath;
        let back = before & 0x80 != 0;
        self.breath = if back { before - 1 } else { before + 1 };
        match before {
            0x1F => self.breath |= 0x80,
            0x81 => self.breath &= 0x7F,
            _ => {}
        }
        self.breath_way = if back { 0xFF } else { 1 };
        if before & 7 == 0 {
            let from = MASKS + 2 * usize::from(self.breath & 0x18);
            self.masks.copy_from_slice(&self.tables.main[from..from + 16]);
        }
        let out: i16 = if back { 1 } else { -1 };
        let lines = self.columns.iter_mut().chain(&mut self.rows).zip(&mut self.masks);
        for (i, (line, mask)) in lines.enumerate() {
            let moves = *mask & 1 != 0;
            *mask = mask.rotate_right(1);
            if moves {
                shift(line, if i < 5 { out } else { -out });
            }
        }
    }

    /// Up and off the screen, or back, between two players' turns.
    pub(super) fn march(&mut self) {
        if self.march & 0x7F == 0x7E {
            self.jobs.marching = false;
            return;
        }
        let down = self.march & 0x80 != 0;
        self.march = self.march.wrapping_add(1);
        for row in &mut self.rows {
            row.at = row.at.wrapping_add_signed(if down { 1 } else { -1 }) & 0x1FF;
        }
        let ticks = self.ticks & 0xFC;
        self.animate(ticks + 1);
        self.animate(ticks + 3);
    }

    /// Half of all the things on odd ticks, and they are counted.
    pub(super) fn animate(&mut self, ticks: u8) {
        match ticks & 3 {
            0 => {}
            2 => self.alive = std::mem::take(&mut self.alive_now),
            odd => {
                for i in (usize::from(odd) / 2..THINGS).step_by(2) {
                    if self.animate_one(i) {
                        self.alive_now = self.alive_now.wrapping_add(1);
                    }
                }
            }
        }
    }

    /// Gives whether it counts as an enemy alive.
    fn animate_one(&mut self, i: usize) -> bool {
        match self.things[i].state {
            State::Gone | State::Freed => false,
            State::Home => {
                let beat = self.clocks[1] >> 1 & 1;
                self.sprites[i].code = self.sprites[i].code & 0xFE | beat;
                if self.enemies_on {
                    self.stand(i);
                }
                true
            }
            State::Turning => {
                self.turn_upright(i);
                self.stand(i);
                true
            }
            State::Diving => {
                let (row, column) = self.home_of(i);
                let f = &mut self.flights[self.things[i].flight()];
                (f.drift_x, f.drift_y) = (self.columns[column].shift, self.rows[row].shift);
                true
            }
            State::Coming => {
                self.things[i].state = State::Arriving;
                true
            }
            State::Arriving | State::Missile => self.keep_in_sight(i),
            State::Exploding => {
                self.explode(i);
                false
            }
            State::Worth => {
                self.things[i].link = self.things[i].link.wrapping_sub(1);
                if self.things[i].link == 0 {
                    self.sprites[i].hide();
                    self.things[i].state = State::Gone;
                }
                false
            }
            State::ShipExploding => {
                let left = self.things[i].link.wrapping_sub(1);
                if left == 0 {
                    self.sprites[i].hide();
                    self.things[i].state = State::Gone;
                } else {
                    self.things[i].link = left;
                    if left & 3 == 0 {
                        self.sprites[i].code = self.sprites[i].code.wrapping_add(4);
                    }
                }
                false
            }
        }
    }

    fn stand(&mut self, i: usize) {
        let (row, column) = self.home_of(i);
        self.sprites[i].x = self.columns[column].at as u8;
        self.sprites[i].y = self.rows[row].at;
    }

    fn turn_upright(&mut self, i: usize) {
        let sprite = &mut self.sprites[i];
        if sprite.flags & 1 != 0 {
            if sprite.code & 7 == 0 {
                sprite.flags &= !1;
            } else {
                sprite.code -= 1;
            }
        } else if sprite.code & 7 == 6 {
            self.things[i].state = State::Home;
        } else {
            sprite.code = sprite.code.wrapping_add(1);
        }
    }

    /// What leaves the picture is gone.
    fn keep_in_sight(&mut self, i: usize) -> bool {
        let shown = self.shown[i];
        let missile = self.things[i].state == State::Missile;
        if shown.x < 0xF4 && (0x0B..0xA5).contains(&(shown.y >> 1)) {
            return !missile;
        }
        if !missile {
            let f = &mut self.flights[self.things[i].flight()];
            (f.flying, f.mirrored, f.homing, f.levelling) = (false, false, false, false);
        }
        self.things[i].state = State::Gone;
        self.sprites[i].x = 0;
        false
    }

    /// `link` goes from 0x40 through the pictures of an explosion.
    fn explode(&mut self, i: usize) {
        let sprite = &mut self.sprites[i];
        if self.things[i].link != 0x45 {
            self.things[i].link += 1;
            let mut picture = self.things[i].link;
            if picture == 0x45 {
                picture = 0x48;
            }
            if picture == 0x44 {
                // The last ones are twice the size.
                sprite.x = sprite.x.wrapping_sub(8);
                sprite.move_y(-8);
                sprite.flags = TALL_AND_WIDE;
            }
            sprite.code = picture;
            return;
        }
        let worth = self.notices[i];
        if worth == 1 {
            sprite.hide();
            self.things[i].state = State::Gone;
            return;
        }
        sprite.code = worth;
        if worth >= 0x37 {
            sprite.colour = if worth >= 0x3A { 14 } else { 13 };
        }
        sprite.flags = WIDE;
        if worth < 0x3B {
            sprite.flags = 0;
            sprite.x = sprite.x.wrapping_add(8);
        }
        sprite.move_y(8);
        self.things[i] = Thing { state: State::Worth, link: 0x13 };
    }

    /// Enemies that were hit begin to explode.
    pub(super) fn take_hits(&mut self) {
        for i in ENEMIES {
            if self.notices[i] & 0x80 != 0 {
                self.notices[i] &= 0x7F;
                self.things[i] = Thing { state: State::Exploding, link: 0x40 };
                self.sprites[i].colour = 10;
            }
        }
    }
}

fn shift(line: &mut Line, by: i16) {
    line.shift = line.shift.wrapping_add(by as u8);
    line.at = line.at.wrapping_add_signed(by) & 0x1FF;
}
