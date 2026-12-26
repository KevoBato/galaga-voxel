//! What comes after what: credits, stages, lost ships, the game's end.
use super::screen::{text, BLANK, RIGHT};
use super::*;

/// Something to do or wait for. Those to come are in `World::plan`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// For a timer: sets it, then waits until it is 0.
    Wait(usize, Option<u8>),
    /// For so many ticks.
    Rest(u8),
    TicksOver,
    /// For `ticks` to be a multiple of 16, or not to be.
    Beat(bool),
    /// For all to be home.
    Landing,
    Marched,
    /// The formation comes back.
    March,
    BeamOff,
    RescueOver,

    Title,
    WhileTitle,
    Credit,
    WhileCredit,
    NewGame,
    FirstShip,
    Play,
    StageOver,
    Exploding,
    ChallengeOver,
    HitCount,
    BonusCount,
    Perfect,
    AddBonus(u8),
    NextStage,
    ShipLost,
    Results,
    BestScores,
    /// True to begin with.
    Letters(bool),
    MusicOver,
    AfterResults,
    AfterLoss,
    ChangePlayer,
    Changed,
    SamePlayer,
    Splash,
    Badge(u8, bool, Option<u8>),
    SpareShips,
    SetUp,
    NamePlayer,
    Respawn,
    ShowShip,
    Go,
    GameOver,
    CreditsAgain,
    Quiet,
    Text(usize),
    Erase(usize),
}

/// Three ships, beside what it takes to win another.
const SHIP_SAMPLES: usize = 0x0452;
/// A short pause.
const PAUSE: Step = Step::Wait(3, Some(3));

impl World {
    fn then(&mut self, steps: &[Step]) {
        self.plan.extend(steps.iter().rev());
    }

    pub(super) fn go_on(&mut self) {
        while let Some(mut step) = self.plan.pop() {
            if !self.take_step(&mut step) {
                self.plan.push(step);
                return;
            }
        }
    }

    /// Everything as it is when the power comes on.
    pub(super) fn switch_on(&mut self) {
        self.screen.tiles.fill(BLANK);
        self.screen.colours.fill(3);
        self.screen.clear();
        self.first_scores();
        self.star_bits = 6;
        self.then(&[Step::Title]);
        self.go_on();
    }

    pub(super) fn reset_jobs(&mut self) {
        self.jobs = Jobs { pacing: true, ..Jobs::default() };
        self.other_jobs = self.jobs;
    }

    /// False to wait: the step is done again in the next tick.
    fn take_step(&mut self, step: &mut Step) -> bool {
        let tables = self.tables.clone();
        match step {
            Step::Wait(timer, set) => {
                if let Some(time) = set.take() {
                    self.timers[*timer] = time;
                }
                return self.timers[*timer] == 0;
            }
            Step::Rest(ticks) => {
                if *ticks == 0 {
                    return true;
                }
                *ticks -= 1;
                return false;
            }
            Step::TicksOver => return self.ticks == 0,
            Step::Beat(on) => return (self.ticks & 15 == 0) == *on,
            Step::Landing => return self.flying == 0,
            Step::Marched => return !self.jobs.marching,
            Step::March => {
                self.screen.text(&tables, text::READY);
                self.march = 0x80;
                self.jobs.marching = true;
            }
            Step::BeamOff => return !self.jobs.beam,
            Step::RescueOver => return !self.jobs.rescue,
            Step::Text(number) => _ = self.screen.text(&tables, *number),
            Step::Erase(at) => _ = self.screen.text_at(&tables, text::SPACES, *at),

            Step::Title => self.begin_title(),
            Step::WhileTitle => {
                if self.mode == Mode::Title {
                    return false;
                }
                self.reset_jobs();
                self.screen.clear();
                self.clear_flights();
                self.clear_sprites();
                self.then(&[Step::Credit]);
            }
            Step::Credit => self.show_credit_screen(),
            Step::WhileCredit => {
                if self.mode == Mode::Ready {
                    return false;
                }
                self.then(&[Step::NewGame]);
            }
            Step::NewGame => self.begin_game(),
            Step::FirstShip => {
                self.worth = [0; 16];
                self.away = [0; 48];
                self.screen.text_at(&tables, text::SPACES, 0x3B0);
                self.other.number = 1;
                self.player.next_ship = self.options.extra[0];
                self.other.next_ship = self.options.extra[0];
                self.then(&[Step::Splash, Step::NamePlayer, Step::Respawn]);
            }

            Step::Play => {
                self.tally();
                if self.alive == 0 && !self.jobs.waves {
                    self.cues[cue::PULSE] = 0;
                } else if self.restart != 0 {
                    self.player.launching = false;
                } else {
                    return false;
                }
                self.then(&[Step::StageOver]);
            }
            Step::StageOver => {
                self.timers[3] = 4;
                self.then(&[Step::Exploding]);
            }
            Step::Exploding => {
                if self.jobs.rescue {
                    self.restart = 0;
                    self.ship_hits = true;
                    if self.alive != 0 {
                        self.then(&[Step::Play]);
                    } else {
                        self.then(&[Step::RescueOver, Step::NextStage]);
                    }
                    return true;
                }
                if self.timers[3] != 0 {
                    return false;
                }
                self.tally();
                self.player.saved_count = self.alive;
                self.then(&[match () {
                    _ if self.restart != 0 || self.alive != 0 => Step::ShipLost,
                    _ if self.challenging() => Step::ChallengeOver,
                    _ => Step::NextStage,
                }]);
            }
            Step::NextStage => self.then(&[Step::Splash, Step::Go]),

            Step::ChallengeOver => self.end_challenge(),
            Step::HitCount => _ = self.screen.number(u16::from(self.group_hits), 0x110),
            Step::BonusCount => {
                let mut at = self.screen.text(&tables, text::BONUS);
                if self.group_hits != 0 {
                    at = self.screen.number(u16::from(self.group_hits), at);
                    self.screen.put(at, 0);
                    at -= RIGHT;
                }
                self.screen.put(at, 0);
                self.then(&[Step::AddBonus(self.group_hits)]);
            }
            Step::Perfect => {
                self.screen.text(&tables, text::SPECIAL_BONUS);
                self.then(&[Step::AddBonus(100)]);
            }
            Step::AddBonus(hundreds) => {
                self.worth[15] = self.worth[15].wrapping_add(*hundreds);
                self.tally();
            }

            Step::ShipLost => {
                let spare = self.player.ships;
                self.player.ships = spare.wrapping_sub(1);
                if spare != 0 {
                    self.then(&[Step::AfterLoss]);
                } else {
                    self.end_game();
                }
            }
            Step::Results => {
                self.clear_flights();
                self.clear_sprites();
                self.screen.clear();
                self.show_results();
            }
            Step::BestScores => {
                self.screen.clear();
                if self.enter_table() {
                    self.then(&[Step::Wait(2, Some(4)), Step::Letters(true)]);
                }
            }
            Step::Letters(begin) => {
                if std::mem::take(begin) {
                    self.begin_letters();
                }
                return self.choose_letters();
            }
            Step::MusicOver => {
                self.cues[cue::TOP_FIVE] = 0;
                if self.cues[cue::BEST] | self.cues[cue::BEST_AFTER] == 0 {
                    return true;
                }
                if self.cues[cue::BEST] != 0 {
                    self.cues[cue::BEST] = 1;
                }
                return false;
            }
            Step::AfterResults => {
                self.screen.clear();
                let over = !self.two_players || self.other.ships == 255;
                self.then(&[if over { Step::GameOver } else { Step::ChangePlayer }]);
            }
            Step::AfterLoss => {
                if !self.two_players {
                    self.then(&[Step::SamePlayer]);
                } else if self.other.ships == 255 || self.restart != 1 {
                    self.then(&[Step::NamePlayer, Step::Respawn]);
                } else {
                    self.then(&[Step::ChangePlayer]);
                }
            }
            Step::ChangePlayer => {
                if self.alive != 0 && self.flying != 0 {
                    return false;
                }
                self.march = 0;
                self.jobs.marching = true;
                self.then(&[Step::Marched, Step::Changed]);
            }
            Step::Changed => self.change_player(),
            Step::SamePlayer => {
                if self.player.saved_count == 0 {
                    self.then(&[Step::Splash, Step::Respawn]);
                } else {
                    self.then(&[Step::Respawn]);
                }
            }

            Step::Splash => self.announce_stage(),
            Step::Badge(tile, click, due) => {
                if *click {
                    match due {
                        None => {
                            *due = Some(self.ticks.wrapping_add(8));
                            return false;
                        }
                        Some(due) if self.ticks != *due => return false,
                        _ => self.cues[cue::BADGE] = self.player.stage_kind,
                    }
                }
                self.draw_badge(*tile);
            }
            Step::SpareShips => self.show_spare_ships(),
            Step::SetUp => self.set_up_stage(),
            Step::NamePlayer => {
                self.screen.text_at(&tables, text::PLAYER_1 + usize::from(self.player.number), 0x26E);
            }
            Step::Respawn => {
                self.jobs.steering = true;
                if self.screen.tiles[0x270] == BLANK {
                    self.screen.text(&tables, text::READY);
                }
                self.then(&[Step::Landing, Step::ShowShip, PAUSE, Step::Go]);
            }
            Step::ShowShip => {
                self.show_ship();
                self.timers[2] = self.timers[2].wrapping_add(0x1E).min(0x78);
            }
            Step::Go => {
                self.jobs.firing = true;
                self.ship_hits = true;
                self.player.launching = true;
                self.screen.text_at(&tables, text::SPACES, 0x3B0);
                self.screen.text_at(&tables, text::SPACES, 0x3AE);
                self.then(&[Step::Play]);
            }
            Step::GameOver => self.then(&[Step::Rest(1), Step::CreditsAgain, Step::Rest(1), Step::Quiet, Step::Title]),
            Step::CreditsAgain => self.panel.game_over(),
            Step::Quiet => {
                self.show_names(false);
                self.cues = [0; 32];
            }
        }
        true
    }

    fn begin_title(&mut self) {
        self.notices = [0; 48];
        self.mode = Mode::Off;
        (self.demo_step, self.demo_line, self.demo_wait, self.demo_target) = (0, 0, 0, 0);
        self.enemies_on = false;
        (self.breath, self.breath_way) = (0, 0);
        self.capture.done = false;
        self.restart = 0;
        self.star_speed.pace = 6;
        self.clear_flights();
        self.clear_sprites();
        self.reset_jobs();
        if self.credits_seen > 0 {
            self.mode = Mode::Ready;
            self.then(&[Step::Credit]);
        } else {
            self.mode = Mode::Title;
            self.jobs.demo = true;
            self.then(&[Step::WhileTitle]);
        }
    }

    fn show_credit_screen(&mut self) {
        let tables = self.tables.clone();
        self.enemies_on = false;
        self.screen.text(&tables, text::COPYRIGHT);
        self.screen.text(&tables, text::PUSH_START);
        self.demo_sprites = SHIP_SAMPLES;
        let [first, every] = self.options.extra;
        for (i, tens) in [first, every, every].into_iter().enumerate() {
            let at = self.screen.text(&tables, text::FIRST_BONUS + i) + 2 * RIGHT;
            let at = self.screen.number(u16::from(tens), at);
            self.screen.text_at(&tables, text::POINTS, at);
            self.show_sample();
        }
        self.then(&[Step::WhileCredit]);
    }

    fn begin_game(&mut self) {
        self.screen.clear();
        self.clear_sprites();
        self.player = Player { ships: self.options.spare, ..Player::default() };
        self.other = self.player;
        self.star_speed.ship_shown = false;
        self.cues[MUTE] = 0;
        self.cues[cue::START] = 1;
        self.jobs.stars = true;
        self.other_jobs.stars = true;
        self.scores = [0; 2];
        self.show_scores();
        self.prepare_missiles();
        self.screen.text(&self.tables, text::PLAYER_1);
        self.then(&[Step::Wait(3, Some(8)), Step::FirstShip]);
    }

    fn end_game(&mut self) {
        let who = usize::from(self.player.number);
        if self.two_players {
            self.screen.text_at(&self.tables, text::PLAYER_1 + who, 0x24E);
        }
        self.then(&[
            Step::Text(text::GAME_OVER),
            PAUSE,
            PAUSE,
            Step::BeamOff,
            Step::Results,
            Step::Wait(2, Some(14)),
            Step::BestScores,
            Step::MusicOver,
            Step::AfterResults,
        ]);
    }

    /// A challenging stage is over: what were its hits worth?
    fn end_challenge(&mut self) {
        let perfect = self.group_hits == 40;
        self.cues[if perfect { cue::PERFECT } else { cue::RESULTS }] = 1;
        self.then(&[
            PAUSE,
            PAUSE,
            Step::Erase(0x3B0),
            Step::Erase(0x3B3),
            Step::Text(text::SPACES),
            Step::NextStage,
        ]);
        if perfect {
            self.then(&[Step::Perfect]);
            for blink in 0..7 {
                let word = if blink % 2 == 0 { text::PERFECT } else { text::SPACES };
                self.then(&[Step::Beat(true), Step::Text(word), Step::Beat(false)]);
            }
        } else {
            self.then(&[Step::Text(text::BONUS), PAUSE, Step::BonusCount]);
        }
        self.then(&[PAUSE, Step::Text(text::HITS), PAUSE, Step::HitCount, PAUSE]);
    }

    /// STAGE and its number, and its badges one by one.
    fn announce_stage(&mut self) {
        let tables = self.tables.clone();
        let stage = &mut self.player.stage;
        // The original breaks down after stage 255. This goes round the last
        // four.
        *stage = stage.checked_add(1).unwrap_or(252);
        self.player.stage_kind = stage.wrapping_add(1) & 3;
        if self.challenging() {
            self.screen.text(&tables, text::CHALLENGING);
            self.cues[cue::CHALLENGE] = 1;
            self.group_left = 8;
        } else {
            let at = self.screen.text(&tables, text::STAGE);
            self.screen.number(u16::from(self.player.stage), at);
            self.group_left = 0;
        }
        self.timers[2] = 3;
        self.enemies_on = true;
        self.then(&[Step::SpareShips, Step::Wait(2, None), Step::SetUp]);
        self.lay_badges(true);
    }

    /// Fifties, then a pair of tens, a five and ones, from the right.
    fn lay_badges(&mut self, clicks: bool) {
        for row in [0x02, 0x22] {
            self.screen.tiles[row..row + 18].iter_mut().filter(|t| **t < 0x4A).for_each(|t| *t = BLANK);
        }
        let (fifties, rest) = (self.player.stage / 50, self.player.stage % 50);
        let (tens, ones) = (rest / 10, rest % 10);
        let ones_wide = if ones >= 5 { ones - 4 } else { ones };
        let tens_wide = if tens % 2 != 0 { 2 } else { tens };
        self.badge_at = 1 + usize::from(2 * fifties + ones_wide + tens_wide);
        let mut badges = Vec::new();
        // Wide ones are two pieces, and only the first clicks.
        let mut wide = |tile: u8| badges.extend([Step::Badge(tile, clicks, None), Step::Badge(tile + 2, false, None)]);
        (0..fifties).for_each(|_| wide(0x46));
        match tens {
            0 => {}
            4 => {
                wide(0x42);
                wide(0x3A);
            }
            _ => wide(0x36 + 4 * tens),
        }
        if ones >= 5 {
            badges.push(Step::Badge(0x38, clicks, None));
        }
        badges.extend((0..ones % 5).map(|_| Step::Badge(0x36, clicks, None)));
        self.then(&badges);
    }

    fn draw_badge(&mut self, tile: u8) {
        for (at, tile) in [(self.badge_at, tile), (self.badge_at + 0x20, tile + 1)] {
            self.screen.tiles[at] = tile;
            self.screen.colours[at] = if ((tile & !1) + 2) & 12 == 8 { 1 } else { 2 };
        }
        self.badge_at -= 1;
    }

    pub(super) fn set_up_stage(&mut self) {
        self.timers[2] = 0x78;
        self.dress_enemies();
        self.plan_waves();
        self.timers[0] = 2;
        self.place_formation(0);
        self.notices = [0; 48];
        self.group_hits = 0;
        self.trio[0] = 0;
        self.jobs.breathing = false;
        self.jobs.dives = false;
        self.jobs.bonus_bee = false;
        self.jobs.hits = true;
        self.jobs.waves = true;
        self.jobs.swaying = true;
        let player = &mut self.player;
        (player.boss_dives, player.bee_wait, player.wave) = (0, 0, 0);
        (player.launching, player.sway_ends) = (false, false);
        (player.bee, player.captor) = (1, 1);
        player.boss_worth = [[1, 0xB5]; 4];
        self.other.bee = 1;
        self.set_difficulty();
    }

    /// The two players' enemies, jobs and all change places.
    fn change_player(&mut self) {
        self.player.saved_pulse = self.cues[cue::PULSE];
        self.player.saved_wait = self.timers[2];
        std::mem::swap(&mut self.player, &mut self.other);
        std::mem::swap(&mut self.jobs, &mut self.other_jobs);
        for (i, away) in self.away.iter_mut().enumerate() {
            let sprite = &mut self.sprites[i];
            let look = match self.things[i].state {
                State::Home => sprite.code & 0x78 | sprite.colour & 7 | 0x80,
                _ => sprite.code & 0x7F,
            };
            let back = std::mem::replace(away, look);
            if back & 0x80 != 0 {
                (sprite.code, sprite.colour) = ((back & 0x78) + 6, back & 7);
                self.things[i].state = State::Home;
            } else {
                (sprite.code, sprite.x) = (back, 0);
                self.things[i].state = State::Gone;
            }
        }
        self.set_difficulty();
        self.timers[2] = self.player.saved_wait;
        self.cues[cue::PULSE] = self.player.saved_pulse;
        self.show_spare_ships();
        let begun = self.player.saved_count != 0;
        if begun {
            self.plan_waves();
        }
        self.place_formation(0x3F);
        if begun {
            self.then(&[Step::March, Step::Marched, Step::NamePlayer, Step::Respawn]);
        } else {
            self.then(&[Step::Splash, Step::NamePlayer, Step::Respawn]);
        }
        self.then(&[Step::SpareShips]);
        self.lay_badges(false);
    }
}
