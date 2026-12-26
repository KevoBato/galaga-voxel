//! The ship: steering, shots, and the bombs that fall at it.
use super::panel::Stick;
use super::*;

impl World {
    /// One step on every other tick, two on the rest.
    pub(super) fn steer(&mut self, stick: Stick, double: bool) {
        if !stick.left && !stick.right {
            self.half_step = false;
            return;
        }
        self.half_step = !self.half_step;
        let step = if self.half_step { 1 } else { 2 };
        let x = self.sprites[SHIP].x;
        if x == 0 {
            return;
        }
        let x = if stick.right {
            if x >= 0xE1 || double && x >= 0xD1 {
                return;
            }
            x + step
        } else if x < 0x12 {
            return;
        } else {
            x - step
        };
        self.sprites[SHIP].x = x;
        if double {
            self.sprites[TWIN].x = x.wrapping_add(15);
        }
    }

    pub(super) fn pull_trigger(&mut self) {
        if self.controls.fire {
            self.shoot();
        }
    }

    pub(super) fn shoot(&mut self) {
        let Some(n) = (0..2).find(|n| self.sprites[SHOTS.start + n].x == 0) else { return };
        let ship = self.sprites[SHIP];
        let turned = ship.code & 7;
        let shot = &mut self.sprites[SHOTS.start + n];
        shot.x = ship.x;
        shot.y = ship.y;
        shot.flags = ship.flags | if self.player.double { WIDE } else { 0 };
        shot.code = match turned {
            5.. => 0x30,
            2..=4 => 0x31,
            _ => 0x33,
        };
        let aside = if turned < 4 { turned } else { 0x46 - turned };
        self.shot_ways[n] = (ship.flags << 5 & 0x60) ^ 0x60 | aside << 1;
        self.things[SHOTS.start + n].state = State::Missile;
        self.cues[cue::SHOT] = 1;
        self.player.shots = self.player.shots.wrapping_add(1);
    }

    pub(super) fn move_bombs(&mut self) {
        let down = 2 + i16::from(self.ticks & 1);
        for (i, drop) in BOMBS.zip(&mut self.drops) {
            let sprite = &mut self.sprites[i];
            if sprite.code != 0x30 {
                continue;
            }
            if sprite.x == 0 {
                self.things[i].state = State::Gone;
                continue;
            }
            // 32nds of a step to the side.
            let sum = (drop.rate & 0x7E).wrapping_add(drop.rest);
            drop.rest = sum & 31;
            let aside = sum >> 5;
            sprite.x = sprite.x.wrapping_add(if drop.rate & 0x80 != 0 { aside.wrapping_neg() } else { aside });
            sprite.move_y(down);
        }
    }

    /// The missiles' looks, before a game or a demo.
    pub(super) fn prepare_missiles(&mut self) {
        for i in SHOTS.start..BOMBS.end {
            let bomb = BOMBS.contains(&i);
            let sprite = &mut self.sprites[i];
            (sprite.code, sprite.x, sprite.flags) = (0x30, 0, u8::from(bomb));
            sprite.colour = if bomb { BOMB_COLOUR } else { WHITE_SHIP };
        }
    }

    /// Puts the ship at the bottom, in the middle.
    pub(super) fn show_ship(&mut self) {
        self.show_spare_ships();
        self.sprites[SHIP] = Sprite { code: 6, colour: WHITE_SHIP, x: 0x7A, y: 0x129, flags: 0 };
        self.restart = 0;
        self.star_speed.ship_shown = true;
    }

    pub(super) fn show_spare_ships(&mut self) {
        let none_from = 8u8.wrapping_sub(self.player.ships);
        for (tile, at) in [(0x4A, 0x1D), (0x4B, 0x1C), (0x4C, 0x3D), (0x4D, 0x3C)] {
            let mut tile = tile;
            for n in 0..8u8 {
                if 8 - n == none_from {
                    tile = screen::BLANK;
                }
                let at = at - 2 * usize::from(n);
                // The stage's badges stay.
                if !(0x36..0x4A).contains(&self.screen.tiles[at]) {
                    self.screen.put(at, tile);
                }
            }
        }
    }

    /// The stars go by faster and faster, up to the stage's speed.
    pub(super) fn pace_stars(&mut self) {
        let s = &mut self.star_speed;
        if !s.ship_shown {
            *s = StarSpeed { most: s.most, pace: 7, ..StarSpeed::default() };
            return;
        }
        let steps = if s.backward {
            0xFD
        } else {
            if s.now != s.most {
                s.now = s.now.wrapping_add(1);
            }
            let sum = s.now.wrapping_add(s.rest);
            s.rest = sum & 0x3F;
            sum >> 6
        };
        s.pace = steps.wrapping_neg().wrapping_sub(1) & 7;
    }

    pub(super) fn choose_stars(&mut self) {
        let slow = self.ticks & 0x1C;
        self.star_bits = (slow ^ slow >> 1) & 0x18 | self.star_speed.pace & 7;
    }
}
