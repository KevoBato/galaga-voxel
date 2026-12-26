//! Settings the menu changes, kept beside the game in `galaga-settings.txt`
//! as plain `name = value` lines, and the high scores.
use std::path::Path;

use crate::game::{DIFFICULTIES, LIVES};

pub const FILE: &str = "galaga-settings.txt";
pub const SCORES_FILE: &str = "galaga-scores.bin";
pub const MAX_VOLUME: u32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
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
        Self { fullscreen: false, volume: MAX_VOLUME, lives: 1, difficulty: 0, dead_zone: 35 }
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
                "fullscreen" => s.fullscreen = value == "on",
                "volume" => s.volume = number(s.volume, MAX_VOLUME),
                "lives" => s.lives = LIVES.iter().position(|l| l.0.to_string() == value).unwrap_or(s.lives),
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
            "fullscreen = {}\nvolume = {}\nlives = {}\ndifficulty = {}\ndead_zone = {}\n",
            if self.fullscreen { "on" } else { "off" },
            self.volume,
            LIVES[self.lives].0,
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
        let s = Settings { fullscreen: true, volume: 3, lives: 3, difficulty: 2, dead_zone: 20 };
        assert_eq!(Settings::parse(&s.to_text()), s);
        let nonsense = "volume = 99\nlives = 9\n???\ndifficulty = silly\ndead_zone = -1";
        assert_eq!(Settings::parse(nonsense), Settings::default());
    }
}
