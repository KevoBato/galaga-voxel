//! What touches what: shots and enemies, bombs and the ship.
use super::*;

impl World {
    /// The ship's shots move, and hit.
    pub(super) fn move_shots(&mut self) {
        for (shot, way) in SHOTS.zip(self.shot_ways) {
            if self.sprites[shot].x == 0 {
                continue;
            }
            // It goes straight up, unless the ship was being turned.
            let aside = way & 7;
            let (x, y) = if way & 0x80 != 0 { (aside, 6) } else { (6, aside) };
            let sprite = &mut self.sprites[shot];
            sprite.x = sprite.x.wrapping_add(if way & 0x40 != 0 { x.wrapping_neg() } else { x });
            if sprite.x >= 0xF0 {
                sprite.hide();
                continue;
            }
            sprite.move_y(if way & 0x20 != 0 { -i16::from(y) } else { i16::from(y) });
            let at = (sprite.x, (sprite.y >> 1) as u8);
            if !(0x14..0x9C).contains(&at.1) {
                sprite.hide();
                continue;
            }
            // A ship just set free can't be hit.
            let first = if self.jobs.rescue { CAPTURED.end } else { 0 };
            self.strike(shot, at, first..ENEMIES.end);
        }
    }

    fn can_be_hit(&self, i: usize) -> bool {
        let noticed = self.notices.get(i).is_some_and(|n| n & 0x80 != 0);
        !noticed && !matches!(self.things[i].state, State::Gone | State::Exploding | State::Worth)
    }

    /// `by` hits whichever enemies of these are at the place.
    fn strike(&mut self, by: usize, (x, y): (u8, u8), among: std::ops::Range<usize>) {
        for i in among {
            if !self.can_be_hit(i) {
                continue;
            }
            let sprite = self.sprites[i];
            if ((sprite.y >> 1) as u8).wrapping_sub(y).wrapping_add(3) >= 6 {
                continue;
            }
            let aside = sprite.x.wrapping_sub(x);
            let one = |from: u8| aside.wrapping_sub(from) < 11;
            // A pair of ships has two shots side by side.
            let hit = if self.player.double { one(9) || one(0xFA) } else { one(0xFB) };
            if hit {
                self.player.hits = self.player.hits.wrapping_add(1);
                let moving = !matches!(self.things[i].state, State::Home | State::Turning);
                if SHOTS.contains(&by) {
                    self.sprites[by].y = 0;
                } else {
                    self.sprites[by].hide();
                }
                self.enemy_hit(i, moving);
            }
        }
    }

    /// An enemy was hit, and may be destroyed.
    fn enemy_hit(&mut self, i: usize, moving: bool) {
        let colour = self.sprites[i].colour;
        if colour == GREEN_BOSS {
            self.sprites[i].colour = BLUE_BOSS;
            self.cues[cue::GREEN_HIT] = 1;
            return;
        }
        self.notices[i] = if moving { self.shot_down(i, colour) } else { 0x81 };
        if usize::from(self.player.captor) == 2 * i {
            self.player.no_capture = false;
            self.player.captor = 1;
        }
        let kind = if colour == RED_SHIP { 6 } else { usize::from((colour - 1) & 3) };
        self.cues[1 + kind] = 1;
        if colour == RED_SHIP {
            self.player.no_capture = false;
        }
        let worth = &mut self.worth[usize::from(colour) & 15];
        *worth = worth.wrapping_add(1 + u8::from(moving));
    }

    /// Ends the flight of an enemy that was hit. Gives what it is to show.
    fn shot_down(&mut self, i: usize, colour: u8) -> u8 {
        self.end_flight(i);
        self.group_hits = self.group_hits.wrapping_add(1);
        self.group_left = self.group_left.wrapping_sub(1);
        if self.group_left == 0 {
            let [hundreds, picture] = self.group_bonus;
            return self.add_bonus(hundreds, picture);
        }
        if colour == RED_SHIP {
            return 0xB8;
        }
        if usize::from(self.player.bee) == 2 * i || GUESTS.contains(&i) {
            self.trio[0] = self.trio[0].wrapping_sub(1);
            return if self.trio[0] == 0 { self.add_bonus(self.trio[1], self.trio[2]) } else { 0x81 };
        }
        if colour != BLUE_BOSS {
            return 0x81;
        }
        // Its captured ship is set free if it was in the dive too.
        let ship = i & 3;
        if self.things[ship].state == State::Diving {
            self.end_flight(ship);
            self.sprites[ship].colour = WHITE_SHIP;
            self.player.captor = 2 * ship as u8;
            self.things[ship].state = State::Freed;
            self.capture.step = 0;
            self.jobs.rescue = true;
            self.capture.pulling = true;
            self.cues[cue::RESCUED] = 1;
        }
        self.timers[1] = 6;
        let [hundreds, picture] = self.player.boss_worth[ship];
        self.add_bonus(hundreds, picture)
    }

    fn end_flight(&mut self, i: usize) {
        let f = &mut self.flights[self.things[i].flight()];
        (f.flying, f.mirrored, f.homing, f.levelling) = (false, false, false, false);
    }

    fn add_bonus(&mut self, hundreds: u8, picture: u8) -> u8 {
        self.worth[15] = self.worth[15].wrapping_add(hundreds);
        picture
    }

    /// Whether the ship, or its twin, is hit.
    pub(super) fn check_ship(&mut self) {
        if !self.ship_hits || !self.jobs.steering {
            return;
        }
        self.ship_spared = true;
        if self.player.double && self.sprites[TWIN].x != 0 && self.ship_is_hit(TWIN) {
            self.explode_ship(TWIN, self.shown[TWIN].x);
            self.player.no_capture = false;
        }
        if self.sprites[SHIP].x == 0 || !self.ship_is_hit(SHIP) {
            return;
        }
        if self.player.double {
            // The twin takes over, and the wreck is left to its sprite.
            self.player.no_capture = false;
            self.sprites[SHIP].x = self.sprites[TWIN].x;
            self.explode_ship(TWIN, self.shown[SHIP].x);
        } else {
            self.jobs.steering = false;
            self.jobs.firing = false;
            self.ship_hits = false;
            self.star_speed.ship_shown = false;
            self.ship_spared = false;
            self.explode_ship(SHIP, self.shown[SHIP].x);
        }
    }

    fn explode_ship(&mut self, i: usize, x: u8) {
        let sprite = &mut self.sprites[i];
        sprite.x = x.wrapping_sub(8);
        sprite.y = sprite.y & 0x100 | u16::from((sprite.y as u8).wrapping_sub(8));
        (sprite.code, sprite.colour, sprite.flags) = (0x20, 0x0B, TALL_AND_WIDE);
        self.things[i] = Thing { state: State::ShipExploding, link: 15 };
        self.player.double = false;
        self.cues[BANG] = (self.mode as u8).wrapping_sub(1);
        if !self.ship_spared {
            self.restart = 1;
        }
    }

    fn ship_is_hit(&mut self, ship: usize) -> bool {
        if self.things[ship].state == State::ShipExploding {
            return false;
        }
        let at = (self.sprites[ship].x, (self.sprites[ship].y >> 1) as u8);
        let enemies = if self.jobs.waves { GUESTS } else { ENEMIES };
        let hit = self.ram(ship, at, enemies);
        self.ram(ship, at, BOMBS) || hit
    }

    /// Something of these runs into the ship, which takes it along.
    fn ram(&mut self, ship: usize, (x, y): (u8, u8), among: std::ops::Range<usize>) -> bool {
        let last = among.end;
        for i in among {
            let sprite = self.sprites[i];
            let beside = sprite.x.wrapping_sub(x).wrapping_add(6) < 13;
            let level = ((sprite.y >> 1) as u8).wrapping_sub(y).wrapping_add(3) < 7;
            if !self.can_be_hit(i) || sprite.x == 0 || !beside || !level {
                continue;
            }
            self.sprites[ship].hide();
            if self.sprites[i].colour == BOMB_COLOUR {
                self.sprites[i].x = 0;
                self.things[i].state = State::Gone;
            } else {
                self.enemy_hit(i, true);
                self.strike(ship, (x, y), i + 1..last);
            }
            return true;
        }
        false
    }
}
