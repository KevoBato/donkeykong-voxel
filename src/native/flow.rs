//! The order of things: title, demo, coins, turns, and the scenes between
//! levels.
use super::*;

/// The palettes: the title and most scenes, "how high can you get", the pie
/// level and the rivet level.
const PLAIN: u8 = 0;
const HOW_HIGH: u8 = 1;
const GIRDERS: u8 = 2;
const RIVETS: u8 = 3;

const NAME_AT: usize = at(14, 8);
const NAME_END: usize = at(17, 8);
const RUB: u8 = 28;
const END: u8 = 29;

impl World {
    fn go(&mut self, step: Step) {
        self.step = step;
    }

    /// The next step, after a wait.
    pub(super) fn go_on(&mut self, wait: u8) {
        self.wait = wait;
        self.step = self.step.next();
    }

    pub(super) fn power_on(&mut self) {
        // The title says level 00, and a first game's extra life is still to come.
        self.show_lives(0);
        self.turn.extra_life_given = true;
        self.clear_below();
        self.scores = [3700, 0, 7650];
        self.demo = true;
        (self.turn.level, self.turn.lives) = (1, 1);
        self.mode = Mode::Title;
        self.kind = 1;
        self.go(Step::Begin);
        self.show_player(0);
        for task in [Task::Print(4), Task::ShowScore(TOP), Task::ShowScore(0)] {
            self.later(task);
        }
    }

    pub(super) fn title(&mut self) {
        if self.credits != 0 {
            self.go(Step::Begin);
            self.mode = Mode::Coin;
            return;
        }
        // The title goes through the first eight steps in its own way.
        match self.step as u8 {
            0 => self.title_scores(),
            1 => {
                if self.waited_long() {
                    (self.level.throw_due, self.level.fire_due) = (false, false);
                    self.kind = 1;
                    (self.turn.level, self.turn.lives) = (1, 1);
                    self.build();
                }
            }
            2 => self.place_mario(),
            3 => {
                self.demo_buttons();
                self.play();
            }
            4 => self.die(),
            5 => {
                self.clear_below();
                self.go(self.step.next());
            }
            6 => self.title_name(),
            _ => {
                if self.waited_long() {
                    self.go(Step::Begin);
                }
            }
        }
    }

    fn title_scores(&mut self) {
        self.palette = PLAIN;
        self.later(Task::Print(0x1B));
        self.later(Task::Print(0x1C));
        self.show_table_later();
        self.go_on(2);
        self.clear_below();
        self.show_player(0);
        if self.two_players {
            self.show_player(1);
        }
        // The price: a coin for one player, two for two.
        for place in [at(18, 12), at(9, 12)] {
            (self.tiles[place], self.tiles[place + 2]) = (1, 2);
        }
    }

    fn show_table_later(&mut self) {
        self.later(Task::Credits);
        (0x14..0x1A).for_each(|i| self.later(Task::Print(i)));
    }

    /// DONKEY KONG in girders, in changing colours.
    fn title_name(&mut self) {
        let l = &mut self.level;
        if l.title_wait == 0 {
            (l.title_wait, l.title_flash) = (0x60, 0x5F);
        } else {
            l.title_wait -= 1;
            if l.title_wait == 0 {
                l.title_flash = 0;
                self.go_on(2);
                return;
            }
        }
        self.palette = l.title_flash >> 7 | (l.title_flash >> 6 & 1) << 1;
        l.title_flash = l.title_flash.rotate_left(2);
        for i in 0..self.data.title.len() {
            let (place, count) = self.data.title[i];
            self.tiles[place..][..count].fill(0xB0);
        }
        self.later(Task::Print(0x1E));
        self.later(Task::Print(0x1F));
        self.pose(|d| &d.poses.left_arm);
        // The trademark.
        self.tiles[at(24, 15)] = 0x9F;
        self.tiles[at(25, 15)] = 0x9E;
        self.move_kong(0x44, 0x78);
    }

    fn demo_buttons(&mut self) {
        let l = &mut self.level;
        let (held, ticks) = self.data.demo[l.demo_place.min(self.data.demo.len() - 1)];
        self.held = held;
        let wait = l.demo_wait;
        l.demo_wait = wait.wrapping_sub(1);
        if wait == 0 {
            l.demo_wait = ticks;
            l.demo_place += 1;
        }
    }

    pub(super) fn coin_screen(&mut self) {
        let first = self.step == Step::Begin;
        if first {
            self.clear_below();
            self.demo = false;
            self.later(Task::Print(0x0C));
            self.go(Step::LoadOne);
            self.show_table_later();
            self.palette = PLAIN;
        }
        if self.frame & 7 == 0 {
            // The start buttons are not looked at while this is written.
            self.print(if self.credits == 1 { 9 } else { 10 });
            self.write_credits();
            return;
        }
        if first {
            return;
        }
        let two = self.input.start2 && self.credits > 1;
        if two == self.input.start1 {
            return;
        }
        self.credits -= 1 + u8::from(two);
        let fresh = Turn { lives: self.start_lives, level: 1, intro_to_come: true, ..Turn::default() };
        self.turns = [fresh, if two { fresh } else { Turn::default() }];
        (self.second_turn, self.two_players) = (false, two);
        (0..=usize::from(two)).for_each(|_| self.later(Task::Credits));
        if two {
            self.later(Task::ClearScore(1));
        }
        self.later(Task::ClearScore(0));
        self.clear_below();
        self.go(Step::Begin);
        self.mode = Mode::Game;
    }

    pub(super) fn game(&mut self) {
        match self.step {
            Step::Begin => {
                self.clear_all();
                self.quiet();
                self.go(if self.second_turn { Step::LoadTwo } else { Step::LoadOne });
            }
            Step::LoadOne | Step::LoadTwo => {
                self.turn = self.turns[usize::from(self.step == Step::LoadTwo)];
                self.kind = self.data.order[self.turn.place];
                if self.two_players {
                    self.go_on(0x78);
                } else {
                    self.wait = 1;
                    self.go(Step::Header);
                }
            }
            Step::ShowOne | Step::ShowTwo => {
                self.palette = PLAIN;
                self.later(Task::Print(if self.step == Step::ShowOne { 2 } else { 3 }));
                self.later(Task::ShowScore(1));
                self.go(Step::Header);
                self.show_player(1);
            }
            Step::Header => {
                for task in [Task::Print(4), Task::ShowScore(TOP), Task::ShowScore(0), Task::Lives(0)] {
                    self.later(task);
                }
                self.go(Step::Clear);
                self.show_player(0);
            }
            Step::Clear => {
                if self.waited() {
                    self.clear_below();
                    self.wait = 1;
                    self.go(if self.turn.intro_to_come { Step::Intro } else { Step::HowHigh });
                }
            }
            Step::Intro => self.intro(),
            Step::HowHigh => self.how_high(),
            Step::Unused => {}
            Step::Build => {
                if self.waited() {
                    self.build();
                }
            }
            Step::PlaceMario => self.place_mario(),
            Step::Play => self.play(),
            Step::Die => self.die(),
            Step::LostOne | Step::LostTwo => self.lose_life(),
            Step::OverOne | Step::OverTwo => {
                if self.waited() {
                    let other = usize::from(self.step == Step::OverOne);
                    self.wait = 1;
                    self.go(if self.turns[other].lives != 0 { Step::NextTurn } else { Step::FindName });
                }
            }
            Step::TurnTwo | Step::TurnOne => {
                self.second_turn = self.step == Step::TurnTwo;
                self.player = usize::from(self.second_turn);
                self.go(Step::Begin);
            }
            Step::FindName => self.find_name(),
            Step::EnterName => self.enter_name(),
            Step::Won => self.won(),
            Step::NextTurn => {
                self.clear_all();
                self.go(if self.second_turn { Step::TurnOne } else { Step::TurnTwo });
            }
        }
    }

    fn lose_life(&mut self) {
        let who = usize::from(self.step == Step::LostTwo);
        self.quiet();
        self.turn.intro_to_come = false;
        self.turn.lives = self.turn.lives.wrapping_sub(1);
        self.turns[who] = self.turn;
        if self.turn.lives != 0 {
            let other_plays = if who == 0 { self.two_players } else { self.turns[0].lives != 0 };
            self.go(if other_plays { Step::NextTurn } else { Step::HowHigh });
            return;
        }
        self.rank(self.scores[who], who as u8 * 2 + 1);
        if who == 1 || self.two_players {
            self.later(Task::Print(2 + who));
            self.clear_box(at(7, 19));
        } else {
            self.clear_box(at(7, 20));
        }
        self.later(Task::Print(0));
        self.wait = 0xC0;
        self.go(if who == 0 { Step::OverOne } else { Step::OverTwo });
    }

    /// Puts a score among the high scores if it is good enough.
    fn rank(&mut self, points: u32, whose: u8) {
        let better = self.table.iter().take_while(|line| line.points > points).count();
        if better < self.table.len() {
            self.table[better..].rotate_right(1);
            self.table[better] = HighScore { name: [BLANK; 14], points, whose };
        }
    }

    fn find_name(&mut self) {
        self.write_credits();
        if !self.waited() {
            return;
        }
        self.clear_below();
        (self.second_turn, self.player) = (false, 0);
        let waiting = |whose: u8| self.table.iter().any(|s| s.whose == whose);
        if !waiting(1) {
            if !waiting(3) {
                (self.mode, self.demo) = (Mode::Title, true);
                self.go(Step::Begin);
                return;
            }
            (self.second_turn, self.player) = (true, 1);
        }
        self.go_on(0);
        (0x0D..0x19).for_each(|i| self.later(Task::Print(i)));
    }

    fn enter_name(&mut self) {
        self.write_credits();
        if self.wait == 0 {
            self.palette = PLAIN;
            self.wait = 1;
            let whose = u8::from(self.second_turn) * 2 + 1;
            let line = self.table.iter().position(|s| s.whose == whose).unwrap_or(4);
            self.entry = NameEntry { repeat: 10, blink: 16, seconds: 30, ticks: 62, place: NAME_AT, line, ..NameEntry::default() };
            self.mark_letter(0);
        }
        self.entry.ticks -= 1;
        if self.entry.ticks == 0 {
            self.entry.ticks = 62;
            self.entry.seconds -= 1;
            if self.entry.seconds == 0 {
                self.keep_name();
                return;
            }
            self.number(at(18, 18), u32::from(self.entry.seconds), 2);
        }
        let repeat = std::mem::replace(&mut self.entry.repeat, 10);
        if self.held & JUMPED != 0 {
            match self.entry.letter {
                END => {
                    self.keep_name();
                    return;
                }
                RUB => {
                    let back = self.entry.place + 32;
                    self.entry.place = if back == NAME_AT + 32 { NAME_AT } else { back };
                    self.tiles[self.entry.place] = BLANK;
                }
                letter if self.entry.place != NAME_END => {
                    self.tiles[self.entry.place] = letter + 0x11;
                    self.entry.place -= 32;
                }
                _ => {}
            }
        } else if self.held & (LEFT | RIGHT) == 0 {
            self.entry.repeat = 1;
        } else if repeat != 1 {
            self.entry.repeat = repeat - 1;
        } else {
            let turn = if self.held & LEFT != 0 { END } else { 1 };
            self.mark_letter((self.entry.letter + turn) % (END + 1));
        }
        self.entry.blink -= 1;
        if self.entry.blink == 0 {
            self.entry.blink = 16;
            self.entry.score_hidden ^= true;
            let place = at(6, 20) + self.entry.line * 2;
            if self.entry.score_hidden {
                self.write(place, &[10; 6]);
            } else {
                self.number(place, self.table[self.entry.line].points, 6);
            }
        }
    }

    fn mark_letter(&mut self, letter: u8) {
        self.entry.letter = letter;
        let (x, y) = self.data.name_marker[usize::from(letter)];
        self.sprites[slot::NAME_MARKER] = Sprite { x, look: 0x72, colour: 0x0C, y };
    }

    fn keep_name(&mut self) {
        let line = &mut self.table[self.entry.line];
        line.whose = 0;
        for i in 0..12 {
            line.name[i + 2] = self.tiles[NAME_AT - i * 32];
        }
        self.wait = 0x80;
        self.go(Step::FindName);
        (0x14..0x19).for_each(|i| self.later(Task::Print(i)));
        self.later(Task::Print(0x1A));
    }

    /// Kong climbs up with Pauline, and the girders bend under him.
    fn intro(&mut self) {
        match self.level.intro_stage {
            0 => {
                self.palette = GIRDERS;
                self.draw_shapes(|d| &d.intro_level);
                self.tiles[at(8, 3)] = BLANK;
                self.tiles[at(10, 3)] = BLANK;
                self.tiles[at(16, 10)] = 0xD4;
                self.level.kong_wait = 0;
                (self.level.intro_path, self.level.intro_hop) = (0, 0);
                self.wait = 0x40;
            }
            1 => {
                if !self.waited() {
                    return;
                }
                self.pose(|d| &d.poses.climbing);
                self.move_kong(0x30, 0x99);
                self.level.intro_row = 0x1F;
                self.sprites[3].x = 0;
                self.tune(1);
            }
            2 => {
                self.climb();
                if self.level.kong_wait & 15 == 0 {
                    self.pull_ladder_up();
                }
                if self.sprites[slot::KONG].y >= 0x5D {
                    return;
                }
                self.wait = 0x20;
            }
            3 | 5 => {
                if !self.waited() {
                    return;
                }
            }
            4 => {
                if self.frame & 1 != 0 {
                    return;
                }
                if let Some(y) = self.data.intro_jump.get(self.level.intro_path) {
                    self.level.intro_path += 1;
                    self.move_kong(0, *y as u8);
                    return;
                }
                self.pose(|d| &d.poses.standing);
                self.sprites[..2].copy_from_slice(&self.data.pauline);
                self.move_kong(0x50, 0xFC);
                while self.level.intro_row != 10 {
                    self.pull_ladder_up();
                }
                self.effect(STOMP);
                self.draw_shapes(|d| &d.intro_first_bend);
                self.tiles[at(24, 10)] = BLANK;
                self.tiles[at(25, 10)] = BLANK;
                self.level.intro_bends = 5;
                self.wait = 0x20;
            }
            6 => {
                if self.frame & 1 != 0 {
                    return;
                }
                if let Some(y) = self.data.intro_hop.get(self.level.intro_hop) {
                    self.level.intro_hop += 1;
                    self.move_kong(0xFF, *y as u8);
                    return;
                }
                self.level.intro_hop = 0;
                self.effect(STOMP);
                self.level.intro_bends -= 1;
                let bend = usize::from(self.level.intro_bends);
                self.draw_shapes(|d| &d.intro_bends[bend]);
                if bend != 0 {
                    return;
                }
                self.wait = 0xB0;
            }
            _ => {
                // He opens his mouth and shuts it again.
                let mouth = &mut self.sprites[6].look;
                if self.wait == 0x90 {
                    *mouth = mouth.wrapping_add(1);
                    self.tune(15);
                } else if self.wait == 0x18 {
                    *mouth = mouth.wrapping_sub(1);
                }
                if self.waited() {
                    self.level.intro_stage = 0;
                    self.go_on(1);
                }
                return;
            }
        }
        self.level.intro_stage += 1;
    }

    /// The ladders Kong came by go up after him.
    fn pull_ladder_up(&mut self) {
        let row = usize::from(self.level.intro_row);
        for place in [at(13, 0), at(15, 0)] {
            self.tiles[place + row - 32] = self.tiles[place + row];
        }
        self.level.intro_row -= 1;
    }

    /// Every eight ticks, Kong climbs a little.
    fn climb(&mut self) {
        self.level.kong_wait = self.level.kong_wait.wrapping_add(1);
        if self.level.kong_wait & 7 != 0 {
            return;
        }
        self.move_kong(0, 0xFC);
        for i in [2, 3, 7, 8] {
            self.sprites[i].look ^= 0x81;
        }
        self.sprites[11].look ^= self.roll() & 0x80;
    }

    fn how_high(&mut self) {
        // Silence for as long as this waits.
        self.quiet();
        if !self.waited() {
            return;
        }
        self.clear_below();
        self.later(Task::Lives(u8::from(self.mario.alive)));
        self.palette = HOW_HIGH;
        self.tune(2);
        let t = &mut self.turn;
        t.height = t.height.min(5);
        if t.height_place != t.place + 1 {
            t.height += 1;
        }
        t.height_place = t.place + 1;
        for i in 0..usize::from(self.turn.height) {
            // Kong is four by six tiles, numbered down its columns from the right.
            let foot = at(16, 28) - i * 4;
            let mut tile = 0x50;
            for column in 0..6 {
                for row in 0..4 {
                    self.tiles[foot + column * 32 - row] = tile;
                    tile += 1;
                }
            }
            let sign = at(7, 28) - i * 4;
            for (k, letter) in self.data.heights[i].iter().enumerate() {
                self.tiles[sign + 96 - k * 32] = *letter;
            }
            self.tiles[sign - 32] = 0x8B;
        }
        self.later(Task::Print(7));
        self.wait = 0xA0;
        self.go(Step::Build);
    }

    /// Draws the level and puts everything in it.
    fn build(&mut self) {
        self.clear_below();
        self.level.bonus_shown = 0;
        self.later(Task::CountBonus);
        (self.palette, self.sounds.background) = match self.kind {
            1 => (GIRDERS, 8),
            2 => (HOW_HIGH, 9),
            3 => (GIRDERS, 10),
            _ => (RIVETS, 11),
        };
        let columns: &[(usize, usize, usize)] = match self.kind {
            3 => &[(at(5, 13), 17, 15), (at(13, 13), 17, 15)],
            4 => &[(at(9, 7), 4, 28), (at(19, 7), 4, 28)],
            _ => &[],
        };
        // The lifts' shafts, and the posts of the rivet level.
        for (place, height, gap) in columns {
            self.tiles[*place..][..*height].fill(0xFD);
            self.tiles[place + height + gap..][..*height].fill(0xFC);
        }
        let kind = usize::from(self.kind.clamp(1, 4)) - 1;
        self.draw_shapes(|d| &d.levels[kind]);
        if self.kind == 4 {
            for place in self.data.rivets {
                (self.tiles[place], self.tiles[place + 1]) = (0xB8, 0xB7);
            }
        }
        if self.kind == 2 {
            for place in [at(2, 12), at(25, 12)] {
                (self.tiles[place], self.tiles[place + 2]) = (BLANK, 0xC0);
            }
        }
        self.set_up();
        self.go_on(0x40);
        self.pose(|d| &d.poses.standing);
        self.sprites[..2].copy_from_slice(&self.data.pauline);
        match self.kind {
            1 => self.move_kong(0, 0xFC),
            4 => {
                self.move_kong(0x44, 0);
                for s in &mut self.sprites[..2] {
                    (s.x, s.y) = (s.x.wrapping_add(0x10), s.y.wrapping_sub(8));
                }
            }
            _ => {}
        }
    }

    fn place_mario(&mut self) {
        if !self.waited() {
            return;
        }
        let (x, y) = if self.kind == 3 { (0x16, 0xE0) } else { (0x3F, 0xF0) };
        let m = &mut self.mario;
        (m.alive, m.x, m.look, m.colour, m.y, m.pause) = (true, x, 0x80, 2, y, 1);
        self.show_mario();
        self.step = self.step.next();
        self.later(Task::Lives(1));
    }

    /// Mario spins round and lies down.
    fn die(&mut self) {
        self.awards();
        if self.level.die_stage > 2 || !self.waited() {
            return;
        }
        let s = &mut self.sprites[slot::MARIO];
        match self.level.die_stage {
            0 => {
                s.look = s.look & 0x80 | 0x78;
                self.level.die_stage = 1;
                self.level.die_turns = 13;
                self.wait = 8;
                self.hide_dangers();
                self.sounds.death = 3;
            }
            1 => {
                self.wait = 8;
                self.level.die_turns -= 1;
                if self.level.die_turns == 0 {
                    s.look = s.look & 0x80 | 0x7A;
                    self.level.die_stage = 2;
                    self.wait = 0x80;
                } else {
                    let mirror = s.look << 7;
                    s.look ^= mirror | 1;
                    s.colour ^= mirror;
                }
            }
            _ => {
                self.sprites[slot::MARIO].x = 0;
                self.sprites[slot::LIFTS..][..6].iter_mut().for_each(|s| s.x = 0);
                self.wait = 1;
                self.step = self.step.next();
                if self.second_turn {
                    self.step = self.step.next();
                }
            }
        }
    }

    pub(super) fn hide_dangers(&mut self) {
        for (from, count) in [(slot::GAPS, 2), (slot::BARRELS, 10), (slot::PIES, 11), (slot::PRIZES, 5)] {
            self.sprites[from..][..count].iter_mut().for_each(|s| s.x = 0);
        }
    }

    /// The next level's kind, after which "how high" comes.
    fn next_level(&mut self, wait: u8) {
        self.turn.place += 1;
        if self.turn.place >= self.data.order.len() {
            // The last round of levels is played again and again.
            self.turn.place = 14;
        }
        self.kind = self.data.order[self.turn.place];
        self.later(Task::WinBonus);
        self.level.win_stage = 0;
        self.wait = wait;
        self.go(Step::HowHigh);
    }

    fn won(&mut self) {
        self.hide_dangers();
        if self.kind & 4 != 0 {
            self.awards();
            self.kong_falls();
            return;
        }
        // The two parts before he climbs away differ between the levels.
        match (self.level.win_stage, self.kind) {
            (0, 2) => {
                self.show_heart();
                let x = self.sprites[4].x.wrapping_sub(0x3B);
                self.pose(|d| &d.poses.standing);
                self.move_kong(x, 0);
                self.level.win_stage += 1;
            }
            (1, 2) => {
                // The belt takes him to his ladder.
                self.level.belts[0].wait = 0;
                let (push, x) = (self.level.belts[0].push, self.sprites[4].x);
                if (0x5A..0x5D).contains(&x) {
                    self.grab_ladder();
                    self.level.win_stage += 1;
                    return;
                }
                if (x < 0x5A) == (push & 0x80 != 0) {
                    self.level.belts[0].wait = 1;
                }
                self.run_top_belt();
                self.move_kong(self.level.belts[0].push, 0);
            }
            (0, _) => {
                self.show_heart();
                self.pose(|d| &d.poses.standing);
                self.wait = 0x20;
                self.next_win_stage();
            }
            (1, _) => {
                if self.waited() {
                    self.pose(|d| &d.poses.barrel[0]);
                    self.wait = 0x20;
                    self.level.win_stage += 1;
                    if self.kind == 3 {
                        self.move_kong(0, 4);
                    }
                }
            }
            (2, 1 | 3) => {
                if self.waited() {
                    self.grab_ladder();
                    self.next_win_stage();
                }
            }
            (stage, kind) => match stage + u8::from(kind == 2) {
                3 => {
                    self.climb();
                    if self.sprites[4].y < 0x2C {
                        for i in [0, 1, 3] {
                            self.sprites[i].x = 0;
                        }
                        self.sprites[9].x = 0x6B;
                        self.sprites[11].x = 0x6A;
                        // The heart breaks.
                        self.sprites[slot::HEART].look += 1;
                        self.level.win_stage += 1;
                    }
                }
                4 => {
                    self.climb();
                    let kong = &mut self.sprites[slot::KONG..][..10];
                    kong.iter_mut().filter(|s| s.y < 0x19).for_each(|s| s.x = 0);
                    if kong.iter().all(|s| s.x == 0) {
                        self.wait = 0x40;
                        self.level.win_stage += 1;
                    }
                }
                _ => {
                    if self.waited() {
                        self.next_level(0x30);
                    }
                }
            },
        }
    }

    fn next_win_stage(&mut self) {
        self.level.win_stage += 1;
        if self.kind == 1 {
            self.move_kong(0, 0xFC);
        }
    }

    fn grab_ladder(&mut self) {
        self.pose(|d| &d.poses.climbing);
        self.sprites[3].x = 0x66;
        self.sprites[9].x = 0;
        self.sprites[11].x = 0;
        self.level.kong_wait = 0;
    }

    fn show_heart(&mut self) {
        self.quiet();
        self.sprites[slot::HEART] = Sprite { x: 0x80, look: 0x76, colour: 9, y: 0x20 };
        self.sprites[1].look = 0x13;
        self.three(at(15, 4), BLANK);
        self.tune(7);
    }

    /// With all the rivets out, the middle falls down and Kong with it.
    fn kong_falls(&mut self) {
        match self.level.win_stage {
            0 => {
                self.quiet();
                self.tune(14);
                self.three(at(12, 3), BLANK);
                self.three(at(17, 3), BLANK - 3);
                for (i, place) in [at(7, 26), at(7, 21), at(7, 16), at(7, 11)].into_iter().enumerate() {
                    self.clear_box(place);
                    self.draw_shapes(|d| &d.collapse[i]);
                }
                self.pose(|d| &d.poses.standing);
                self.move_kong(0x44, 0);
                self.sprites[1].look = 0x13;
                self.wait = 0x20;
                self.level.kong_beat = 0x80;
            }
            1 => {
                if !self.waited() {
                    return;
                }
            }
            2 => {
                self.level.kong_beat = self.level.kong_beat.wrapping_add(1);
                let beat = self.level.kong_beat;
                if beat != 0 {
                    if beat & 7 == 0 {
                        self.beat_chest(beat & 8 != 0);
                        self.move_kong(0x44, 0);
                    }
                    return;
                }
                self.pose(|d| &d.poses.standing);
                self.move_kong(0x44, 0);
                self.wait = 0x20;
            }
            3 => {
                if !self.waited() {
                    return;
                }
                self.pose(|d| &d.poses.upside_down);
                self.effect(FALL);
            }
            4 => {
                self.move_kong(0, 1);
                if self.sprites[6].y != 0xD0 {
                    return;
                }
                self.sprites[6].look = 0x20;
                self.sprites[slot::STARS] = Sprite { x: 0x7F, look: 0x39, colour: 1, y: 0xD8 };
                self.clear_box(at(7, 6));
                self.draw_shapes(|d| &d.reunion);
                self.sprites[..2].iter_mut().for_each(|s| s.y = s.y.wrapping_add(0x28));
                self.level.kong_wait = 0;
                self.effect(STOMP);
            }
            _ => {
                self.reunite();
                return;
            }
        }
        self.level.win_stage += 1;
    }

    pub(super) fn beat_chest(&mut self, left: bool) {
        self.pose(|d| if left { &d.poses.left_arm } else { &d.poses.right_arm });
    }

    fn reunite(&mut self) {
        self.level.kong_wait = self.level.kong_wait.wrapping_sub(1);
        let left = self.level.kong_wait;
        if left == 0 {
            self.turn.level = self.turn.level.wrapping_add(1);
            self.turn.height = 0;
            self.next_level(0xE0);
            return;
        }
        if left & 7 != 0 {
            return;
        }
        self.sprites[slot::STARS].look ^= 0x80;
        let face = &mut self.sprites[6].look;
        *face = next_picture(*face & !0x20, 0) | 0x20;
        let on_left = self.mario.x < 0x80;
        if left == 0xE0 {
            let m = &mut self.sprites[slot::MARIO];
            (m.y, m.look, m.x) = if on_left { (0x50, 0x80, 0x5F) } else { (0x50, 0, 0x9F) };
        }
        if left == 0xC0 {
            self.tune(if self.turn.level & 1 != 0 { 12 } else { 5 });
            self.sprites[slot::HEART] = Sprite { x: if on_left { 0x6F } else { 0x8F }, look: 0x76, colour: 9, y: 0x40 };
        }
    }
}

/// The picture after this one, for walking, rolling and rocking. Each `way`
/// goes round four pictures in its own order.
pub(super) fn next_picture(now: u8, way: u8) -> u8 {
    let order: [u8; 4] = match way & 5 {
        0 => [0, 0, 1, 2],
        1 => [0, 1, 3, 2],
        4 => [0, 3, 2, 1],
        _ => [2, 3, 1, 0],
    };
    let now = if way & 1 == 1 && now & 4 != 0 { now - 1 } else { now };
    let i = (1..=4).find(|i| order[i % 4] == now).unwrap_or(0);
    match order[(i + 1) % 4] {
        3 if way & !4 == 1 => 4,
        next => next,
    }
}
