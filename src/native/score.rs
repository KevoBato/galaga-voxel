//! Points, credits, and the table of the best scores.
use super::panel::Stick;
use super::screen::{digits, text, BLANK, RIGHT};
use super::*;

/// The best scores have six digits: a million counts as nothing.
const ROUND: u32 = 1_000_000;

/// Points for each kind of enemy, in the ROM: tens and hundreds.
const WORTH: usize = 0x07FB;
const SCORE_AT: [usize; 2] = [0x3F8, 0x3E3];
const TOP_AT: usize = 0x3ED;
const NAMES: [(usize, usize); 2] = [(0x3D9, 0x096E), (0x3C4, 0x0971)];
const CREDIT: usize = 0x09CF;

const ENTER_INITIALS: usize = 0x327F;
const HEROES: usize = 0x3345;
const HEADINGS: usize = 0x32B4;
const PLACES: usize = 0x32C5;
/// The three letters being chosen, and the scores' lines, on the screen.
const LETTERS_AT: usize = 0x149;
const LINES_AT: usize = 0x374;
const SECONDS_TO_CHOOSE: u8 = 0x28;

const FIRST: u8 = 0x0A;
const LAST: u8 = 0x23;
const DOT: u8 = 0x2A;

/// Choosing the letters of a name.
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    /// 1 for the best.
    place: usize,
    letter: usize,
    held: Stick,
    count: u8,
    tick: u8,
}

impl Default for Entry {
    fn default() -> Self {
        Self { place: 1, letter: 0, held: Stick { left: true, right: true }, count: 0, tick: 0 }
    }
}

impl World {
    pub(super) fn first_scores(&mut self) {
        let name = |i: usize| self.tables.main[0x2BF + i];
        self.best = std::array::from_fn(|i| Best { score: 20_000, name: [name(i), DOT, name(i)] });
        self.top = 20_000;
        for i in 0..17 {
            self.screen.put(0x3CB + i, self.tables.main[0xEB + i]);
        }
        self.show_top();
    }

    /// The five best as they are saved: six digits each, lowest first and
    /// blank past the highest, then their initials.
    pub fn score_table(&self) -> [u8; 45] {
        let mut table = [BLANK; 45];
        for (i, best) in self.best.iter().enumerate() {
            table[6 * i..][..6].copy_from_slice(&digits(best.score)[..6]);
            table[30 + 3 * i..][..3].copy_from_slice(&best.name);
        }
        table
    }

    pub fn set_score_table(&mut self, table: &[u8]) {
        self.best = std::array::from_fn(|i| {
            let digits = table[6 * i..][..6].iter().rev().filter(|d| **d < 10);
            Best {
                score: digits.fold(0, |n, d| 10 * n + u32::from(*d)),
                name: std::array::from_fn(|k| table[30 + 3 * i + k]),
            }
        });
        self.top = self.best[0].score;
        self.show_top();
    }

    pub(super) fn show_top(&mut self) {
        self.screen.score(self.top, TOP_AT, 6);
    }

    pub fn show_scores(&mut self) {
        self.screen.score(self.scores[0], SCORE_AT[0], 7);
        if self.two_players {
            self.screen.score(self.scores[1], SCORE_AT[1], 7);
        } else {
            self.screen.tiles[SCORE_AT[1]..SCORE_AT[1] + 7].fill(BLANK);
        }
        self.screen.tiles[0x3C3..0x3C7].fill(BLANK);
    }

    /// Scores all that was shot since the last time.
    pub(super) fn tally(&mut self) {
        let who = usize::from(self.player.number);
        let mut more = 0;
        for (i, count) in self.worth.iter_mut().enumerate() {
            let worth = self.tables.main[WORTH + 15 - i];
            more += u32::from(std::mem::take(count)) * (10 * u32::from(worth & 15) + 100 * u32::from(worth >> 4));
        }
        if more > 0 {
            self.scores[who] += more;
            self.screen.score(self.scores[who], SCORE_AT[who], 7);
        }
        let score = self.scores[who];
        if score % ROUND > self.top {
            self.top = score % ROUND;
            self.show_top();
        }
        if (score / 10_000 % 100) as u8 != self.player.next_ship {
            return;
        }
        let every = self.options.extra[1];
        let next = &mut self.player.next_ship;
        *next = if *next < every { every } else { next.wrapping_add(every) };
        self.cues[cue::EXTRA_SHIP] = *next;
        self.player.ships = self.player.ships.wrapping_add(1);
        self.show_spare_ships();
    }

    /// The name of whoever plays blinks.
    pub(super) fn blink_names(&mut self) {
        self.show_names(self.ticks & 0x10 != 0);
    }

    pub(super) fn show_names(&mut self, off: bool) {
        if self.mode != Mode::Playing {
            return;
        }
        for (who, (at, from)) in NAMES.into_iter().enumerate().take(1 + usize::from(self.two_players)) {
            for i in 0..3 {
                let blank = off && who == usize::from(self.player.number);
                self.screen.put(at + i, if blank { BLANK } else { self.tables.main[from + i] });
            }
        }
    }

    pub(super) fn watch_credits(&mut self) {
        let credits = self.controls.credits;
        if self.mode != Mode::Playing {
            for i in 0..6 {
                self.screen.put(0x3C - i, self.tables.main[CREDIT - i]);
            }
            let mut at = 0x35;
            if credits > 9 {
                self.screen.put(at, credits / 10);
                at -= 1;
            }
            self.screen.put(at, credits % 10);
            self.screen.put(at - 1, BLANK);
        }
        if self.mode == Mode::Off {
            return;
        }
        if self.mode == Mode::Title && credits > 0 {
            self.mode = Mode::Ready;
            (0..MUTE + 1).filter(|c| *c != cue::COIN).for_each(|c| self.cues[c] = 0);
        }
        if credits > self.credits_seen {
            self.coins_heard = credits - self.credits_seen;
        } else if credits < self.credits_seen {
            self.two_players = self.credits_seen - credits > 1;
            self.mode = Mode::Playing;
        }
        self.credits_seen = credits;
    }

    /// Hits for each hundred shots, with one more digit.
    pub(super) fn hit_ratio(&self) -> u32 {
        let (mut hits, mut shots) = (self.player.hits, self.player.shots);
        if shots == 0 {
            return 0;
        }
        while (hits | shots) & 0x8000 == 0 {
            (hits, shots) = (hits << 1, shots << 1);
        }
        let by = (shots >> 8) as u8;
        let (whole, rest) = divide(hits, by);
        let (part, _) = divide(u16::from(rest) << 8, by);
        let part = u32::from(whole & 0xFF) << 8 | u32::from(part & 0xFF);
        let tenths = (part * 10_000) >> 16;
        u32::from(whole >> 8) * 1000 + (tenths + 5) / 10
    }

    /// The ratio, with its dot. Gives the place after it.
    pub(super) fn show_ratio(&mut self) -> usize {
        let ratio = self.hit_ratio();
        let mut at = 0x138;
        let mut begun = false;
        for (i, by) in [1000, 100, 10, 1].into_iter().enumerate() {
            if i == 3 {
                self.screen.put(at, DOT);
                at -= RIGHT;
            }
            let digit = (ratio / by % 10) as u8;
            begun |= digit != 0 || i == 2;
            if begun {
                self.screen.put(at, digit);
                at -= RIGHT;
            }
        }
        at
    }

    /// Words with their place, length and perhaps colour before them. Gives
    /// where the next begin.
    fn words(&mut self, from: usize, coloured: bool) -> usize {
        let main = &self.tables.main;
        let mut at = Tables::word(main, from) & 0x3FF;
        let long = usize::from(main[from + 2]);
        let start = from + 3 + usize::from(coloured);
        for i in start..start + long {
            self.screen.tiles[at] = main[i];
            if coloured {
                self.screen.colours[at] = main[start - 1];
            }
            at = at.wrapping_sub(RIGHT) & 0x3FF;
        }
        start + long
    }

    fn show_table(&mut self) {
        self.words(HEADINGS, false);
        for (i, best) in self.best.into_iter().enumerate() {
            let main = &self.tables.main[PLACES + 8 * i..];
            let at = Tables::word(main, 0) & 0x3FF;
            let line = [i as u8 + 1, main[2], main[3]].into_iter().enumerate();
            let score = digits(best.score).into_iter().take(6).rev().enumerate().map(|(k, d)| (k + 5, d));
            let name = best.name.into_iter().enumerate().map(|(k, c)| (k + 17, c));
            for (column, tile) in line.chain(score).chain(name) {
                self.screen.put(at - RIGHT * column, tile);
            }
        }
    }

    pub(super) fn show_heroes(&mut self) {
        let next = self.words(HEROES, true);
        self.words(next, true);
        self.show_table();
    }

    fn show_entry(&mut self) {
        self.show_table();
        let at = LINES_AT + 2 * (self.entry.place - 1);
        (0..22).for_each(|i| self.screen.colours[at - RIGHT * i] = 5);
    }

    /// Makes room for the score that was just reached. False if it is too
    /// low for the table.
    pub(super) fn enter_table(&mut self) -> bool {
        let score = self.scores[usize::from(self.player.number)] % ROUND;
        let Some(place) = self.best.iter().position(|b| score > b.score) else { return false };
        self.best[place..].rotate_right(1);
        self.best[place] = Best { score, name: [BLANK; 3] };
        (self.entry.place, self.entry.letter) = (place + 1, 0);
        if place == 0 {
            self.cues[cue::BEST] = 0xFF;
        } else {
            self.cues[cue::TOP_FIVE] = place as u8 + 1;
        }
        let next = self.words(ENTER_INITIALS, true);
        let next = self.words(next, false);
        self.words(next, true);
        for (i, digit) in digits(score).into_iter().take(6).rev().enumerate() {
            self.screen.put(0x309 - RIGHT * i, digit);
        }
        (0..3).for_each(|i| self.screen.put(LETTERS_AT - RIGHT * i, FIRST));
        self.show_entry();
        true
    }

    pub(super) fn begin_letters(&mut self) {
        self.timers[2] = SECONDS_TO_CHOOSE;
        self.show_entry();
        self.entry.tick = self.ticks;
    }

    /// Chooses letters with the stick and the button. True when it is over:
    /// all are chosen, there is no time left, or someone puts in a coin.
    pub(super) fn choose_letters(&mut self) -> bool {
        let at = |letter: usize| LETTERS_AT - RIGHT * letter;
        if self.timers[2] == 0 || self.controls.credits > self.credits_seen {
            for i in self.entry.letter..3 {
                self.best[self.entry.place - 1].name[i] = self.screen.tiles[at(i)];
            }
            return true;
        }
        if self.entry.tick == self.ticks {
            return false;
        }
        self.entry.tick = self.ticks;
        let here = at(self.entry.letter);
        if self.ticks & 15 == 0 {
            self.screen.colours[here] ^= 5;
        }
        if self.controls.fire {
            self.screen.colours[here] = 0;
            self.best[self.entry.place - 1].name[self.entry.letter] = self.screen.tiles[here];
            self.timers[2] = SECONDS_TO_CHOOSE;
            self.entry.letter += 1;
            if self.entry.letter < 3 {
                self.begin_letters();
                return false;
            }
            self.show_entry();
            // Shows it for three seconds.
            self.ticks = 0x4C;
            self.plan.push(Step::TicksOver);
            return true;
        }
        let stick = self.controls.stick;
        if stick != self.entry.held {
            (self.entry.held, self.entry.count) = (stick, 0xFD);
        }
        self.entry.count = self.entry.count.wrapping_add(1);
        if self.entry.count & 15 != 0 || stick.left == stick.right {
            return false;
        }
        self.timers[2] = SECONDS_TO_CHOOSE;
        let letter = self.screen.tiles[here];
        self.screen.tiles[here] = match (stick.right, letter) {
            (true, DOT) => FIRST,
            (true, LAST) => BLANK,
            (true, BLANK) => DOT,
            (true, c) => c + 1,
            (false, FIRST) => DOT,
            (false, DOT) => BLANK,
            (false, c) => c - 1,
        };
        false
    }

    pub(super) fn show_results(&mut self) {
        let tables = self.tables.clone();
        self.screen.text(&tables, text::RESULTS);
        self.screen.text(&tables, text::SHOTS_FIRED);
        self.screen.number(self.player.shots, 0x132);
        self.screen.text(&tables, text::HITS_MADE);
        self.screen.number(self.player.hits, 0x135);
        self.screen.text(&tables, text::RATIO);
        let at = self.show_ratio();
        self.screen.text_at(&tables, text::PERCENT, at);
    }
}
