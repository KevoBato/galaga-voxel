//! What each stage sends, and how hard it is.
use super::*;

const RANKS: usize = 0x2C65;
const CHOICES: usize = 0x26A8;
const CHALLENGE_CHOICES: usize = 0x26EC;
const WAVES: usize = 0x26F4;
const CHALLENGES: usize = 0x27DE;
const ORDER: usize = 0x286E;
const GROUP_BONUS: usize = 0x2900;
const RAISED: usize = 0x2908;
const GUEST_LOOKS: usize = 0x290E;
const PATHS: usize = 0x2A3C;
const ENTRANCES: usize = 0x2A6C;

/// Marks in the list of waves.
const NEW_WAVE: u8 = 0x7E;
pub(super) const END: u8 = 0x7F;

/// Stages past the last in a table go round its last four.
fn within(mut stage: u8, count: u8) -> u8 {
    while stage >= count {
        stage -= 4;
    }
    stage
}

impl World {
    pub(super) fn challenging(&self) -> bool {
        self.player.stage_kind == 0
    }

    pub(super) fn set_difficulty(&mut self) {
        let stage = self.player.stage;
        let table = Tables::word(&self.tables.main, RANKS + 2 * usize::from(self.options.rank));
        // Someone who has yet to begin is on stage 0.
        let row = &self.tables.main[table + 5 * usize::from(within(stage.max(1), 0x1B) - 1)..][..5];
        let n = |i: usize| if i.is_multiple_of(2) { row[i / 2] >> 4 } else { row[i / 2] & 15 };
        self.stage = Stage {
            bombing: n(0),
            boss_pace: n(1),
            moth_pace: n(2),
            bee_pace: n(3),
            divers: n(4),
            late_divers: n(5),
            beam_pause: n(6),
            nonstop_below: n(7),
            loops: [n(8), n(9)],
            bonus_bee_below: if stage < 3 || stage & 3 == 3 { 0 } else { 10 },
        };
        self.dive_timers = [0x16, 2, 2];
        self.star_speed.most = ((stage.min(16) << 2) & 0x70) + 0x40;
    }

    /// Lines up everyone who is to come in this stage.
    pub(super) fn plan_waves(&mut self) {
        let stage = self.player.stage;
        let main = &self.tables.main;
        let row = |from: usize| usize::from(main[from]);
        let level = within(stage, 0x17);
        let mut at = if level & 3 == 3 {
            CHALLENGES + row(CHALLENGE_CHOICES + usize::from(stage >> 2 & 7))
        } else {
            let choice = level - (level >> 2) - 1;
            WAVES + row(CHOICES + 17 * usize::from(self.options.rank) + usize::from(choice))
        };
        self.bomb_wait = main[at];
        self.wave_bomb_bits = main[at + 1];
        at += 2;
        let tables = self.tables.clone();
        let main = &tables.main;
        let mut order = main[ORDER..ORDER + 40].iter().copied();
        let mut to = 0;
        let mut list = self.wave_list;
        let mut add = |v: u8| {
            list[to] = v;
            to += 1;
        };
        while main[at] != 0xFF {
            add(NEW_WAVE);
            let team = self.pick_team(main[at], &mut order);
            let (one, two) = (main[at + 1], main[at + 2]);
            for (a, b) in team[..8].iter().zip(&team[8..]).take_while(|(a, _)| **a != 0xFF) {
                [one, *a, two, *b].into_iter().for_each(&mut add);
            }
            // The original makes the team up where the first flight is kept.
            let f = &mut self.flights[0];
            (f.to_y, f.to_x, f.speeds, f.turn) = (team[6], team[7], [team[10], team[11]], team[12]);
            (f.bomb_wait, f.bomb_bits) = (team[14], team[15]);
            at += 3;
        }
        if self.player.no_capture && !self.player.double && !self.challenging() {
            // A captured ship comes along with the last wave.
            let path = list[to - 4];
            list[to] = path;
            list[to + 1] = 4;
            to += 2;
            self.sprites[2].code = 0x80 + RED_SHIP;
        }
        list[to] = END;
        self.wave_list = list;
    }

    /// Eight of the formation's enemies, with some guests put in at random
    /// places. They come in pairs: the first of each, then the second.
    fn pick_team(&mut self, mut guests: u8, order: &mut impl Iterator<Item = u8>) -> [u8; 16] {
        let mut team = [0xFF; 16];
        let count = guests & 15;
        for n in (1..=count).rev() {
            let place = loop {
                let place = (self.chance() % ((count >> 1) + 4)) | ((n & 1) << 3);
                if team[usize::from(place)] == 0xFF {
                    break place;
                }
            };
            guests = guests.rotate_left(1);
            team[usize::from(place)] = n << 1 | (guests & 1) << 6 | 0x38;
        }
        let mut at = 0;
        for n in 0..8 {
            if n == 4 {
                at = 8;
            }
            while team[at] != 0xFF {
                at += 1;
            }
            team[at] = order.next().unwrap_or(0xFF);
            at += 1;
        }
        team
    }

    /// Gives every enemy its look. One bit of each code tells the later
    /// waves' colours of it from its place.
    pub(super) fn dress_enemies(&mut self) {
        let main = &self.tables.main;
        self.player.wave_at = 0;
        let (bees, moths) = if self.challenging() {
            let round = self.player.stage >> 2;
            let bonus = GROUP_BONUS + 2 * usize::from(if round >= 8 { 3 } else { round >> 1 });
            self.group_bonus = [main[bonus], main[bonus + 1]];
            let look = main[GUEST_LOOKS + usize::from(round & 7)];
            (look, look)
        } else {
            (0x36, 0x24)
        };
        for (n, i) in (BEES.start..MOTHS.end).enumerate() {
            let look = match i {
                _ if BEES.contains(&i) => bees,
                _ if MOTHS.contains(&i) => moths,
                _ => 0x10,
            };
            let high = main[RAISED + n / 8] << (n % 8) & 0x80;
            self.sprites[i].code = high | look >> 1;
        }
    }

    /// The next enemy of the waves sets out.
    pub(super) fn send_waves(&mut self) {
        let at = self.player.wave_at;
        let entrance = self.wave_list[at];
        if entrance == END {
            if self.flying == 0 {
                self.jobs.waves = false;
                self.jobs.bonus_bee = true;
                self.jobs.dives = true;
                self.player.sway_ends = true;
            }
            return;
        }
        if entrance == NEW_WAVE {
            return self.await_wave();
        }
        // The second of a pair comes at once.
        if entrance & 0x80 == 0 && self.ticks & 7 != 0 {
            return;
        }
        let Some(slot) = self.flights.iter().position(|f| !f.flying) else { return };
        let id = self.wave_list[at + 1];
        self.player.wave_at += 2;
        let who = usize::from(if id & 0x78 == 0x78 { id & !0x40 } else { id } / 2);
        self.things[who] = Thing { state: State::Coming, link: (slot * FLIGHT_STEP) as u8 };
        let bomb_bits = if id & 0x38 == 0x38 {
            let look = match id {
                _ if id & 0x40 != 0 => (0x10, 2),
                _ if self.player.wave == 2 => (0x08, 0),
                _ => (0x18, 3),
            };
            (self.sprites[who].code, self.sprites[who].colour) = look;
            0
        } else {
            let sprite = &mut self.sprites[who];
            let look = sprite.code;
            (sprite.code, sprite.colour) = (look & 0x78, look & 7);
            if look & 0x80 != 0 { self.wave_bomb_bits } else { 0 }
        };
        let choice = usize::from(entrance << 1 & 0x7F);
        let main = &self.tables.main;
        let path = PATHS + choice;
        let from = ENTRANCES + 3 * usize::from(main[path + 1] >> 4 & 0x0E) + if entrance & 0x40 != 0 { 3 } else { 0 };
        self.flights[slot] = Flight {
            flying: true,
            mirrored: entrance & 0x40 != 0,
            homing: false,
            levelling: false,
            who,
            y: u16::from(main[from]) << 8,
            x: u16::from(main[from + 1]) << 8,
            angle: u16::from(main[from + 2]) << 8,
            path: u16::from(main[path + 1] & 0x1F) << 8 | u16::from(main[path]),
            left: 1,
            bomb_wait: if choice & 2 != 0 { 0x44 } else { 8 },
            bomb_bits,
            ..self.flights[slot]
        };
    }

    /// The next wave waits for the last to be home, and a moment more.
    fn await_wave(&mut self) {
        if !self.player.launching {
            return;
        }
        if self.flying != 0 {
            self.timers[0] = 2;
            return;
        }
        if self.challenging() && self.timers[0] != 0 {
            if self.timers[0] == 1 {
                self.group_left = 8;
            }
            return;
        }
        self.player.wave_at += 1;
        self.player.wave += 1;
    }
}
