//! The game itself. Nothing here imitates the arcade board: the ROM set is
//! read only for its pictures, tables, flight paths, words and notes.
mod beam;
#[cfg(feature = "check")]
pub mod compare;
mod demo;
mod dives;
mod flow;
mod formation;
mod hits;
mod motion;
pub mod noise;
pub mod panel;
mod score;
pub mod screen;
mod ship;
pub mod stars;
pub mod synth;
mod tunes;
pub mod video;
mod waves;

use std::sync::Arc;

use crate::rom::Roms;
use flow::Step;
use panel::{Controls, Panel};
use screen::Screen;
use tunes::Tunes;

/// The parts of the ROM set the game reads.
pub struct Tables {
    /// Words, formation places, waves, difficulty and scripts for the demo.
    pub main: Vec<u8>,
    /// The enemies' flight paths.
    pub paths: Vec<u8>,
    /// Notes.
    pub notes: Vec<u8>,
}

impl Tables {
    pub fn new(roms: &Roms) -> Self {
        let part = |from: usize, long: usize| roms.0[from..from + long].to_vec();
        Self { main: part(0, 0x4000), paths: part(0x4000, 0x1000), notes: part(0x5000, 0x1000) }
    }

    pub fn word(table: &[u8], at: usize) -> usize {
        usize::from(table[at]) | usize::from(table[at + 1]) << 8
    }
}

/// How many of everything there is. Places in `things`:
pub const THINGS: usize = 64;
pub const CAPTURED: std::ops::Range<usize> = 0..4;
pub const BEES: std::ops::Range<usize> = 4..24;
pub const BOSSES: std::ops::Range<usize> = 24..28;
/// Enemies that only fly past, and those a bee splits into.
pub const GUESTS: std::ops::Range<usize> = 28..32;
pub const MOTHS: std::ops::Range<usize> = 32..48;
/// All that can be shot.
pub const ENEMIES: std::ops::Range<usize> = 0..48;
/// The second ship of a pair, then the ship.
pub const TWIN: usize = 48;
pub const SHIP: usize = 49;
pub const SHOTS: std::ops::Range<usize> = 50..52;
pub const BOMBS: std::ops::Range<usize> = 52..60;

/// Colours that mean something.
pub const GREEN_BOSS: u8 = 0;
pub const BLUE_BOSS: u8 = 1;
pub const RED_SHIP: u8 = 7;
pub const WHITE_SHIP: u8 = 9;
pub const BOMB_COLOUR: u8 = 11;

/// How a sprite is drawn.
pub const TALL_AND_WIDE: u8 = 12;
pub const WIDE: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sprite {
    pub code: u8,
    pub colour: u8,
    /// 0 is out of sight.
    pub x: u8,
    /// 0 to 511, down.
    pub y: u16,
    /// 1 upside down, 2 left to right, 4 tall, 8 wide.
    pub flags: u8,
}

impl Sprite {
    pub fn move_y(&mut self, by: i16) {
        self.y = self.y.wrapping_add_signed(by) & 0x1FF;
    }

    pub fn hide(&mut self) {
        (self.x, self.flags) = (0, 0);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum State {
    /// A captured ship that was set free.
    Freed = 0,
    /// In its place in the formation.
    Home = 1,
    /// Turning upright, just home.
    Turning = 2,
    Arriving = 3,
    Exploding = 4,
    /// Showing what it was worth.
    Worth = 5,
    /// A shot or a bomb.
    Missile = 6,
    Coming = 7,
    ShipExploding = 8,
    Diving = 9,
    #[default]
    Gone = 0x80,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thing {
    pub state: State,
    /// Its place in `flights` (times 20), or what is left of its explosion.
    pub link: u8,
}

impl Thing {
    pub fn flight(&self) -> usize {
        usize::from(self.link) / FLIGHT_STEP
    }
}

/// `Thing::link` counts flights in these.
pub const FLIGHT_STEP: usize = 20;

/// Something on a flight path. Places are in 128ths of two pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flight {
    pub flying: bool,
    /// Turns the other way.
    pub mirrored: bool,
    /// On its way to its place in the formation.
    pub homing: bool,
    /// Goes on with its path once it is level with `to_y`.
    pub levelling: bool,
    pub who: usize,
    /// Up from the bottom.
    pub y: u16,
    pub x: u16,
    /// 1024 to a turn.
    pub angle: u16,
    pub to_y: u8,
    pub to_x: u8,
    /// The next step in the flight paths.
    pub path: u16,
    /// Speeds on odd ticks and on even ones.
    pub speeds: [u8; 2],
    pub turn: u8,
    /// Ticks left in this step.
    pub left: u8,
    pub bomb_wait: u8,
    /// A bit for each chance to bomb.
    pub bomb_bits: u8,
    /// How far the formation is from where it stands.
    pub drift_x: u8,
    pub drift_y: u8,
}

/// A row or column of the formation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line {
    pub at: u16,
    pub shift: u8,
    pub start: u8,
}

/// A bomb's way to the side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fall {
    pub rate: u8,
    pub rest: u8,
}

/// A dive about to begin: who (and 128 to mirror it) and its flight path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    pub who: u8,
    pub path: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Off = 0,
    Title = 1,
    /// There is a credit.
    Ready = 2,
    Playing = 3,
}

/// Jobs that are done each tick only while they are on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Jobs {
    pub demo: bool,
    pub demo_ship: bool,
    pub bonus_bee: bool,
    /// Sets how often they dive.
    pub pacing: bool,
    pub waves: bool,
    pub breathing: bool,
    pub swaying: bool,
    pub hits: bool,
    pub marching: bool,
    pub dives: bool,
    pub captured: bool,
    pub stars: bool,
    pub steering: bool,
    pub firing: bool,
    pub beam: bool,
    pub beam_aim: bool,
    pub pulling: bool,
    pub rescue: bool,
}

/// How hard a stage is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stage {
    pub bombing: u8,
    pub boss_pace: u8,
    pub moth_pace: u8,
    pub bee_pace: u8,
    pub divers: u8,
    pub late_divers: u8,
    pub beam_pause: u8,
    /// With fewer enemies than this they never stop diving.
    pub nonstop_below: u8,
    pub loops: [u8; 2],
    pub bonus_bee_below: u8,
}

/// What each player has. The one waiting has theirs in `World::other`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Player {
    pub number: u8,
    /// Spare ships; 255 once they are all lost.
    pub ships: u8,
    pub stage: u8,
    /// The next enemy of the waves.
    pub wave_at: usize,
    pub sway_ends: bool,
    /// 0 in a challenging stage.
    pub stage_kind: u8,
    pub wave: u8,
    pub double: bool,
    /// Twice the place of the boss with the beam, or of the ship it lost; 1
    /// for none.
    pub captor: u8,
    pub captor_flight: u8,
    pub beam_pause: u8,
    /// No boss may use the beam now.
    pub no_capture: bool,
    pub boss_dives: u8,
    /// Twice the place of the bee that splits; 1 for none.
    pub bee: u8,
    pub bee_colours: [u8; 2],
    /// Bonus and picture for each boss shot in a dive.
    pub boss_worth: [[u8; 2]; 4],
    /// Ten thousands of the next extra ship.
    pub next_ship: u8,
    pub saved_wait: u8,
    pub bee_wait: u8,
    pub launching: bool,
    pub saved_count: u8,
    pub hits: u16,
    pub shots: u16,
    pub saved_pulse: u8,
}

/// What sounds are asked for, by the places the notes have them in.
pub mod cue {
    pub const PULSE: usize = 0;
    pub const GREEN_HIT: usize = 4;
    pub const BEAM: usize = 5;
    pub const BEAM_SHIP: usize = 6;
    pub const LOST_FRIEND: usize = 7;
    pub const COIN: usize = 8;
    pub const CAPTURED: usize = 9;
    pub const EXTRA_SHIP: usize = 10;
    pub const START: usize = 11;
    pub const BEST: usize = 12;
    pub const CHALLENGE: usize = 13;
    pub const RESULTS: usize = 14;
    pub const SHOT: usize = 15;
    pub const TOP_FIVE: usize = 16;
    pub const RESCUED: usize = 17;
    pub const BONUS_BEE: usize = 18;
    pub const DIVE: usize = 19;
    pub const PERFECT: usize = 20;
    pub const BADGE: usize = 21;
    pub const BEST_AFTER: usize = 22;
}

/// What the beam and the captured ship are doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Capture {
    /// Where the beam is.
    pub x: u8,
    /// Its step, and 64 once it has the ship, 128 when the boss is shot.
    pub step: u8,
    pub wait: u8,
    pub pulling: bool,
    pub done: bool,
    /// The ship has reached the boss.
    pub docked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StarSpeed {
    pub ship_shown: bool,
    pub backward: bool,
    pub most: u8,
    pub now: u8,
    pub rest: u8,
    pub pace: u8,
}

/// The table of best scores: five scores and five sets of initials.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Best {
    pub score: u32,
    pub name: [u8; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Ships to begin with, less one.
    pub spare: u8,
    /// Ten thousands of the first extra ship and of those after it.
    pub extra: [u8; 2],
    /// 0 to 3, but not in order: see `game::DIFFICULTIES`.
    pub rank: u8,
}

pub struct World {
    pub(crate) tables: Arc<Tables>,
    pub options: Options,
    pub mode: Mode,
    pub screen: Screen,
    pub things: [Thing; THINGS],
    pub sprites: [Sprite; THINGS],
    /// The sprites as they are on show, a tick behind.
    pub shown: [Sprite; THINGS],
    pub flights: [Flight; 12],
    pub columns: [Line; 10],
    pub rows: [Line; 6],
    pub player: Player,
    pub other: Player,
    /// The other player's enemies, and their jobs.
    pub away: [u8; 48],
    pub other_jobs: Jobs,
    pub jobs: Jobs,
    /// The ship can be hit.
    pub ship_hits: bool,
    pub stage: Stage,
    pub two_players: bool,
    pub scores: [u32; 2],
    pub top: u32,
    pub best: [Best; 5],

    pub ticks: u8,
    /// Counts at 2 and 4 a second.
    pub clocks: [u8; 2],
    /// Count down at 2 a second.
    pub timers: [u8; 4],
    /// Enemies shot, by worth, waiting to be scored; the last is hundreds.
    pub worth: [u8; 16],
    /// What each enemy shot is to show, or 0x81 for an explosion.
    pub notices: [u8; 48],
    pub enemies_on: bool,
    /// Places in the demo's script.
    pub demo_step: u8,
    pub demo_line: u8,
    pub demo_wait: u8,
    pub demo_target: u8,
    pub demo_script: usize,
    pub demo_sprites: usize,
    pub breath: u8,
    pub breath_way: u8,
    pub masks: [u8; 16],
    /// The stage must begin again: 1 for a ship lost, 2 for one captured.
    pub restart: u8,
    pub ship_spared: bool,
    pub group_bonus: [u8; 2],
    pub flying_now: u8,
    /// How many were flying last tick.
    pub flying: u8,
    pub group_hits: u8,
    pub group_left: u8,
    pub capture: Capture,
    pub half_step: bool,
    pub shot_ways: [u8; 2],
    pub alive_now: u8,
    pub alive: u8,
    pub nonstop: bool,
    pub drops: [Fall; 8],
    pub dive_timers: [u8; 3],
    pub dive_waits: [u8; 3],
    pub bomb_bits: u8,
    pub launches: [Option<Launch>; 4],
    pub bomb_wait: u8,
    pub wave_bomb_bits: u8,
    /// Enemies still to come, with their paths.
    pub wave_list: [u8; 128],
    pub trio: [u8; 3],
    pub march: u8,
    pub star_speed: StarSpeed,
    /// Bits that choose the stars' speed and twinkling.
    pub star_bits: u8,
    pub stars_at: i32,

    pub cues: [u8; 32],
    /// Credits come in, for the coin sound.
    pub coins_heard: u8,
    pub bang: u8,

    pub panel: Panel,
    pub controls: Controls,
    pub credits_seen: u8,
    /// What comes next, last first.
    plan: Vec<Step>,
    badge_at: usize,
    entry: score::Entry,
    pub(crate) tunes: Tunes,
    seed: u32,
    /// For checking: what chance has given.
    #[cfg(feature = "check")]
    pub rolls: Vec<u8>,
}

impl World {
    pub fn new(roms: &Roms, options: Options) -> Self {
        let tables = Arc::new(Tables::new(roms));
        let mut world = Self {
            tables,
            options,
            mode: Mode::Off,
            screen: Screen::default(),
            things: [Thing::default(); THINGS],
            sprites: [Sprite::default(); THINGS],
            shown: [Sprite::default(); THINGS],
            flights: [Flight::default(); 12],
            columns: Default::default(),
            rows: Default::default(),
            player: Player::default(),
            other: Player::default(),
            away: [0; 48],
            other_jobs: Jobs::default(),
            jobs: Jobs::default(),
            ship_hits: false,
            stage: Stage::default(),
            two_players: false,
            scores: [0; 2],
            top: 0,
            best: Default::default(),
            ticks: 0,
            clocks: [0; 2],
            timers: [0; 4],
            worth: [0; 16],
            notices: [0; 48],
            enemies_on: false,
            demo_step: 0,
            demo_line: 0,
            demo_wait: 0,
            demo_target: 0,
            demo_script: 0,
            demo_sprites: 0,
            breath: 0,
            breath_way: 0,
            masks: [0; 16],
            restart: 0,
            ship_spared: false,
            group_bonus: [0; 2],
            flying_now: 0,
            flying: 0,
            group_hits: 0,
            group_left: 0,
            capture: Capture::default(),
            half_step: false,
            shot_ways: [0; 2],
            alive_now: 0,
            alive: 0,
            nonstop: false,
            drops: Default::default(),
            dive_timers: [0; 3],
            dive_waits: [0; 3],
            bomb_bits: 0,
            launches: [None; 4],
            bomb_wait: 0,
            wave_bomb_bits: 0,
            wave_list: [0; 128],
            trio: [0; 3],
            march: 0,
            star_speed: StarSpeed::default(),
            star_bits: 0,
            stars_at: stars::AT_START,
            cues: [0; 32],
            coins_heard: 0,
            bang: 0,
            panel: Panel::default(),
            controls: Controls::default(),
            credits_seen: 0,
            plan: Vec::new(),
            badge_at: 0,
            entry: Default::default(),
            tunes: Tunes::default(),
            seed: 0x1981_0915,
            #[cfg(feature = "check")]
            rolls: Vec::new(),
        };
        world.switch_on();
        world
    }

    /// All that happens in a tick but the sound. `bang` is then set if the
    /// ship was hit.
    pub fn tick(&mut self, controls: Controls) {
        self.stars_at = stars::advance(self.stars_at, self.star_bits);
        self.shown = self.sprites;
        self.count_ticks();
        self.choose_stars();
        if self.jobs.demo { self.demo() }
        if self.jobs.demo_ship { self.demo_ship() }
        self.fly();
        if self.jobs.bonus_bee { self.bonus_bee() }
        if self.jobs.pacing { self.pace_dives() }
        if self.jobs.waves { self.send_waves() }
        if self.jobs.breathing { self.breathe() }
        if self.jobs.swaying { self.sway() }
        if self.jobs.hits { self.take_hits() }
        self.move_shots();
        self.animate(self.ticks);
        self.move_bombs();
        if self.jobs.marching { self.march() }
        self.blink_names();
        if self.jobs.dives { self.launch_dives() }
        if self.jobs.captured { self.carry_off() }
        if self.jobs.stars { self.pace_stars() }
        if self.jobs.steering { self.steer(self.controls.stick, self.player.double) }
        if self.jobs.firing { self.pull_trigger() }
        self.count_down();
        if self.jobs.beam { self.beam() }
        if self.jobs.beam_aim { self.aim_beam() }
        if self.jobs.pulling { self.pull_ship() }
        if self.jobs.rescue { self.rescue() }
        self.watch_credits();
        self.check_ship();
        self.controls = controls;
        self.bang = std::mem::take(&mut self.cues[BANG]);
        self.go_on();
    }

    fn count_ticks(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        let [slow, fast] = &mut self.clocks;
        match self.ticks & 31 {
            0 => {
                *slow = slow.wrapping_add(1);
                *fast = (*fast | 1).wrapping_add(1);
            }
            1 => *fast = fast.wrapping_add(1),
            _ => {}
        }
        self.nonstop = self.jobs.firing && self.alive < self.stage.nonstop_below;
    }

    fn count_down(&mut self) {
        if self.clocks[1] & 1 == 0 {
            self.timers.iter_mut().for_each(|t| *t = t.saturating_sub(1));
        }
    }

    /// A number from 0 to 127 by chance.
    fn roll(&mut self) -> u8 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed & 0x7F) as u8
    }

    fn chance(&mut self) -> u8 {
        let rolls = [self.roll(), self.roll()];
        #[cfg(feature = "check")]
        self.rolls.extend(rolls);
        let from = self.tables.main[0x100 + usize::from(rolls[0].wrapping_add(self.ticks))];
        from.wrapping_add(rolls[1])
    }

    pub fn voices(&self) -> [synth::Voice; 3] {
        self.tunes.voices
    }

    fn clear_flights(&mut self) {
        self.flights = Default::default();
    }

    fn clear_sprites(&mut self) {
        for (sprite, thing) in self.sprites.iter_mut().zip(&mut self.things) {
            (sprite.x, sprite.y, sprite.flags) = (0, 0, 0);
            *thing = Thing { state: State::Gone, link: 0x80 };
        }
    }
}

/// The ship's explosion is asked for with the cues, and turning the sound off.
const BANG: usize = 25;
const MUTE: usize = 23;

/// 17 steps of long division, as the tables expect it: `n / by` and the rest.
fn divide(n: u16, by: u8) -> (u16, u8) {
    let (mut n, mut rest, mut carry) = (n, 0u8, false);
    for _ in 0..17 {
        let over = rest & 0x80 != 0;
        rest = rest << 1 | u8::from(carry);
        let fits = over || rest >= by;
        if fits {
            rest = rest.wrapping_sub(by);
        }
        carry = n & 0x8000 != 0;
        n = n << 1 | u16::from(fits);
    }
    (n, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_works() {
        for n in (0..=65535).step_by(77) {
            for by in 1..=255 {
                assert_eq!(divide(n, by), (n / u16::from(by), (n % u16::from(by)) as u8), "{n} / {by}");
            }
        }
    }
}
