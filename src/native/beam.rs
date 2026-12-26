//! The boss's beam, the ship it takes, and getting that ship back.
use super::screen::text;
use super::*;

/// The pictures of the beam, a row of six for each step.
const BEAM: usize = 0x239B;
const CAUGHT: u8 = 0x40;
const HOLDING: u8 = 0x20;
const SHOT: u8 = 0x80;
/// Where a captor flies once it has the ship.
const TAKE_HOME: u16 = 0x046B;

impl World {
    fn captor_flight(&self) -> usize {
        usize::from(self.player.captor_flight) / FLIGHT_STEP
    }

    fn captor_dives(&self) -> bool {
        self.state_of(self.player.captor) == State::Diving as u8
    }

    /// The boss turns to face down, over the ship.
    pub(super) fn aim_beam(&mut self) {
        if !self.captor_dives() {
            self.jobs.beam_aim = false;
            self.player.no_capture = false;
            return;
        }
        let i = self.captor_flight();
        let f = &mut self.flights[i];
        if f.speeds[0] != 0 {
            return;
        }
        f.turn = if f.angle & 0x100 != 0 { 12u8.wrapping_neg() } else { 12 };
        if ((f.angle >> 1) as u8).wrapping_sub(0x78) >= 0x10 {
            return;
        }
        f.turn = 0;
        self.player.beam_pause = self.stage.beam_pause;
        self.jobs.beam_aim = false;
        self.jobs.beam = true;
        self.capture = Capture { x: self.capture.x, step: 0, wait: 1, pulling: true, done: false, docked: self.capture.docked };
    }

    fn beam_place(&self, row: u8) -> usize {
        let column = u16::from(self.capture.x.wrapping_neg().wrapping_add(0x10)) << 2 & 0x3E0;
        usize::from(column) + 0x14 + usize::from(row)
    }

    fn draw_beam(&mut self, row: u8, tiles: [u8; 6]) {
        let at = self.beam_place(row);
        for (i, tile) in tiles.into_iter().enumerate() {
            self.screen.put(at.wrapping_sub(screen::RIGHT * i), tile);
        }
    }

    fn end_beam(&mut self) {
        self.jobs.beam = false;
        self.cues[cue::BEAM] = 0;
        self.cues[cue::BEAM_SHIP] = 0;
    }

    pub(super) fn beam(&mut self) {
        if self.ticks & 3 == 0 {
            let column = u16::from(self.capture.x.wrapping_neg().wrapping_sub(0x18)) << 2 & 0x3E0;
            let colour = 0x17 + (self.ticks >> 2 & 3).max(1);
            for x in 0..6 {
                let at = usize::from(column) + 0x15 + 0x20 * x;
                (at..at + 10).for_each(|at| self.screen.colours[at & 0x3FF] = colour);
            }
        }
        if self.capture.step & SHOT == 0 && !self.captor_dives() {
            // The boss was shot: the beam goes out.
            self.player.beam_pause = 3;
            self.capture.step = SHOT;
            self.capture.pulling = false;
            self.capture.wait = 1;
            self.star_speed.backward = false;
            self.jobs.steering = true;
            return;
        }
        self.capture.wait = self.capture.wait.wrapping_sub(1);
        if self.capture.wait != 0 {
            return self.beam_touches();
        }
        self.capture.wait = self.player.beam_pause;
        self.capture.step = self.capture.step.wrapping_add(1);
        let step = self.capture.step;
        let row = step & 15;
        if step & SHOT != 0 {
            if row == 11 {
                self.end_beam();
                self.player.no_capture = false;
            } else {
                self.draw_beam(row, [screen::BLANK; 6]);
            }
            return;
        }
        self.cues[cue::BEAM] = self.player.beam_pause;
        let i = self.captor_flight();
        self.flights[i].left = 0xFF;
        if row == 11 {
            return self.beam_is_long(step);
        }
        if step & CAUGHT != 0 {
            return self.draw_beam(11 - row, [screen::BLANK; 6]);
        }
        let from = BEAM + 6 * usize::from(row);
        let tiles = std::array::from_fn(|i| self.tables.main[from + i]);
        self.draw_beam(row, tiles);
    }

    /// It has reached down, or been taken in again.
    fn beam_is_long(&mut self, step: u8) {
        if step & CAUGHT == 0 {
            self.capture.wait = 0x40;
            self.capture.step = CAUGHT;
            return;
        }
        if self.capture.done && step & HOLDING == 0 {
            self.capture.step = CAUGHT | HOLDING | 8;
            return;
        }
        self.end_beam();
        let i = self.captor_flight();
        if self.capture.done {
            self.flights[i].path = TAKE_HOME;
            self.star_speed.backward = false;
            self.jobs.captured = true;
            self.capture.docked = true;
        } else {
            self.flights[i].left = 1;
            self.player.no_capture = false;
            self.player.captor = 1;
        }
    }

    fn beam_touches(&mut self) {
        if self.capture.step != CAUGHT {
            return;
        }
        let aside = self.capture.x.wrapping_sub(self.sprites[SHIP].x).wrapping_add(0x1B);
        if aside >= 0x36 || self.mode != Mode::Title && (!self.jobs.steering || self.restart & 1 != 0) {
            return;
        }
        self.jobs.steering = false;
        self.ship_hits = false;
        self.restart = 0;
        self.jobs.pulling = true;
        self.cues[cue::BEAM] = 0;
        self.cues[cue::BEAM_SHIP] = 1;
        self.star_speed.backward = true;
        self.player.beam_pause = 10;
    }

    /// Turns a ship round, a bit at a time. True once it is upright and has
    /// nothing to spin for.
    fn spin(&mut self, i: usize) -> bool {
        let sprite = &mut self.sprites[i];
        let mut quarter = sprite.flags ^ sprite.flags >> 1;
        let turned = sprite.code & 7;
        if turned == 6 && quarter == 0 && !self.capture.pulling {
            return true;
        }
        loop {
            if quarter & 1 != 0 && turned != 0 {
                sprite.code -= 1;
                break;
            }
            if quarter & 1 == 0 && turned != 6 {
                sprite.code += 1;
                break;
            }
            quarter = quarter.checked_sub(1).unwrap_or(3);
        }
        sprite.flags = if quarter & 2 != 0 { quarter ^ 1 } else { quarter };
        false
    }

    /// The ship goes up in the beam, or back down if the boss is shot.
    pub(super) fn pull_ship(&mut self) {
        let upright = self.spin(SHIP);
        if upright && !self.jobs.firing {
            self.capture.done = true;
            self.jobs.pulling = false;
            self.ship_hits = true;
            return;
        }
        let captor = self.sprites[usize::from(self.player.captor / 2)];
        let ship = &mut self.sprites[SHIP];
        if upright || self.capture.step & SHOT != 0 {
            if ship.y & 0xFF != 0x29 {
                ship.move_y(1);
            } else if upright {
                self.jobs.pulling = false;
                self.ship_hits = true;
            }
            return;
        }
        if !self.capture.pulling {
            return;
        }
        let aside = captor.x.wrapping_sub(ship.x);
        if aside & 0x80 != 0 {
            ship.x = ship.x.wrapping_sub(1);
        } else if aside != 0 {
            ship.x = ship.x.wrapping_add(1);
        }
        ship.move_y(-1);
        match ship.y & 0xFF {
            0xE6 => self.jobs.firing = false,
            0xE0 => {
                ship.colour = RED_SHIP;
                self.capture.pulling = false;
            }
            _ => {}
        }
    }

    /// The boss takes the ship home.
    pub(super) fn carry_off(&mut self) {
        if self.capture.docked {
            self.screen.text(&self.tables.clone(), text::CAPTURED);
            self.timers[1] = 6;
            self.sprites[SHIP].colour = RED_SHIP;
            self.capture.step = 0;
            self.capture.docked = false;
            return;
        }
        if self.timers[1] != 0 {
            if self.timers[1] == 4 {
                self.timers[1] = 3;
                self.cues[cue::CAPTURED] = 3;
            }
            let i = self.captor_flight();
            self.flights[i].left = 4;
            return;
        }
        let i = usize::from(self.player.captor & 7) / 2;
        if self.screen.tiles[0x2D1] != screen::BLANK {
            let ship = self.sprites[SHIP];
            self.sprites[i] = Sprite { code: 7, colour: RED_SHIP, ..ship };
            self.sprites[SHIP].x = 0;
            self.screen.text_at(&self.tables.clone(), text::SPACES, 0x3B1);
        }
        let captor = self.sprites[usize::from(self.player.captor / 2)];
        if self.captor_dives() {
            self.sprites[i].x = captor.x;
            self.sprites[i].y = (captor.y + 16) & 0x1FF;
            return;
        }
        if self.capture.step == 0 {
            self.sprites[i].code = 6;
        }
        self.capture.step = self.capture.step.wrapping_add(1);
        if self.capture.step != 0x25 {
            self.sprites[i].move_y(-1);
            return;
        }
        self.jobs.captured = false;
        self.cues[cue::CAPTURED] = 0;
        self.things[i].state = State::Home;
        self.player.captor = 1;
        self.star_speed.ship_shown = true;
        self.restart = 2;
    }

    /// A captured ship that was set free comes down to join the other.
    pub(super) fn rescue(&mut self) {
        let i = usize::from(self.player.captor / 2);
        if self.state_of(self.player.captor) != State::Freed as u8 {
            return self.end_rescue();
        }
        match self.capture.step {
            0 => {
                self.capture.step = 1;
                self.timers[1] = 2;
                return;
            }
            1 => {
                self.capture.pulling = self.timers[1] != 0 || self.flying != 0;
                if self.spin(i) {
                    self.jobs.steering = false;
                    self.jobs.firing = false;
                    self.ship_hits = false;
                    self.capture.step = 2;
                }
                return;
            }
            _ => {}
        }
        let friend = &mut self.sprites[i];
        match friend.x.cmp(&0x80) {
            std::cmp::Ordering::Less => friend.x += 1,
            std::cmp::Ordering::Greater => friend.x -= 1,
            std::cmp::Ordering::Equal if friend.y == 0x129 => self.capture.step = 3,
            std::cmp::Ordering::Equal => friend.move_y(1),
        }
        let ship = &mut self.sprites[SHIP];
        let alone = ship.code != 6;
        if !alone && ship.x != 0x71 {
            if ship.x > 0x71 { ship.x -= 1 } else { ship.x += 1 }
            return;
        }
        if self.capture.step != 3 {
            return;
        }
        let y = self.sprites[i].y;
        self.sprites[i].x = 0;
        self.things[i].state = State::Gone;
        let place = if alone { SHIP } else { TWIN };
        if alone {
            self.player.no_capture = false;
        } else {
            self.player.double = true;
        }
        let sprite = &mut self.sprites[place];
        (sprite.code, sprite.colour, sprite.x, sprite.y) = (6, WHITE_SHIP, 0x80, y);
        self.jobs.steering = true;
        self.jobs.firing = true;
        self.ship_hits = true;
        self.star_speed.ship_shown = true;
        self.end_rescue();
    }

    fn end_rescue(&mut self) {
        self.jobs.rescue = false;
        self.cues[cue::RESCUED] = 0;
    }
}
