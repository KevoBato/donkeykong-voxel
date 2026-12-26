//! Settings the menu changes, kept beside the game in `donkeykong-settings.txt`
//! as plain `name = value` lines, and the high scores.
use std::path::Path;

use crate::game::{BONUSES, LIVES};

pub const FILE: &str = "donkeykong-settings.txt";
pub const SCORES_FILE: &str = "donkeykong-scores.bin";
pub const MAX_VOLUME: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The arcade picture.
    Classic,
    /// The whole level, solid.
    Voxel,
    /// Through Mario's eyes.
    First,
    /// Near Mario, following him.
    Third,
}

pub const VIEWS: [(&str, View); 4] =
    [("CLASSIC", View::Classic), ("VOXEL", View::Voxel), ("FIRST PERSON", View::First), ("THIRD PERSON", View::Third)];

impl View {
    /// Goes along with Mario.
    pub fn rides(self) -> bool {
        matches!(self, Self::First | Self::Third)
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
    /// Shows the whole level in a corner of the views that follow Mario.
    pub radar: bool,
    pub fullscreen: bool,
    pub volume: u32,
    /// Places in `LIVES` and `BONUSES`.
    pub lives: usize,
    pub bonus: usize,
    /// How far the stick must move, in hundredths.
    pub dead_zone: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { view: View::Voxel, radar: true, fullscreen: false, volume: MAX_VOLUME, lives: 0, bonus: 0, dead_zone: 35 }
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
                "map" => s.radar = value != "off",
                "fullscreen" => s.fullscreen = value == "on",
                "volume" => s.volume = number(s.volume, MAX_VOLUME),
                "lives" => s.lives = LIVES.iter().position(|l| l.0.to_string() == value).unwrap_or(s.lives),
                "bonus" => s.bonus = BONUSES.iter().position(|b| b.0.to_string() == value).unwrap_or(s.bonus),
                "dead_zone" => s.dead_zone = number(s.dead_zone, 90).max(5),
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!(
            "view = {}\nmap = {}\nfullscreen = {}\nvolume = {}\nlives = {}\nbonus = {}\ndead_zone = {}\n",
            self.view.name().to_lowercase(),
            if self.radar { "on" } else { "off" },
            if self.fullscreen { "on" } else { "off" },
            self.volume,
            LIVES[self.lives].0,
            BONUSES[self.bonus].0,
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
        eprintln!("donkeykong: could not save {}: {e}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving_and_loading() {
        let s = Settings { view: View::Third, radar: false, fullscreen: true, volume: 3, lives: 3, bonus: 2, dead_zone: 20 };
        assert_eq!(Settings::parse(&s.to_text()), s);
        let nonsense = "volume = 99\nlives = 9\n???\nbonus = silly\ndead_zone = -1";
        assert_eq!(Settings::parse(nonsense), Settings::default());
    }
}
