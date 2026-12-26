//! The game as the views, the menu and the phone use it: its world, picture
//! and sound, with the player's buttons and settings.
use crate::native::art::Art;
use crate::native::sound::Speaker;
use crate::native::tunes::Book;
use crate::native::{self, Input, Nudge, Sprite, World, TILES};
use crate::rom::{Roms, ART, PROGRAM, SIZE, SOUND};

pub const W: usize = 224;
pub const H: usize = 256;
/// Samples a tick makes, and how many play a second.
pub const SAMPLES: usize = native::sound::SAMPLES;
pub const SAMPLE_RATE: u32 = native::sound::RATE;

pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;
pub const JUMP: u8 = 16;
pub const COIN: u8 = 32;
pub const START1: u8 = 64;
pub const START2: u8 = 128;

/// The saved score table: five lines of 34 bytes, with each score written out
/// and once more as a number.
pub const SCORES: usize = 0xAA;
const LINE: usize = 0x22;

/// Lives, and the scores that win another.
pub const LIVES: [u8; 4] = [3, 4, 5, 6];
pub const BONUSES: [u32; 4] = [7_000, 10_000, 15_000, 20_000];

pub struct Game {
    world: World,
    art: Art,
    book: Book,
    speaker: Speaker,
    roms: Vec<u8>,
    rules: (u8, u32),
    chance: u32,
    picture: Vec<u32>,
    heard: Vec<i16>,
}

fn input(buttons: u8) -> Input {
    let ways = [(RIGHT, native::RIGHT), (LEFT, native::LEFT), (UP, native::UP), (DOWN, native::DOWN), (JUMP, native::JUMP)];
    let on = |button: u8| buttons & button != 0;
    Input { stick: ways.iter().filter(|w| on(w.0)).map(|w| w.1).sum(), start1: on(START1), start2: on(START2), coin: on(COIN) }
}

impl Game {
    /// A game at its title screen, with the rules at these places in `LIVES`
    /// and `BONUSES`.
    pub fn new(roms: &Roms, lives: usize, bonus: usize) -> Self {
        assert_eq!(roms.0.len(), SIZE);
        let rules = (LIVES[lives], BONUSES[bonus]);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos());
        let mut game = Self {
            world: World::new(&roms.0[PROGRAM], rules.0, rules.1),
            art: Art::new(&roms.0[ART]),
            book: Book::new(&roms.0[SOUND]),
            speaker: Speaker::default(),
            roms: roms.0[PROGRAM].to_vec(),
            rules,
            chance: now | 1,
            picture: Vec::new(),
            heard: Vec::new(),
        };
        game.start_up();
        game
    }

    fn start_up(&mut self) {
        while self.world.starting() {
            self.tick(0);
        }
    }

    /// Back to the title screen, with the scores kept.
    pub fn restart(&mut self) {
        let scores = self.scores();
        self.world = World::new(&self.roms, self.rules.0, self.rules.1);
        self.speaker = Speaker::default();
        self.start_up();
        self.set_scores(&scores);
    }

    /// Changes the lives and bonus, from the next game on.
    pub fn set_rules(&mut self, lives: usize, bonus: usize) {
        self.rules = (LIVES[lives], BONUSES[bonus]);
    }

    /// Runs one tick with these buttons held.
    pub fn tick(&mut self, buttons: u8) {
        if !self.playing() {
            self.world.set_rules(self.rules.0, self.rules.1);
        }
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 17;
        self.chance ^= self.chance << 5;
        self.world.spin = self.world.spin.wrapping_add((self.chance >> 24) as u8);
        self.world.tick(input(buttons));
        self.speaker.play(&self.book, &self.world.cues, &mut self.heard);
    }

    /// The picture as it is now, `W` by `H`.
    pub fn picture(&mut self) -> &[u32] {
        self.art.draw(&self.world, &mut self.picture);
        &self.picture
    }

    /// The sound the last tick made.
    pub fn sound(&self) -> &[i16] {
        &self.heard
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn tiles(&self) -> &[u8; TILES] {
        &self.world.tiles
    }

    /// The sprites on the screen, the later ones in front.
    pub fn sprites(&self) -> &[Sprite] {
        &self.world.shown
    }

    /// One of the 8 by 8 letters and marks: 0-9 from 0, A-Z from $11.
    pub fn letter(&self, code: u8) -> [[bool; 8]; 8] {
        let pens = self.tile_pens(code);
        std::array::from_fn(|y| std::array::from_fn(|x| pens[y * 8 + x] != 0))
    }

    /// Which of its set's four colours each pixel of a tile has; 0 is empty.
    pub fn tile_pens(&self, code: u8) -> [u8; 64] {
        *self.art.tile_pens(code)
    }

    /// An 8 by 8 tile in the colours of its place in `tiles`, 0 where empty.
    pub fn tile_picture(&self, code: u8, place: usize) -> [u32; 64] {
        self.art.tile(self.palette(), code, place)
    }

    /// A 16 by 16 sprite, not flipped, 0 where empty.
    pub fn sprite_picture(&self, code: u8, colour: u8) -> [u32; 256] {
        self.art.sprite(self.palette(), code, colour)
    }

    /// The three colours of one of the sprites' 16 sets.
    pub fn colours(&self, set: u8) -> [u32; 3] {
        let [_, a, b, c] = *self.art.set(self.palette(), set);
        [a, b, c]
    }

    /// Which of the four palettes is in use.
    pub fn palette(&self) -> u8 {
        self.world.palette
    }

    pub fn playing(&self) -> bool {
        self.world.playing()
    }

    /// Whether Mario is in a level: about to start, being played, or dying.
    pub fn riding(&self) -> bool {
        self.world.in_level()
    }

    /// Whether the player has Mario in hand.
    pub fn in_play(&self) -> bool {
        self.world.in_play()
    }

    pub fn scores(&self) -> [u8; SCORES] {
        self.world.scores().try_into().expect("five lines")
    }

    /// Puts in a saved table, unless it is nonsense.
    pub fn set_scores(&mut self, table: &[u8]) {
        if good_table(table) {
            self.world.set_scores(table);
        }
    }

    /// Makes the level about to be drawn this kind (1 girders, 2 pies, 3 lifts,
    /// 4 rivets), for tests and pictures; false once it is too late.
    pub fn set_level_kind(&mut self, kind: u8) -> bool {
        self.world.choose_level(kind)
    }

    /// Changes something in the middle of a level, for tests and pictures.
    pub fn nudge(&mut self, nudge: Nudge) {
        self.world.nudge(nudge);
    }
}

/// Each line starts and ends with its places on the screen.
pub(crate) fn good_table(table: &[u8]) -> bool {
    let picture = |high: u8| (0x74..0x78).contains(&high);
    table.len() == SCORES && table.chunks(LINE).all(|l| picture(l[1]) && picture(l[LINE - 1]))
}

/// Puts in the coins and presses start, as a player would.
#[derive(Clone, Copy, Debug)]
pub struct Starter {
    players: u8,
    ticks: u32,
}

impl Starter {
    pub fn new(players: u8) -> Self {
        Self { players, ticks: 0 }
    }

    /// The buttons for this tick, or None once the game has begun (or, after
    /// ten seconds, given up).
    pub fn step(&mut self, playing: bool) -> Option<u8> {
        if playing || self.ticks > 600 {
            return None;
        }
        let t = self.ticks;
        self.ticks += 1;
        let coins = u32::from(self.players) * 30;
        Some(match t {
            _ if t < coins => if t % 30 < 8 { COIN } else { 0 },
            _ if t % 30 < 8 => if self.players > 1 { START2 } else { START1 },
            _ => 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonsense_scores_are_refused() {
        assert!(!good_table(&[0; SCORES]));
        assert!(!good_table(&[0x76; 10]));
    }
}
