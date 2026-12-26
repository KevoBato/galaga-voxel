//! What is shown while nobody plays: the title, a lesson and a short game.
use super::panel::Stick;
use super::screen::text;
use super::*;

const TITLE_SPRITES: usize = 0x195C;
const LESSON: usize = 0x1928;
const GAME: usize = 0x1887;
const AFTER_CAPTURE: usize = 0x181F;

impl World {
    pub(super) fn demo(&mut self) {
        if self.mode != Mode::Title {
            return;
        }
        let tables = self.tables.clone();
        let done = match self.demo_step {
            0 | 6 | 13 => {
                self.screen.clear();
                self.clear_sprites();
                true
            }
            1 => {
                self.demo_sprites = TITLE_SPRITES;
                self.demo_line = 0;
                self.group_left = 0;
                self.timers[2] = 2;
                true
            }
            2 => {
                if self.timers[2] != 0 {
                    return;
                }
                self.timers[2] = 2;
                if self.demo_line < 5 {
                    self.demo_line += 1;
                    self.screen.text(&tables, text::SPECIAL_BONUS + usize::from(self.demo_line));
                    if self.demo_line >= 3 {
                        self.show_sample();
                    }
                    return;
                }
                true
            }
            3 => {
                self.begin_lesson();
                true
            }
            5 => match self.timers[2] {
                0 => {
                    self.notices[BOSSES.start + 2] = 0x34;
                    self.timers[2] = 9;
                    false
                }
                1 => true,
                6 => {
                    self.sprites[SHIP].x = 0;
                    self.screen.text(&tables, text::COPYRIGHT);
                    self.screen.text(&tables, text::NAMCO);
                    false
                }
                _ => false,
            },
            7 => {
                if self.ticks & 31 != 31 {
                    return;
                }
                self.jobs.pacing = true;
                self.screen.text(&tables, text::GAME_OVER);
                true
            }
            // The ship comes once all have landed.
            8 | 10 if self.flying != 0 => return,
            8 => {
                self.player.no_capture = false;
                self.cues[MUTE] = 1;
                self.player.stage = 1;
                self.jobs.demo_ship = true;
                self.jobs.firing = true;
                self.player.stage_kind = 1;
                self.demo_script = GAME;
                self.set_up_stage();
                self.show_ship();
                self.enemies_on = true;
                self.player.launching = true;
                self.player.boss_dives = 1;
                (self.stage.divers, self.stage.late_divers) = (2, 2);
                true
            }
            10 => {
                self.show_ship();
                self.demo_script = AFTER_CAPTURE;
                self.jobs.demo_ship = true;
                self.jobs.firing = true;
                self.ship_hits = true;
                true
            }
            12 => {
                self.clear_flights();
                self.reset_jobs();
                self.enemies_on = false;
                self.jobs.demo = true;
                true
            }
            14 => match self.timers[3] {
                0 => {
                    self.show_heroes();
                    self.timers[3] = 10;
                    false
                }
                1 => true,
                _ => false,
            },
            _ => !self.jobs.demo_ship,
        };
        if done {
            self.demo_step = (self.demo_step + 1) % 15;
        }
    }

    /// Four bosses and three moths, for the ship to shoot at.
    fn begin_lesson(&mut self) {
        (0..7).for_each(|_| self.show_sample());
        self.player.ships = 0;
        self.jobs.pacing = false;
        self.show_ship();
        self.dive_timers = [0x0D, 0xFF, 0xFF];
        self.dive_waits = [0x0D, 0xFF, 0xFF];
        self.demo_script = LESSON;
        self.launches = [Some(Launch { who: 0, path: 0 }); 4];
        self.player.double = false;
        self.enemies_on = false;
        self.player.no_capture = true;
        self.jobs.dives = true;
        self.jobs.hits = true;
        self.jobs.demo_ship = true;
        self.cues[MUTE] = 0;
        self.prepare_missiles();
    }

    /// The next enemy or ship of a list of them in the ROM.
    pub(super) fn show_sample(&mut self) {
        let main = &self.tables.main[self.demo_sprites..];
        let (i, look) = (usize::from(main[0]) / 2, main[1]);
        let sprite = &mut self.sprites[i];
        sprite.code = (look & 0x78) + 6;
        sprite.colour = look & 7 | if look & 0x80 != 0 { 8 } else { 0 };
        (sprite.x, sprite.y) = (main[2], u16::from(main[3]) << 1);
        self.things[i].state = State::Home;
        self.demo_sprites += 4;
    }

    /// The ship follows a script of moves, shots and words.
    pub(super) fn demo_ship(&mut self) {
        let now = self.tables.main[self.demo_script];
        match now >> 5 {
            2
                if (self.ticks & 15 != 0 || !self.demo_wait_over()) => {
                    return;
                }
            kind @ (4 | 5) => {
                if kind == 5 {
                    self.shoot();
                }
                let stick = if now & 1 != 0 {
                    let (away, right) = self.sprites[SHIP].x.overflowing_sub(self.sprites[usize::from(self.demo_target / 2)].x);
                    Stick { left: !right && away != 0, right }
                } else {
                    // Both have the ship go right.
                    Stick { right: now & 2 == 0, left: now & 8 == 0 }
                };
                self.steer(stick, self.player.double);
                if self.ticks & 3 != 0 || !self.demo_wait_over() {
                    return;
                }
                self.shoot();
            }
            _ => {}
        }
        self.demo_script += if now & 0xC0 == 0x80 { 2 } else { 1 };
        let main = &self.tables.main;
        let next = main[self.demo_script];
        match next >> 5 {
            0 | 1 => self.demo_target = next << 1 & 0x7E,
            2 => self.demo_wait = next & 31,
            3 => _ = self.screen.text(&self.tables.clone(), usize::from(next & 31)),
            4 | 5 => self.demo_wait = main[self.demo_script + 1],
            _ => self.jobs.demo_ship = false,
        }
    }

    fn demo_wait_over(&mut self) -> bool {
        self.demo_wait = self.demo_wait.wrapping_sub(1);
        self.demo_wait == 0
    }
}
