//! The state as the arcade machine keeps it in memory, to check this game
//! against the original with. Only for tests.
use super::*;

/// Something to change in the middle of a level, to see more of the game.
#[derive(Clone, Copy, Debug)]
pub enum Nudge {
    Mario(u8, u8),
    Hammer,
    Level(u8),
    Thousands(u8),
    BonusLeft(u8),
    RivetsLeft(u8),
}

impl World {
    /// Does it here, and says what to change in the original's memory.
    pub fn nudge(&mut self, n: Nudge) -> Vec<(u16, u8)> {
        match n {
            Nudge::Mario(x, y) => {
                (self.mario.x, self.mario.y) = (x, y);
                vec![(0x6203, x), (0x6205, y)]
            }
            Nudge::Hammer => {
                (self.mario.hammer, self.level.hammers[0].taken) = (true, true);
                vec![(0x6217, 1), (0x6681, 1)]
            }
            Nudge::Level(n) => {
                self.turn.level = n;
                vec![(0x6229, n)]
            }
            Nudge::Thousands(n) => {
                self.scores[self.player] = u32::from(n) * 1000;
                let at = 0x60B2 + 3 * self.player as u16;
                to_digits(self.scores[self.player]).iter().enumerate().map(|(i, b)| (at + i as u16, *b)).collect()
            }
            Nudge::BonusLeft(n) => {
                self.level.bonus = n;
                vec![(0x62B1, n)]
            }
            Nudge::RivetsLeft(n) => {
                self.level.rivets_left = n;
                vec![(0x6290, n)]
            }
        }
    }

    /// Addresses and what the original has there.
    pub fn as_memory(&self) -> Vec<(u16, u8)> {
        let mut out = Vec::new();
        let mut put = |at: u16, bytes: &[u8]| out.extend(bytes.iter().enumerate().map(|(i, b)| (at + i as u16, *b)));
        let bcd = |n: u8| n / 10 * 16 + n % 10;
        put(0x7400, &self.tiles);
        for (i, s) in self.sprites.iter().enumerate() {
            put(0x6900 + i as u16 * 4, &[s.x, s.look, s.colour, s.y]);
        }
        put(0x6001, &[bcd(self.credits)]);
        put(0x6005, &[self.mode as u8]);
        put(0x6007, &[self.demo.into(), self.long_wait, self.wait, self.step as u8]);
        put(0x600D, &[self.player as u8, self.second_turn.into(), self.two_players.into()]);
        put(0x6010, &[self.held]);
        put(0x6018, &[self.random]);
        put(0x601A, &[self.frame]);
        put(0x6080, &self.sounds.effects);
        put(0x6088, &[self.sounds.death, self.sounds.background]);
        if self.sounds.tune_left != 0 {
            put(0x608A, &[self.sounds.tune]);
        }
        put(0x608B, &[self.sounds.tune_left]);
        put(0x60B2, &to_digits(self.scores[0]));
        if self.scores[1] != 0 {
            put(0x60B5, &to_digits(self.scores[1]));
        }
        put(0x60B8, &to_digits(self.scores[2]));
        put(0x6100, &self.scores());

        let m = &self.mario;
        let [across, x_low] = m.flight.across.to_be_bytes();
        let [rise, y_low] = m.flight.rise.to_be_bytes();
        put(0x6200, &[m.alive.into()]);
        put(0x6202, &[m.stride, m.x]);
        put(0x6205, &[m.y]);
        put(0x6207, &[m.look, m.colour]);
        put(0x620B, &[m.was.0, m.was.1]);
        put(0x620F, &[m.pause]);
        if m.in_air {
            put(0x6204, &[m.flight.x_part]);
            put(0x6206, &[m.flight.y_part]);
            put(0x620E, &[m.jumped_from]);
            put(0x6210, &[across, x_low, rise, y_low, m.flight.ticks]);
        }
        put(0x6215, &[m.on_ladder.into(), m.in_air.into(), m.hammer.into(), m.grabbed.into(), m.ladder_stuck.into()]);
        put(0x621A, &[m.ladder_is_broken.into(), m.ladder.0, m.ladder.1]);
        put(0x621E, &[m.crouch, m.dropping.into(), m.fell.into(), m.slipped.into(), m.half_step.into()]);
        put(0x6224, &[m.quiet_step.into(), m.prize_tune_due.into()]);
        put(0x6227, &[self.kind]);
        let turn = |t: &Turn| [t.lives, t.level, 0x65 + t.place as u8, 0x3A, t.intro_to_come.into(), t.extra_life_given.into(), t.height];
        if self.mode == Mode::Game && self.step >= Step::Header {
            put(0x6228, &turn(&self.turn));
            put(0x6040, &turn(&self.turns[0]));
        } else {
            put(0x6228, &[self.turn.lives, self.turn.level]);
        }

        let l = &self.level;
        for (i, s) in l.sliding.iter().enumerate() {
            put(0x6280 + 8 * i as u16, &[s.state, s.wait, s.x, s.y, s.step_wait]);
        }
        put(0x6290, &[l.rivets_left]);
        put(0x6292, &l.rivets.map(u8::from));
        put(0x62A0, &[l.belts[0].wait, l.belts[0].way, l.belts[1].wait, l.belts[1].way]);
        put(0x62A5, &[l.belts[2].wait, l.belts[2].way, l.lift_wait]);
        put(0x62AF, &[l.kong_wait, l.bonus_start, l.bonus, l.bonus_for_blue, l.bonus_ticks, l.bonus_wait]);
        put(0x62B8, &[l.flame_wait, l.flame, l.flare]);
        put(0x6340, &[l.award.stage]);
        if l.award.stage == 2 {
            put(0x6341, &[l.award.left]);
        }
        put(0x6345, &[l.smash_stage]);
        put(0x6348, &[l.oil_lit.into()]);
        put(0x6350, &[l.smashing.into()]);
        put(0x6380, &[l.difficulty, l.difficulty_steps]);
        put(0x6382, &[u8::from(l.throw_wild) | u8::from(l.throw_skip) << 1 | u8::from(l.throw_blue) << 7]);
        put(0x6384, &[l.difficulty_ticks, l.intro_stage, l.time_up, l.time_up_wait, l.win_stage]);
        put(0x638A, &[l.title_wait]);
        put(0x638C, &[l.bonus_shown, l.intro_bends, l.intro_row, l.throw_pose]);
        put(0x6390, &[l.kong_beat, l.kong_beats.into(), l.throw_due.into(), l.throwing.into(), l.hammer_ticks, l.hammer_rounds]);
        put(0x6396, &[u8::from(l.spring_due) * 3]);
        put(0x6398, &[l.on_lift.into()]);
        put(0x639A, &[l.pie_due.into(), l.pie_wait]);
        put(0x639D, &[l.die_stage, l.die_turns]);
        put(0x63A0, &[l.fire_due.into()]);
        put(0x63A3, &[l.belts[0].push]);
        put(0x63A5, &[l.belts[1].push, l.belts[2].push]);
        put(0x63B8, &[l.bonus_gone.into()]);

        let mut body = |at: u16, b: &Body| {
            put(at, &[b.here.into()]);
            for (i, v) in [(3, b.x), (5, b.y), (7, b.look), (8, b.colour), (9, b.w), (10, b.h)] {
                put(at + i, &[v]);
            }
        };
        l.gaps.iter().enumerate().for_each(|(i, g)| body(0x64A0 + 32 * i as u16, g));
        l.pies.iter().enumerate().for_each(|(i, p)| body(0x65A0 + 16 * i as u16, p));
        body(0x66A0, &l.oil);
        for (i, s) in l.springs.iter().enumerate() {
            body(0x6500 + 16 * i as u16, &s.body);
        }
        for (i, s) in l.lifts.iter().enumerate() {
            body(0x6600 + 16 * i as u16, &s.body);
        }
        for (i, h) in l.hammers.iter().enumerate() {
            body(0x6680 + 16 * i as u16, &h.body);
        }
        for (i, f) in l.fires.iter().enumerate() {
            body(0x6400 + 32 * i as u16, &f.body);
        }
        for (i, b) in l.barrels.iter().enumerate().filter(|(_, b)| !b.held) {
            body(0x6700 + 32 * i as u16, &b.body);
        }
        for (i, f) in l.fires.iter().enumerate() {
            let at = 0x6400 + 32 * i as u16;
            let heading = [0, 1, 2, 4, 8][f.heading as usize];
            put(at + 13, &[heading, f.x, f.y]);
            put(at + 19, &[f.bob, f.climb_wait, f.flicker, f.think]);
            put(at + 24, &[f.leaving.into(), u8::from(f.lurks) * 2]);
            put(at + 28, &[f.lurk_wait, f.climbed.into()]);
            put(at + 31, &[f.ladder_end]);
        }
        for (i, h) in l.hammers.iter().enumerate() {
            put(0x6681 + 16 * i as u16, &[h.taken.into()]);
            put(0x668E + 16 * i as u16, &[h.offset.0, h.offset.1]);
        }
        for (i, b) in l.barrels.iter().enumerate().filter(|(_, b)| b.body.here && !b.held) {
            let at = 0x6700 + 32 * i as u16;
            put(at + 1, &[b.wild.into()]);
            let ([a, al], [r, rl]) = (b.flight.across.to_be_bytes(), b.flight.rise.to_be_bytes());
            put(at + 14, &[b.bounces, b.turn_wait, a, al, r, rl, b.flight.ticks, b.blue.into()]);
            put(at + 4, &[b.flight.x_part]);
            put(at + 6, &[b.flight.y_part]);
            put(at + 23, &[b.ladder_end]);
            put(at + 25, &[b.last_y]);
        }
        out
    }
}
