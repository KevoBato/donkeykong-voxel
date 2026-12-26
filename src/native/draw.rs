//! Writing and counting on the screen, and drawing levels from their shapes.
use super::data::{Pose, Shape, BROKEN_LADDER, CONVEYOR, GIRDER, LADDER};
use super::*;

/// The first of the scores' lines among the messages.
const SCORE_LINES: usize = 0x14;
const LETTER_L: u8 = 0x1C;
const EQUALS: u8 = 0x34;
const LIFE: u8 = 0xFF;
const LETTERS_UP: [u8; 2] = [0x25, 0x20];
const PLAYER_AT: [usize; 2] = [at(3, 0), at(22, 0)];
const SCORE_AT: [usize; 3] = [at(1, 1), at(20, 1), at(11, 1)];
const CREDITS_AT: usize = at(24, 31);

impl World {
    pub(super) fn run(&mut self, task: Task) {
        match task {
            Task::AddPoints(prize) => self.add_points(self.data.points[prize]),
            Task::ClearScore(ALL_SCORES) => (0..3).rev().for_each(|i| self.clear_score(i)),
            Task::ClearScore(i) => self.clear_score(i),
            Task::ShowScore(ALL_SCORES) => (0..3).rev().for_each(|i| self.show_score(i)),
            Task::ShowScore(i) => self.show_score(i),
            Task::Print(i) => self.print(i),
            Task::Credits if self.demo => self.write_credits(),
            Task::Credits => {}
            Task::CountBonus => self.count_bonus(),
            Task::WinBonus => {
                let shown = usize::from(self.level.bonus_shown);
                self.add_points(self.data.points[shown & 15]);
                self.add_points(self.data.points[10 + (shown >> 4)]);
            }
            Task::Lives(hidden) => self.show_lives(hidden),
        }
    }

    fn add_points(&mut self, points: u32) {
        if self.demo {
            return;
        }
        let score = (self.scores[self.player] + points) % 1_000_000;
        self.scores[self.player] = score;
        self.show_score(self.player);
        if score > self.scores[TOP] {
            self.scores[TOP] = score;
            self.show_score(TOP);
        }
    }

    fn clear_score(&mut self, i: usize) {
        self.scores[i] = 0;
        self.show_score(i);
    }

    pub(super) fn show_score(&mut self, i: usize) {
        self.number(SCORE_AT[i], self.scores[i], 6);
    }

    /// Writes a number with all its digits, the first one at `place`.
    pub(super) fn number(&mut self, place: usize, n: u32, digits: usize) {
        let mut n = n;
        for i in (0..digits).rev() {
            self.tiles[place - RIGHT_ONE * i] = (n % 10) as u8;
            n /= 10;
        }
    }

    pub(super) fn write(&mut self, place: usize, letters: &[u8]) {
        for (i, letter) in letters.iter().enumerate() {
            self.tiles[place - RIGHT_ONE * i] = *letter;
        }
    }

    pub(super) fn print(&mut self, i: usize) {
        let (place, letters) = match i.checked_sub(SCORE_LINES).filter(|line| *line < self.table.len()) {
            Some(line) => {
                let saved = self.scores();
                let line = &saved[line * LINE..][..LINE];
                (usize::from(u16::from_le_bytes([line[0], line[1]])) & 0x3FF, line[2..27].to_vec())
            }
            None => (self.data.messages[i].place, self.data.messages[i].letters.clone()),
        };
        self.write(place, &letters);
    }

    pub(super) fn write_credits(&mut self) {
        self.print(5);
        self.number(CREDITS_AT, u32::from(self.credits), 2);
    }

    fn count_bonus(&mut self) {
        let l = &mut self.level;
        if l.bonus_shown != 0 {
            let less = l.bonus_shown - 1;
            // Keeps both digits below 10, though level 22 starts with more.
            let low = if l.bonus_shown & 15 == 0 || less & 15 > 9 { 6 } else { 0 };
            l.bonus_shown = less - low - if less > 0x99 { 0x60 } else { 0 };
            l.bonus_gone |= l.bonus_shown == 0;
        } else if l.bonus_gone {
            return;
        } else {
            // Tens of it are taken off until none is left. From level 22 on it
            // is no longer a number of tens, and what comes out is nonsense:
            // the famous end of the game.
            let (mut tens, mut left) = (0u8, l.bonus_start);
            while tens == 0 || left != 0 {
                tens = tens.wrapping_add(1);
                left = left.wrapping_sub(10);
            }
            l.bonus_shown = tens.rotate_left(4);
            for (i, column) in self.data.bonus_box.iter().enumerate() {
                self.tiles[at(26, 5) + i * 32..][..3].copy_from_slice(column);
            }
        }
        let (tens, ones) = (self.level.bonus_shown >> 4, self.level.bonus_shown & 15);
        if tens == 0 {
            // Hurry: other music, and the number in red.
            self.sounds.background = 3;
            self.tiles[at(25, 6)] = 0x70;
            self.tiles[at(24, 6)] = 0x70;
            self.tiles[at(22, 6)] = BLANK;
            self.tiles[at(23, 6)] = 0x70 + ones;
        } else {
            self.tiles[at(22, 6)] = tens;
            self.tiles[at(23, 6)] = ones;
        }
    }

    pub(super) fn show_lives(&mut self, hidden: u8) {
        if self.demo {
            return;
        }
        self.write(at(1, 3), &[BLANK; 6]);
        let shown = usize::from(self.turn.lives.wrapping_sub(hidden));
        self.write(at(1, 3), &[LIFE; 6][..shown.min(6)]);
        self.tiles[at(21, 3)] = LETTER_L;
        self.tiles[at(22, 3)] = EQUALS;
        self.turn.level = self.turn.level.min(99);
        self.number(at(23, 3), u32::from(self.turn.level), 2);
    }

    /// Writes "1UP" or "2UP".
    pub(super) fn show_player(&mut self, player: usize) {
        self.write(PLAYER_AT[player], &[player as u8 + 1, LETTERS_UP[0], LETTERS_UP[1]]);
    }

    /// The player who plays now blinks.
    pub(super) fn blink_header(&mut self) {
        if self.frame & 15 != 0 || self.demo {
            return;
        }
        if self.frame & 16 == 0 {
            self.show_player(self.player);
        } else {
            self.write(PLAYER_AT[self.player], &[BLANK; 3]);
            if self.two_players {
                self.show_player(self.player ^ 1);
            }
        }
    }

    pub(super) fn extra_life(&mut self) {
        if !self.turn.extra_life_given && self.scores[self.player] / 1000 % 100 >= self.extra_life_at {
            self.turn.extra_life_given = true;
            self.turn.lives = self.turn.lives.wrapping_add(1);
            self.show_lives(1);
        }
    }

    pub(super) fn clear_all(&mut self) {
        self.tiles = [BLANK; TILES];
        self.sprites = [Sprite::default(); SPRITES];
    }

    /// Clears all but the scores.
    pub(super) fn clear_below(&mut self) {
        for column in self.tiles.chunks_mut(32) {
            column[4..].fill(BLANK);
        }
        for i in 0..14 {
            self.tiles[at(20, 2) + i * 32..][..2].fill(BLANK);
        }
        self.sprites = [Sprite::default(); SPRITES];
    }

    pub(super) fn clear_box(&mut self, place: usize) {
        for i in 0..14 {
            self.tiles[place - i * 32..][..5].fill(BLANK);
        }
    }

    /// Three tiles to the left from `place`, each one less than the last.
    pub(super) fn three(&mut self, place: usize, first: u8) {
        for i in 0..3 {
            self.tiles[place + i * 32] = first - i as u8;
        }
    }

    pub(super) fn pose(&mut self, pose: impl Fn(&Data) -> &Pose) {
        self.sprites[slot::KONG..][..10].copy_from_slice(pose(&self.data));
    }

    pub(super) fn move_kong(&mut self, x: u8, y: u8) {
        for s in &mut self.sprites[slot::KONG..][..10] {
            (s.x, s.y) = (s.x.wrapping_add(x), s.y.wrapping_add(y));
        }
    }

    pub(super) fn draw_shapes(&mut self, shapes: impl Fn(&Data) -> &Vec<Shape>) {
        for shape in shapes(&self.data).clone() {
            self.draw_shape(shape);
        }
    }

    fn set(&mut self, place: usize, tile: u8) {
        if let Some(t) = self.tiles.get_mut(place) {
            *t = tile;
        }
    }

    fn draw_shape(&mut self, s: Shape) {
        let (from, to) = (tile_at(s.from.0, s.from.1), tile_at(s.to.0, s.to.1));
        let width = s.to.0.abs_diff(s.from.0);
        let offset = s.from.1 & 7;
        match s.kind {
            LADDER | BROKEN_LADDER => {
                self.set(from, 0xF0 + offset);
                self.set(from + 1, 0xC0 + offset);
                let height = s.to.1.wrapping_sub(s.from.1).wrapping_sub(16).wrapping_add(offset);
                let rungs = if s.kind == BROKEN_LADDER { 0 } else { usize::from(height / 8) };
                (0..rungs).for_each(|i| self.set(from + 2 + i, 0xC0));
                self.set(to, 0xD0 + (s.to.1 & 7));
                if s.kind == BROKEN_LADDER {
                    self.set(to - 1, 0xC0);
                }
                if s.to.1 & 7 != 0 {
                    self.set(to + 1, 0xE0 + (s.to.1 & 7));
                }
            }
            GIRDER => self.draw_girder(from, width, s.to.1.wrapping_sub(s.from.1), 0xF0 + offset),
            CONVEYOR => {
                self.set(from, 0xB3);
                let last = usize::from(width / 8).max(1);
                (1..last).for_each(|i| self.set(from + i * 32, 0xB1));
                self.set(from + last * 32, 0xB2);
            }
            4..=6 => {
                let tile = [0xE0, 0xB0, 0xFE][usize::from(s.kind) - 4];
                (0..=usize::from(width / 8)).for_each(|i| self.set(from + i * 32, tile));
            }
            _ => {}
        }
    }

    /// A girder goes a pixel up or down every two tiles, if it slopes. Its
    /// tiles $F0 to $F7 are at eight heights, with the rest of it in the row
    /// below, 16 less.
    fn draw_girder(&mut self, from: usize, width: u8, slope: u8, first: u8) {
        let (mut place, mut tile, mut left) = (from, first, width);
        loop {
            self.set(place, tile);
            if (place + 1) % 32 != 0 && tile != 0xF0 {
                self.set(place + 1, tile - 16);
            }
            place += 32;
            if left < 8 {
                return;
            }
            left -= 8;
            if slope == 0 {
                continue;
            }
            self.set(place, tile);
            if (place + 1) % 32 != 0 {
                self.set(place + 1, tile - 16);
            }
            place += 32;
            if left < 8 {
                return;
            }
            left -= 8;
            if slope & 0x80 != 0 {
                tile -= 1;
                if tile < 0xF0 {
                    (place, tile) = (place - 1, 0xF7);
                }
            } else {
                tile += 1;
                if tile == 0xF8 {
                    (place, tile) = (place + 1, 0xF0);
                    if place % 32 == 0 {
                        return;
                    }
                }
            }
        }
    }
}
