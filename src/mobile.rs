//! The game for a phone: one step per screen refresh, driven by the app that
//! owns the screen, touches, controller and speaker (`ios/` for iPhones).
//! Everything is drawn by the graphics card.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::audio::Audio;
use crate::display::Scaler;
use crate::frame_clock::{FrameCap, FrameClock};
use crate::game::{self, Game, Starter, SCORES};
use crate::gpu::Gpu;
use crate::menu::{self, Action, Menu, Presses};
use crate::pad::{self, PadState};
use crate::rom::Roms;
use crate::scene::Scene;
use crate::settings::{self, save, Settings, View};

/// What the player is doing. Touch controls report as controller buttons
/// and a left stick, with no controller kind.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub pad: PadState,
    /// A tap, in screen pixels, for the open menu.
    pub tap: Option<(i32, i32)>,
    /// Pixels at the right to keep the radar out of.
    pub margin: usize,
    /// Pixels at the top and bottom to leave free in the remaster.
    pub room: [usize; 2],
}

/// Ticks a changed score table must rest before it is saved.
const SCORES_REST: u32 = 120;
/// Seconds after a game before the fire button starts another, so that
/// shots still being fired don't.
const FIRE_REST: f32 = 1.5;

pub struct Phone {
    game: Game,
    scene: Scene,
    scaler: Scaler,
    audio: Audio,
    clock: FrameClock,
    settings: Settings,
    saved: Settings,
    settings_file: PathBuf,
    scores_file: PathBuf,
    /// The high scores as saved, and how long newer ones have rested.
    table: [u8; SCORES],
    table_rest: u32,
    menu: Menu,
    presses: Presses,
    starter: Option<Starter>,
    pad: PadState,
    /// Seconds since a game was last on.
    since_game: f32,
    /// Buttons that closed the menu must be let go before they reach the game.
    wait_for_release: bool,
    size: (usize, usize),
    margin: usize,
    /// The menu's letters, and whether they must be drawn again.
    letters: Vec<u32>,
    menu_stale: bool,
}

impl Phone {
    /// Settings and scores are kept in `folder`.
    pub fn new(roms: &Roms, folder: &Path) -> Self {
        let (settings_file, scores_file) = (folder.join(settings::FILE), folder.join(settings::SCORES_FILE));
        let mut settings = Settings::load(&settings_file);
        if !settings_file.exists() {
            settings.view = View::Voxel;
        }
        let mut game = Game::new(roms, settings.lives, settings.difficulty);
        if let Ok(table) = std::fs::read(&scores_file) {
            game.set_scores(&table);
        }
        Self {
            table: game.scores(),
            table_rest: 0,
            game,
            scene: Scene::new(),
            scaler: Scaler::default(),
            audio: Audio::new(),
            clock: FrameClock::new(FrameCap::Unlimited, Instant::now()),
            saved: settings.clone(),
            settings,
            settings_file,
            scores_file,
            menu: Menu::for_touch(),
            presses: Presses::default(),
            starter: None,
            pad: PadState::default(),
            since_game: FIRE_REST,
            wait_for_release: false,
            size: (0, 0),
            margin: 0,
            letters: Vec::new(),
            menu_stale: true,
        }
    }

    pub fn audio(&self) -> &Audio {
        &self.audio
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn playing(&self) -> bool {
        self.game.playing()
    }

    /// Whether the view wants the whole of an upright screen.
    pub fn tall(&self) -> bool {
        self.settings.view == View::Remaster
    }

    pub fn menu_open(&self) -> bool {
        self.menu.is_open()
    }

    /// Call when the app leaves the screen: opens the menu if a game is on,
    /// and saves settings and scores.
    pub fn pause(&mut self) {
        if self.playing() && !self.menu.is_open() {
            self.menu.open();
            self.menu_stale = true;
        }
        self.audio.set_volume(self.settings.volume, true);
        self.save_settings();
        let now = self.game.scores();
        if now != self.table {
            self.table = now;
            save(&self.scores_file, &now);
        }
    }

    fn save_settings(&mut self) {
        if self.settings != self.saved {
            save(&self.settings_file, self.settings.to_text().as_bytes());
            self.saved = self.settings.clone();
        }
    }

    /// Runs the game for one picture shown `dt` seconds after the last, on a
    /// screen of `size` pixels.
    pub fn update(&mut self, input: &Input, dt: f32, size: (usize, usize)) {
        let pad = input.pad;
        let last = std::mem::replace(&mut self.pad, pad);
        let pressed_now = |button: u32| pad.held(button) && !last.held(button);
        let dead_zone = self.settings.dead_zone as f32 / 100.0;
        let (before, was_open, playing) = (self.settings.clone(), self.menu.is_open(), self.playing());
        let (x, y) = (pad.sideways(dead_zone), pad.upward(dead_zone));
        let held = [
            (y > 0, menu::UP), (y < 0, menu::DOWN), (x < 0, menu::LEFT), (x > 0, menu::RIGHT),
            (pad.held(pad::A), menu::CHOOSE), (pad.held(pad::B), menu::BACK), (pad.held(pad::BACK), menu::TOGGLE),
        ];
        let held = held.into_iter().filter(|k| k.0).map(|k| k.1).sum();
        let mut pressed = self.presses.of(held, dt);
        self.since_game = if playing { 0.0 } else { self.since_game + dt };
        let starts = if self.since_game < FIRE_REST { pad::START } else { pad::START | pad::A };
        if pressed_now(pad::START) && (was_open || playing) {
            pressed |= menu::TOGGLE;
        } else if !was_open && !playing && self.starter.is_none() && pressed_now(starts) {
            // On the title the fire button starts a game too.
            self.starter = Some(Starter::new(1));
            self.wait_for_release = true;
        }
        // Pause if the controller is unplugged or its battery dies.
        if last.kind.is_some() && pad.kind.is_none() && playing && !was_open {
            self.menu.open();
        }
        let mut action = self.menu.press(pressed, &mut self.settings, playing);
        if let (Some(at), true, None) = (input.tap, was_open, action) {
            action = self.menu.tap(at, size, &mut self.settings, playing);
        }
        if let Some(Action::NewGame(players)) = action {
            self.game.restart();
            self.starter = Some(Starter::new(players));
        }
        if !was_open && !self.menu.is_open() {
            for (button, by) in [(pad::RB, 1), (pad::LB, -1)] {
                if pressed_now(button) {
                    self.settings.view = self.settings.view.step(by);
                }
            }
            self.settings.radar ^= pressed_now(pad::Y);
        }
        if (self.settings.lives, self.settings.difficulty) != (before.lives, before.difficulty) {
            self.game.set_options(self.settings.lives, self.settings.difficulty);
        }
        if !self.menu.is_open() {
            self.save_settings();
            // The machine reads its switches only when switched on.
            if self.game.is_stale() && !self.playing() && self.starter.is_none() {
                self.game.restart();
            }
        }
        self.wait_for_release |= was_open && !self.menu.is_open();
        self.menu_stale |= self.menu.is_open()
            && (!was_open || pressed != 0 || input.tap.is_some() || size != self.size || last.kind != pad.kind);
        (self.size, self.margin, self.scene.room) = (size, input.margin, input.room);
        self.audio.set_volume(self.settings.volume, self.menu.is_open());
        self.run_ticks(dt);
    }

    fn run_ticks(&mut self, dt: f32) {
        let x = self.pad.sideways(self.settings.dead_zone as f32 / 100.0);
        let fire = self.pad.held(pad::A | pad::X | pad::RT);
        let held = [(x < 0, game::LEFT), (x > 0, game::RIGHT), (fire, game::FIRE)];
        let mut buttons: u8 = held.into_iter().filter(|k| k.0).map(|k| k.1).sum();
        if self.wait_for_release {
            self.wait_for_release = buttons != 0;
            buttons = 0;
        }
        // The open menu pauses the game; its share of time is dropped.
        let due = self.clock.pass(Duration::from_secs_f32(dt.clamp(0.0, 1.0)));
        for _ in 0..if self.menu.is_open() { 0 } else { due } {
            let mut now = buttons;
            if let Some(start) = &mut self.starter {
                match start.step(self.game.playing()) {
                    Some(pressing) => now = pressing,
                    None => self.starter = None,
                }
            }
            self.game.tick(now);
            self.audio.push(self.game.sound());
            self.scene.tick(&mut self.game, self.settings.view);
            let table = self.game.scores();
            self.table_rest = if table == self.table { 0 } else { self.table_rest + 1 };
            if self.table_rest > SCORES_REST {
                (self.table, self.table_rest) = (table, 0);
                save(&self.scores_file, &table);
            }
        }
    }

    /// Draws the picture `update` prepared.
    pub fn draw(&mut self, gpu: &mut Gpu) {
        let (w, h) = self.size;
        if w == 0 || h == 0 {
            return;
        }
        if self.settings.view == View::Classic {
            gpu.draw_picture(self.scaler.fit(self.game.picture(), w, h), (w, h));
        } else {
            let alpha = if self.menu.is_open() { 1.0 } else { self.clock.alpha() };
            let mut frame = self.scene.frame(alpha, (w, h), self.settings.radar);
            frame.margin = self.margin;
            gpu.draw_scene(&frame);
        }
        if self.menu.is_open() {
            let stale = std::mem::take(&mut self.menu_stale);
            if stale {
                self.letters.clear();
                self.letters.resize(w * h, 0);
                self.menu.draw(&self.settings, self.pad.kind.map(|k| k.label()), &self.game, &mut self.letters, w, h);
            }
            gpu.draw_over(stale.then_some(&self.letters[..]), 0.75);
        }
        gpu.present();
    }
}
