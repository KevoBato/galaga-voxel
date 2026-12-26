//! The in-game menu: opened with Esc or a controller's menu button, it
//! pauses the game and changes `Settings`.
use crate::game::{Game, DIFFICULTIES, LIVES};
use crate::settings::{Settings, MAX_VOLUME};

/// Menu keys, as held bits.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CHOOSE: u32 = 16;
/// Closes the menu.
pub const BACK: u32 = 32;
/// Opens or closes the menu.
pub const TOGGLE: u32 = 64;

/// Turns held keys into presses: once when pressed, and again and again for
/// directions that stay held.
#[derive(Default)]
pub struct Presses {
    held: u32,
    wait: f32,
}

impl Presses {
    pub fn of(&mut self, held: u32, dt: f32) -> u32 {
        const REPEATING: u32 = UP | DOWN | LEFT | RIGHT;
        let mut pressed = held & !self.held;
        self.wait = if pressed & REPEATING != 0 { 0.4 } else { self.wait - dt };
        if pressed == 0 && held & REPEATING != 0 && self.wait <= 0.0 {
            pressed = held & REPEATING;
            self.wait = 0.09;
        }
        self.held = held;
        pressed
    }
}

/// What the menu asks the game to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Start a new game for this many players.
    NewGame(u8),
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Resume,
    NewGame(u8),
    View,
    Radar,
    Volume,
    Lives,
    Difficulty,
    FullScreen,
    DeadZone,
    Quit,
}

const ITEMS: [Item; 11] = [
    Item::Resume, Item::NewGame(1), Item::NewGame(2), Item::View, Item::Radar, Item::Volume, Item::Lives,
    Item::Difficulty, Item::FullScreen, Item::DeadZone, Item::Quit,
];

/// Without what a phone has no use for.
const TOUCH_ITEMS: [Item; 8] = [
    Item::Resume, Item::NewGame(1), Item::NewGame(2), Item::View, Item::Radar, Item::Volume, Item::Lives, Item::Difficulty,
];

const TOUCH_NOTES: [&str; 3] =
    ["DRAG ON THE LEFT TO MOVE", "TAP ON THE RIGHT TO FIRE", "LIVES CHANGE WITH THE NEXT GAME"];

const NOTES: [&str; 7] = [
    "MOVE   ARROWS OR LEFT STICK",
    "FIRE   SPACE, A, X OR TRIGGER",
    "COIN   5",
    "START  1 OR 2, OR START",
    "VIEW   F1 F3 F4 F6 F7 OR LB, RB",
    "RADAR  M OR Y    FULL SCREEN F11",
    "LIVES CHANGE WITH THE NEXT GAME",
];

impl Item {
    fn label(self) -> &'static str {
        match self {
            Self::Resume => "RESUME",
            Self::NewGame(1) => "NEW GAME",
            Self::NewGame(_) => "NEW 2 PLAYER GAME",
            Self::View => "VIEW",
            Self::Radar => "RADAR",
            Self::Volume => "VOLUME",
            Self::Lives => "LIVES",
            Self::Difficulty => "DIFFICULTY",
            Self::FullScreen => "FULL SCREEN",
            Self::DeadZone => "STICK DEAD ZONE",
            Self::Quit => "QUIT",
        }
    }

    /// Its setting in words, or None for something that isn't a setting.
    fn value(self, s: &Settings) -> Option<String> {
        Some(match self {
            Self::View => s.view.name().into(),
            Self::Radar => if s.radar { "ON" } else { "OFF" }.into(),
            Self::Volume if s.volume == 0 => "OFF".into(),
            Self::Volume => format!("{}%", s.volume * 100 / MAX_VOLUME),
            Self::Lives => LIVES[s.lives].to_string(),
            Self::Difficulty => DIFFICULTIES[s.difficulty].0.into(),
            Self::FullScreen => if s.fullscreen { "ON" } else { "OFF" }.into(),
            Self::DeadZone => format!("{}%", s.dead_zone),
            _ => return None,
        })
    }

    fn change(self, s: &mut Settings, by: i32) {
        let step = |at: usize, len: usize| (at as i32 + by).rem_euclid(len as i32) as usize;
        match self {
            Self::View => s.view = s.view.step(by),
            Self::Radar => s.radar = !s.radar,
            Self::Volume => s.volume = (s.volume as i32 + by).clamp(0, MAX_VOLUME as i32) as u32,
            Self::Lives => s.lives = step(s.lives, LIVES.len()),
            Self::Difficulty => s.difficulty = step(s.difficulty, DIFFICULTIES.len()),
            Self::FullScreen => s.fullscreen = !s.fullscreen,
            Self::DeadZone => s.dead_zone = (s.dead_zone as i32 + by * 5).clamp(5, 90) as u32,
            _ => {}
        }
    }
}

#[derive(Default)]
pub struct Menu {
    open: bool,
    row: usize,
    /// Asked once whether to end the game in progress.
    sure: bool,
    /// Laid out for fingers: see `for_touch`.
    touch: bool,
}

/// Size of the menu in letters.
const COLS: i32 = 34;
const ROWS: i32 = 30;
/// The letters the arrows round a value are at, on a touch screen.
const ARROWS: (i32, i32) = (15, 32);
/// Where its lines start, in eighths of a letter.
const FIRST_LINE: i32 = 27;

/// Screen pixels to a letter's pixel, and the menu's left and top edges.
fn place(w: usize, h: usize) -> (i32, i32, i32) {
    let (w, h) = (w as i32, h as i32);
    let k = (w / (COLS * 8)).min(h / (ROWS * 8)).max(1);
    (k, (w - COLS * 8 * k) / 2, (h - ROWS * 8 * k) / 2)
}

impl Menu {
    /// A menu for a touch screen, used with `tap`.
    pub fn for_touch() -> Self {
        Self { touch: true, ..Self::default() }
    }

    fn items(&self) -> &'static [Item] {
        if self.touch { &TOUCH_ITEMS } else { &ITEMS }
    }

    fn line_height(&self) -> i32 {
        if self.touch { 20 } else { 11 }
    }

    /// Handles a tap at `x`, `y` on a `w` by `h` screen. A tap on a line
    /// chooses it, or steps its setting: back near the left arrow, forward
    /// anywhere else. A tap outside the menu closes it.
    pub fn tap(&mut self, (x, y): (i32, i32), (w, h): (usize, usize), s: &mut Settings, playing: bool) -> Option<Action> {
        if !self.open {
            return None;
        }
        let (k, left, top) = place(w, h);
        if x < left || y < top || x >= left + COLS * 8 * k || y >= top + ROWS * 8 * k {
            return self.press(BACK, s, playing);
        }
        let (col, row) = ((x - left) / k, (y - top) / k);
        let step = self.line_height();
        let line = (row - FIRST_LINE + (step - 8) / 2).div_euclid(step);
        let line = usize::try_from(line).ok().filter(|l| *l < self.items().len())?;
        let item = self.items()[line];
        if self.row != line {
            (self.row, self.sure) = (line, false);
        }
        if item.value(s).is_none() {
            return self.press(CHOOSE, s, playing);
        }
        let middle = (ARROWS.0 + ARROWS.1 + 1) * 4;
        item.change(s, if (ARROWS.0 * 8 - 12..middle).contains(&col) { -1 } else { 1 });
        None
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        *self = Self { open: true, touch: self.touch, ..Self::default() };
    }

    /// Handles presses. `playing` means a game is in progress, which ending
    /// takes a second press.
    pub fn press(&mut self, pressed: u32, s: &mut Settings, playing: bool) -> Option<Action> {
        if !self.open {
            if pressed & TOGGLE != 0 {
                self.open();
            }
            return None;
        }
        let count = self.items().len();
        let item = self.items()[self.row];
        if pressed & (UP | DOWN) != 0 {
            self.sure = false;
        }
        if pressed & (TOGGLE | BACK) != 0 {
            self.open = false;
        } else if pressed & UP != 0 {
            self.row = (self.row + count - 1) % count;
        } else if pressed & DOWN != 0 {
            self.row = (self.row + 1) % count;
        } else if pressed & (LEFT | RIGHT) != 0 {
            item.change(s, if pressed & LEFT != 0 { -1 } else { 1 });
        } else if pressed & CHOOSE != 0 {
            match item {
                Item::Resume => self.open = false,
                Item::NewGame(_) | Item::Quit if playing && !self.sure => self.sure = true,
                Item::NewGame(players) => {
                    self.open = false;
                    return Some(Action::NewGame(players));
                }
                Item::Quit => return Some(Action::Quit),
                _ => item.change(s, 1),
            }
        }
        None
    }

    /// Draws the open menu over a `w` by `h` picture.
    pub fn draw(&self, s: &Settings, pad: Option<&str>, game: &Game, out: &mut [u32], w: usize, h: usize) {
        if !self.open {
            return;
        }
        for p in out.iter_mut() {
            *p = (*p >> 2) & 0x3F3F3F;
        }
        let (k, left, top) = place(w, h);
        let (red, yellow, white, blue, grey) = (0xFF2020, 0xFFDE00, 0xDEDEDE, 0x47B8FF, 0x909090);
        // `x` and `y` count eighths of a letter.
        let mut text = |t: &str, x: i32, y: i32, rgb: u32| {
            for (i, c) in t.chars().enumerate() {
                let rows = shape(game, c);
                for (r, row) in rows.iter().enumerate() {
                    for (col, _) in row.iter().enumerate().filter(|p| *p.1) {
                        let (px, py) = (left + (x + i as i32 * 8 + col as i32) * k, top + (y + r as i32) * k);
                        for yy in py.max(0)..(py + k).min(h as i32) {
                            for xx in px.max(0)..(px + k).min(w as i32) {
                                out[yy as usize * w + xx as usize] = rgb;
                            }
                        }
                    }
                }
            }
        };
        let middle = |t: &str| (COLS - t.chars().count() as i32) * 4;
        text("GALAGA", middle("GALAGA"), 8, red);
        let mut y = FIRST_LINE;
        for (i, item) in self.items().iter().enumerate() {
            let chosen = i == self.row;
            let rgb = if chosen { yellow } else { white };
            if chosen {
                text(">", 8, y, red);
            }
            text(if chosen && self.sure { "PRESS AGAIN TO END THIS GAME" } else { item.label() }, 20, y, rgb);
            let colour = if chosen { yellow } else { blue };
            if let (Some(v), true) = (item.value(s), self.touch) {
                text("<", ARROWS.0 * 8, y, colour);
                text(">", ARROWS.1 * 8, y, colour);
                text(&v, (ARROWS.0 + ARROWS.1 + 1 - v.chars().count() as i32) * 4, y, colour);
            } else if let Some(v) = item.value(s) {
                let v = if chosen { format!("< {v} >") } else { format!("{v}  ") };
                text(&v, (COLS - 1 - v.chars().count() as i32) * 8, y, colour);
            }
            y += self.line_height();
        }
        y += 4;
        for note in if self.touch { &TOUCH_NOTES[..] } else { &NOTES[..] } {
            text(note, 20, y, grey);
            y += 10;
        }
        let pad = pad.map_or("NO CONTROLLER FOUND".to_string(), |p| format!("{p} CONTROLLER"));
        text(&pad, middle(&pad), ROWS * 8 - 10, grey);
    }
}

/// A letter, from the arcade's own where it has them.
fn shape(game: &Game, c: char) -> [[bool; 8]; 8] {
    let own: [u8; 8] = match c {
        '0'..='9' => return game.letter(c as u8 - b'0'),
        'A'..='Z' => return game.letter(c as u8 - b'A' + 10),
        '>' => [0x60, 0x70, 0x78, 0x7C, 0x78, 0x70, 0x60, 0],
        '<' => [0x06, 0x0E, 0x1E, 0x3E, 0x1E, 0x0E, 0x06, 0],
        '%' => [0x62, 0x64, 0x08, 0x10, 0x20, 0x4C, 0x8C, 0],
        ',' => [0, 0, 0, 0, 0, 0x18, 0x18, 0x30],
        _ => [0; 8],
    };
    own.map(|bits| std::array::from_fn(|x| bits & (0x80 >> x) != 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::View;

    #[test]
    fn every_setting_can_be_changed_and_back() {
        for item in ITEMS {
            let mut s = Settings { volume: 5, ..Settings::default() };
            let before = s.clone();
            if item.value(&s).is_some() {
                item.change(&mut s, 1);
                assert_ne!(item.value(&s), item.value(&before), "{item:?}");
                item.change(&mut s, -1);
                assert_eq!(s, before, "{item:?}");
            }
        }
    }

    #[test]
    fn ending_a_game_asks_first() {
        let (mut m, mut s) = (Menu::default(), Settings::default());
        m.press(TOGGLE, &mut s, true);
        m.press(DOWN, &mut s, true);
        assert_eq!(m.press(CHOOSE, &mut s, true), None);
        assert_eq!(m.press(CHOOSE, &mut s, true), Some(Action::NewGame(1)));
        assert!(!m.is_open());
        m.open();
        m.press(UP, &mut s, false);
        assert_eq!(m.press(CHOOSE, &mut s, false), Some(Action::Quit));
    }

    #[test]
    fn taps_choose_lines_and_step_values() {
        let (mut m, mut s) = (Menu::for_touch(), Settings::default());
        // Letters are three pixels big here, and the menu starts at (0, 0).
        let size = (COLS as usize * 24, ROWS as usize * 24);
        let at = |line: i32, col: i32| (col * 24 + 12, (FIRST_LINE + line * 20 + 4) * 3);
        m.open();
        assert_eq!(m.tap(at(3, 31), size, &mut s, true), None);
        assert_eq!(s.view, View::Voxel);
        m.tap(at(3, 16), size, &mut s, true);
        assert_eq!(s.view, View::Classic);
        // The same place goes on the same way, whatever the value's length.
        for view in [View::Third, View::First, View::Remaster, View::Voxel, View::Classic] {
            m.tap(at(3, 18), size, &mut s, true);
            assert_eq!(s.view, view);
        }
        assert_eq!(m.tap(at(1, 4), size, &mut s, true), None, "asks first");
        assert_eq!(m.tap(at(1, 4), size, &mut s, true), Some(Action::NewGame(1)));
        m.open();
        m.tap((-5, 10), size, &mut s, true);
        assert!(!m.is_open());
        assert!(FIRST_LINE + TOUCH_ITEMS.len() as i32 * 20 + TOUCH_NOTES.len() as i32 * 10 < ROWS * 8 - 10);
    }

    #[test]
    fn all_text_fits() {
        assert!(NOTES.iter().chain(&TOUCH_NOTES).all(|n| n.len() <= 32));
        let s = Settings { difficulty: 3, ..Settings::default() };
        for item in ITEMS {
            assert!(3 + item.label().len() + item.value(&s).map_or(0, |v| v.len() + 4) < 34, "{item:?}");
        }
    }
}
