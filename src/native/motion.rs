//! Enemies in flight. Each follows a path: steps of speed, turn and time,
//! with marks between them for what else to do.
use super::*;

/// What a flight does after reading its path.
enum Next {
    /// Reads on.
    Read(usize),
    /// Stays where it is for this tick, and reads on from there in the next.
    Hold(usize),
    Move,
    Stop,
}

/// The path marks, from 0xEF up.
mod mark {
    pub const IF_NONSTOP_LOOP: u8 = 0xEF;
    pub const IF_LOOP: u8 = 0xF0;
    pub const LEVEL_WITH_PLACE: u8 = 0xF1;
    pub const SPLIT: u8 = 0xF2;
    pub const AIM: u8 = 0xF3;
    pub const AIM_BEAM: u8 = 0xF4;
    pub const ARRIVE: u8 = 0xF5;
    pub const BEGIN_AGAIN: u8 = 0xF6;
    pub const IF_GUEST: u8 = 0xF7;
    pub const TO_TOP: u8 = 0xF8;
    pub const OVER_PLACE: u8 = 0xF9;
    pub const UNLESS_NONSTOP: u8 = 0xFA;
    pub const HOME: u8 = 0xFB;
    pub const UNTIL_LEVEL: u8 = 0xFC;
    pub const GO_TO: u8 = 0xFD;
    pub const AIM_DIVE: u8 = 0xFE;
}

const TOP: u16 = 0x9C00;

/// A byte moved to the high end: whole steps of two pixels.
fn high(v: u8) -> u16 {
    u16::from(v) << 8
}

fn low_only(v: u16) -> u16 {
    v & 0xFF
}

fn negated_if(v: u8, negate: bool) -> u8 {
    if negate { v.wrapping_neg() } else { v }
}

/// Close enough: the same, or one apart.
fn near(a: u8, b: u8) -> bool {
    (a.wrapping_sub(b) as i8).unsigned_abs() <= 1
}

/// The way from (`x`, `y`) to (`to_x`, `to_y`), 2048 to a turn.
fn direction(to_y: u8, to_x: u8, y: u8, x: u8) -> u16 {
    let (mut wide, left) = to_x.overflowing_sub(x);
    let mut quarter = u8::from(left);
    if left {
        wide = wide.wrapping_neg();
    }
    let (mut tall, down) = to_y.overflowing_sub(y);
    if down {
        quarter = (quarter ^ 1) | 2;
        tall = tall.wrapping_neg();
    }
    let steep = tall < wide;
    let eighth = quarter << 1 | u8::from(!(steep ^ (quarter & 1 != 0)));
    let (more, less) = if steep { (wide, tall) } else { (tall, wide) };
    let [whole, mut part] = divide(high(less), more).0.to_be_bytes();
    if (whole ^ eighth) & 1 != 0 {
        part = !part;
    }
    high(eighth) | u16::from(part)
}

impl World {
    fn path(&self, at: usize) -> u8 {
        self.tables.paths[at & 0xFFF]
    }

    fn path_word(&self, at: usize) -> usize {
        usize::from(self.path(at)) | usize::from(self.path(at + 1)) << 8
    }

    /// Everyone in flight moves on.
    pub(super) fn fly(&mut self) {
        self.flying = std::mem::take(&mut self.flying_now);
        for i in 0..self.flights.len() {
            if !self.flights[i].flying {
                continue;
            }
            self.flying_now += 1;
            let mut f = self.flights[i];
            match self.things[f.who].state {
                State::Arriving | State::Diving | State::Coming => self.follow(i, &mut f),
                _ => self.leave(&mut f),
            }
            self.flights[i] = f;
        }
    }

    fn leave(&mut self, f: &mut Flight) {
        self.things[f.who].state = State::Gone;
        self.sprites[f.who].x = 0;
        (f.flying, f.mirrored, f.homing, f.levelling) = (false, false, false, false);
    }

    fn follow(&mut self, i: usize, f: &mut Flight) {
        f.left = f.left.wrapping_sub(1);
        if f.left == 0 {
            let mut at = usize::from(f.path);
            loop {
                let step = self.path(at);
                let next = if step < mark::IF_NONSTOP_LOOP { self.step(f, at) } else { self.obey(step, i, f, at) };
                match next {
                    Next::Read(on) => at = on,
                    Next::Hold(on) => {
                        f.path = on as u16;
                        f.left = 1;
                        return;
                    }
                    Next::Move => break,
                    Next::Stop => return self.leave(f),
                }
            }
        }
        self.travel(f);
    }

    /// Two speeds, a turn, and for how long.
    fn step(&self, f: &mut Flight, at: usize) -> Next {
        let speeds = self.path(at);
        f.speeds = [speeds & 15, speeds >> 4];
        f.turn = negated_if(self.path(at + 1), f.mirrored);
        f.left = self.path(at + 2);
        f.path = at as u16 + 3;
        Next::Move
    }

    fn obey(&mut self, step: u8, i: usize, f: &mut Flight, at: usize) -> Next {
        let jump_if = |world: &Self, yes: bool| if yes { world.path_word(at + 1) } else { at + 3 };
        match step {
            mark::IF_NONSTOP_LOOP => Next::Hold(jump_if(self, self.stage.loops[1] != 0)),
            mark::IF_LOOP => Next::Hold(jump_if(self, self.stage.loops[0] != 0)),
            mark::LEVEL_WITH_PLACE => {
                let start = self.rows[self.home_of(f.who).0].start;
                f.y = low_only(f.y) | high(start.wrapping_add(0x20));
                Next::Hold(at + 1)
            }
            mark::SPLIT => {
                self.split(f, at);
                Next::Read(at + 3)
            }
            mark::AIM => {
                let ship = self.sprites[SHIP].x.clamp(0x1E, 0xD1) >> 1;
                let (away, left) = ship.overflowing_sub((f.x >> 8) as u8);
                let away = negated_if(away >> 1 | u8::from(left) << 7, f.mirrored).wrapping_add(0x18);
                let choice = if away & 0x80 != 0 { 0 } else { away.min(0x2F) / 6 };
                f.left = self.path(at + 1 + usize::from(choice));
                f.path = at as u16 + 9;
                Next::Move
            }
            mark::AIM_BEAM => {
                let ship = (self.sprites[SHIP].x.wrapping_add(3) & 0xF8) + 1;
                self.capture.x = match ship {
                    0..=0x28 => 0x29,
                    0xCA.. => 0xC9,
                    _ => ship,
                };
                f.angle = direction(0x48, self.capture.x >> 1, (f.y >> 8) as u8, (f.x >> 8) as u8) >> 1;
                self.capture.step = 0;
                self.jobs.beam_aim = true;
                self.player.captor_flight = (i * FLIGHT_STEP) as u8;
                Next::Read(at + 1)
            }
            mark::ARRIVE => {
                self.things[f.who].state = State::Arriving;
                Next::Read(at + 1)
            }
            mark::BEGIN_AGAIN => {
                let mut way = self.path(at + 1);
                if f.mirrored {
                    way = way.wrapping_add(0x80).wrapping_neg();
                }
                f.angle = u16::from(way) << 2;
                f.bomb_wait = 0x1E;
                f.bomb_bits = self.bomb_bits;
                Next::Hold(at + 2)
            }
            mark::IF_GUEST => Next::Read(jump_if(self, GUESTS.contains(&f.who))),
            mark::TO_TOP => {
                f.y = low_only(f.y) | TOP;
                Next::Hold(at + 1)
            }
            mark::OVER_PLACE => {
                let column = self.columns[self.home_of(f.who).1].at as u8;
                f.x = low_only(f.x) | high(column >> 1);
                if self.nonstop {
                    self.cues[cue::DIVE] = 1;
                }
                Next::Hold(at + 1)
            }
            mark::UNLESS_NONSTOP => Next::Read(jump_if(self, self.jobs.rescue || !self.nonstop)),
            mark::HOME => {
                self.head_home(f);
                Next::Read(at + 1)
            }
            mark::UNTIL_LEVEL => {
                (f.to_y, f.to_x) = (self.path(at + 1), 0);
                f.levelling = true;
                f.path = at as u16 + 2;
                Next::Move
            }
            mark::GO_TO => Next::Read(self.path_word(at + 1)),
            mark::AIM_DIVE => {
                let ship = match self.shown[SHIP].x {
                    0 => 0x80,
                    x => x,
                };
                let side = if f.mirrored { ship } else { ship.wrapping_neg().wrapping_add(0xF2) };
                f.left = self.path(at + usize::from(side.wrapping_add(0x0E) / 0x1E));
                f.path = at as u16 + 9;
                Next::Move
            }
            _ => Next::Stop,
        }
    }

    /// The special bee brings out another to fly with it.
    fn split(&mut self, f: &Flight, at: usize) {
        let Some(guest) = GUESTS.into_iter().find(|g| self.things[*g].state == State::Gone) else { return };
        (self.sprites[guest].code, self.sprites[guest].colour) = (self.sprites[f.who].code, self.sprites[f.who].colour);
        let Some(free) = self.flights.iter().rposition(|f| !f.flying) else { return };
        let path = self.path_word(at + 1) as u16;
        let old = self.flights[free];
        // It keeps the bombs and the turn of whoever flew here before.
        self.flights[free] = Flight {
            flying: f.flying,
            mirrored: f.mirrored,
            homing: f.homing,
            levelling: f.levelling,
            who: guest,
            y: f.y,
            x: f.x,
            angle: f.angle,
            path,
            speeds: [2, 1],
            left: 1,
            ..old
        };
        self.things[guest] = Thing { state: State::Diving, link: (free * FLIGHT_STEP) as u8 };
    }

    /// Turns toward its place, which moves with the formation.
    fn head_home(&mut self, f: &mut Flight) {
        self.things[f.who].state = State::Diving;
        let (row, column) = self.home_of(f.who);
        let (row, column) = (self.rows[row], self.columns[column]);
        (f.drift_x, f.drift_y) = (column.shift, row.shift);
        // From here on it flies as if the formation stood still.
        let half = |shift: u8| (i16::from(shift as i8) << 8) >> 1;
        f.y = f.y.wrapping_add_signed(half(row.shift));
        f.x = f.x.wrapping_sub(half(column.shift) as u16);
        (f.to_y, f.to_x) = (row.start, column.start >> 1);
        f.angle = direction(f.to_y, f.to_x, (f.y >> 8) as u8, (f.x >> 8) as u8) >> 1;
        f.homing = true;
    }

    fn travel(&mut self, f: &mut Flight) {
        if f.homing && near((f.y >> 8) as u8, f.to_y) && near((f.x >> 8) as u8, f.to_x) {
            self.arrive(f);
        } else {
            self.advance(f);
        }
        self.show_flight(f);
        f.bomb_wait = f.bomb_wait.wrapping_sub(1);
        if f.bomb_wait == 0 {
            let chance = f.bomb_bits & 1 != 0;
            f.bomb_bits >>= 1;
            if chance {
                self.drop_bomb(f);
            }
            f.bomb_wait = self.bomb_wait;
        }
    }

    fn advance(&mut self, f: &mut Flight) {
        if f.levelling && matches!(((f.y >> 8) as u8).wrapping_sub(f.to_y), 0 | 0xFF) {
            f.left = 1;
            f.levelling = false;
        }
        let angle = f.angle;
        f.angle = f.angle.wrapping_add_signed(i16::from(f.turn as i8));
        self.turn_picture(f.who, angle);
        let speed = f.speeds[usize::from(self.ticks & 1 == 0)];
        if speed > 0 {
            step_along(f, angle, speed);
        }
    }

    fn arrive(&mut self, f: &mut Flight) {
        (f.y, f.x) = (high(f.to_y), high(f.to_x));
        self.things[f.who].state = State::Turning;
        if matches!(self.sprites[f.who].colour & 7, 4..=6) {
            let [usual, _] = self.player.bee_colours;
            self.sprites[f.who].code = (usual & 0xF8) + 6;
            self.sprites[f.who].colour = usual & 7;
            self.player.bee = 1;
        }
        f.flying = false;
    }

    /// The picture nearest to how it is turned.
    fn turn_picture(&mut self, who: usize, angle: u16) {
        let [quarter, part] = angle.to_be_bytes();
        let part = if quarter & 1 != 0 { !part } else { part };
        let step = match part.checked_add(0x15) {
            None => 6,
            Some(p) => {
                let half = p >> 1;
                (half + (half >> 1)) >> 5
            }
        };
        let sprite = &mut self.sprites[who];
        sprite.code = sprite.code & 0xF8 | step & 7;
        let lower = quarter >> 1 & 1;
        sprite.flags = ((quarter & 1) ^ lower ^ 1) << 1 | lower;
    }

    fn show_flight(&mut self, f: &Flight) {
        let sprite = &mut self.sprites[f.who];
        sprite.x = (f.x >> 7) as u8;
        sprite.y = 0x1FF - (f.y.wrapping_add(0x4F00) >> 7);
        if f.homing {
            sprite.x = sprite.x.wrapping_add(f.drift_x);
            sprite.move_y(i16::from(f.drift_y as i8));
        }
    }

    fn drop_bomb(&mut self, f: &Flight) {
        if f.y < 0x4C00 || !self.jobs.firing || self.timers[1] != 0 {
            return;
        }
        let Some(k) = (0..8).find(|k| self.things[BOMBS.start + k].state == State::Gone) else { return };
        let bomb = BOMBS.start + k;
        let from = self.sprites[f.who];
        self.things[bomb].state = State::Missile;
        let sprite = &mut self.sprites[bomb];
        (sprite.flags, sprite.x, sprite.y) = (1, from.x, from.y);
        // Toward the ship: how far aside for each step down.
        let (aside, left) = self.sprites[SHIP].x.overflowing_sub(from.x);
        let aside = negated_if(aside, left);
        let (down, below) = 0x95u8.overflowing_sub((from.y >> 1) as u8);
        let down = negated_if(down, below);
        let (slope, _) = divide(high(aside) | (2 * bomb + 1) as u16, down);
        let rate = ((slope >> 2).wrapping_add(slope) >> 2).min(0x60) as u8;
        self.drops[k] = Fall { rate: rate >> 1 | u8::from(left) << 7, rest: 0 };
    }
}

/// Moves along one way by the speed, and along the other by how far it is
/// turned from it.
fn step_along(f: &mut Flight, angle: u16, speed: u8) {
    let [quarter, part] = angle.to_be_bytes();
    let quarter = quarter & 3;
    let past_half = part >> 7;
    let eighth = quarter << 1 | past_half;
    let mostly_y = (quarter ^ past_half) & 1 != 0;
    let along = i16::from(speed) * if (eighth + 1) & 4 != 0 { -128 } else { 128 };
    let slant = if past_half != 0 { part & 0x7F ^ 0x7F } else { part & 0x7F };
    let mut across = (u16::from(slant) * u16::from(speed)) as i16;
    if (eighth ^ 2).wrapping_sub(1) & 4 != 0 {
        across = -across;
    }
    let (first, second) = if mostly_y { (&mut f.y, &mut f.x) } else { (&mut f.x, &mut f.y) };
    *first = first.wrapping_add_signed(along);
    *second = second.wrapping_add_signed(across);
}
