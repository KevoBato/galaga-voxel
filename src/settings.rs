//! Settings the menu changes, kept beside the game in `galaga-settings.txt`
//! as plain `name = value` lines, and the high scores.
use std::path::Path;

use crate::game::{DIFFICULTIES, LIVES};

pub const FILE: &str = "galaga-settings.txt";
pub const SCORES_FILE: &str = "galaga-scores.bin";
pub const MAX_VOLUME: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The arcade picture.
    Classic,
    /// Solid models in space, seen from above.
    Voxel,
    /// The same with a taller field, where the screen has room for one.
    Remaster,
    /// From the ship itself.
    First,
    /// From behind the ship.
    Third,
}

pub const VIEWS: [(&str, View); 5] =
    [("CLASSIC", View::Classic), ("VOXEL", View::Voxel), ("REMASTER", View::Remaster), ("FIRST PERSON", View::First), ("THIRD PERSON", View::Third)];

impl View {
    /// Goes along with the ship.
    pub fn rides(self) -> bool {
        matches!(self, Self::First | Self::Third)
    }

    /// Uses the whole of an upright screen, behind a phone's controls too.
    pub fn is_whole(self) -> bool {
        self == Self::Remaster || self.rides()
    }

    fn place(self) -> usize {
        VIEWS.iter().position(|v| v.1 == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        VIEWS[self.place()].0
    }

    /// The view `by` places along, going round.
    pub fn step(self, by: i32) -> Self {
        VIEWS[(self.place() as i32 + by).rem_euclid(VIEWS.len() as i32) as usize].1
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub view: View,
    /// Shows the whole field in a corner of the ship's views.
    pub radar: bool,
    pub fullscreen: bool,
    pub volume: u32,
    /// Places in `LIVES` and `DIFFICULTIES`.
    pub lives: usize,
    pub difficulty: usize,
    /// How far the stick must move, in hundredths.
    pub dead_zone: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { view: View::Classic, radar: true, fullscreen: false, volume: MAX_VOLUME, lives: 1, difficulty: 0, dead_zone: 35 }
    }
}

impl Settings {
    /// Reads settings; anything missing or unreadable keeps its default.
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let number = |old: u32, most: u32| value.parse().map_or(old, |n: u32| n.min(most));
            match name.trim() {
                "view" => {
                    let found = VIEWS.iter().find(|v| v.0.eq_ignore_ascii_case(value));
                    s.view = found.map_or(s.view, |v| v.1);
                }
                "radar" => s.radar = value != "off",
                "fullscreen" => s.fullscreen = value == "on",
                "volume" => s.volume = number(s.volume, MAX_VOLUME),
                "lives" => s.lives = LIVES.iter().position(|l| l.to_string() == value).unwrap_or(s.lives),
                "difficulty" => {
                    let at = DIFFICULTIES.iter().position(|d| d.0.eq_ignore_ascii_case(value));
                    s.difficulty = at.unwrap_or(s.difficulty);
                }
                "dead_zone" => s.dead_zone = number(s.dead_zone, 90).max(5),
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!(
            "view = {}\nradar = {}\nfullscreen = {}\nvolume = {}\nlives = {}\ndifficulty = {}\ndead_zone = {}\n",
            self.view.name().to_lowercase(),
            if self.radar { "on" } else { "off" },
            if self.fullscreen { "on" } else { "off" },
            self.volume,
            LIVES[self.lives],
            DIFFICULTIES[self.difficulty].0.to_lowercase(),
            self.dead_zone
        )
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).map_or_else(|_| Self::default(), |t| Self::parse(&t))
    }
}

/// Writes a file, or says why it couldn't.
pub fn save(path: &Path, bytes: &[u8]) {
    if let Err(e) = std::fs::write(path, bytes) {
        eprintln!("galaga: could not save {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving_and_loading() {
        let s = Settings { view: View::Third, radar: false, fullscreen: true, volume: 3, lives: 3, difficulty: 2, dead_zone: 20 };
        assert_eq!(Settings::parse(&s.to_text()), s);
        let nonsense = "volume = 99\nlives = 9\n???\ndifficulty = silly\ndead_zone = -1";
        assert_eq!(Settings::parse(nonsense), Settings::default());
    }
}
