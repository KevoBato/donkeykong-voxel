//! The level with conveyor belts, pies and ladders that slide away.
use super::*;

/// The top belt runs one way, the middle one from or to its middle, and the
/// low one one way. Each turns round when its wait is over.
const TOP_BELT: usize = 0;
const MIDDLE: usize = 1;
const LOW: usize = 2;
const BACKWARD: u8 = 0xFF;

impl World {
    /// Pies and fires are due every so often.
    pub(super) fn send_dangers(&mut self) {
        if !self.on_levels(&[2, 4]) || !self.mario.alive {
            return;
        }
        let often = (self.level.difficulty + 1) / 2 + u8::from(self.kind == 2);
        let mask = if often == 0 { 0 } else { 0xFF >> (often - 1) };
        if self.frame & mask == 0 {
            (self.level.fire_due, self.level.pie_due) = (true, true);
        }
    }

    pub(super) fn pies(&mut self) {
        if self.kind != 2 {
            return;
        }
        self.new_pie();
        for i in 0..6 {
            if self.level.pies[i].here {
                self.move_pie(i);
            }
        }
        for (p, s) in self.level.pies.iter().zip(&mut self.sprites[slot::PIES..]) {
            if p.here {
                *s = p.sprite();
            }
        }
    }

    fn new_pie(&mut self) {
        if self.level.pie_wait == 0 {
            if !self.level.pie_due {
                return;
            }
            let Some(i) = self.level.pies.iter().position(|p| !p.here) else { return };
            let low = self.roll() < 0x60 || self.level.belts[MIDDLE].way == 1;
            let from_right = if low { self.level.belts[LOW].way & 0x80 != 0 } else { self.roll() < 0x68 };
            let p = &mut self.level.pies[i];
            (p.here, p.look, p.w, p.h) = (true, 0x4B, 8, 3);
            p.y = if low { 0xCC } else { 0x7C };
            p.x = if from_right { 0xF8 } else { 7 };
            (self.level.pie_wait, self.level.pie_due) = (0x7C, false);
            // The original means to count its wait here, and counts this instead.
            self.spin = self.spin.wrapping_sub(1);
            return;
        }
        self.level.pie_wait -= 1;
    }

    fn move_pie(&mut self, i: usize) {
        let push = self.level.middle_push(self.level.pies[i].x);
        let low = self.level.belts[LOW].push;
        let p = &mut self.level.pies[i];
        let on_middle = p.y == 0x7C;
        // Over the edge, or into the oil in the middle.
        if p.x.wrapping_add(7) < 14 || on_middle && p.x == 0x80 {
            (p.here, p.x) = (false, 0);
            self.sprites[slot::PIES + i].x = 0;
        } else {
            p.x = p.x.wrapping_add(if on_middle { push } else { low });
        }
    }

    pub(super) fn belts(&mut self) {
        if self.kind != 2 {
            return;
        }
        self.run_top_belt();
        // The middle one always runs to its middle while Mario is above it.
        let below = self.mario.y >= 0xC0;
        let even = self.frame & 1 == 0;
        let b = &mut self.level.belts[MIDDLE];
        if !below {
            if b.way & 0x80 == 0 {
                b.way = BACKWARD;
            }
        } else if even {
            b.count(0xC0);
        }
        self.run_belt(MIDDLE);
        if self.frame & 31 == 0 {
            // These rollers turn by how far the belt's wait is, as they always did.
            let backward = self.level.belts[MIDDLE].wait & 0x80 != 0;
            self.turn_rollers(slot::ROLLERS + 2, backward);
            self.sprites[slot::ROLLERS + 2].look = self.sprites[slot::ROLLERS + 3].look & 0x7F;
        }
        if even {
            self.level.belts[LOW].count(0xFF);
        }
        self.run_belt(LOW);
        if self.frame & 31 == 2 {
            self.turn_rollers(slot::ROLLERS + 4, self.level.belts[LOW].way & 0x80 != 0);
        }
        self.carry_mario();
    }

    pub(super) fn run_top_belt(&mut self) {
        if self.frame & 1 == 0 {
            self.level.belts[TOP_BELT].count(0x80);
        }
        self.run_belt(TOP_BELT);
        if self.frame & 31 == 1 {
            self.turn_rollers(slot::ROLLERS, self.level.belts[TOP_BELT].way & 0x80 != 0);
        }
    }

    /// The belts move on every second tick.
    fn run_belt(&mut self, i: usize) {
        let odd = self.frame & 1 != 0;
        let b = &mut self.level.belts[i];
        b.push = 0;
        if odd {
            b.way = if b.way & 0x80 != 0 { BACKWARD } else { 1 };
            b.push = b.way;
        }
    }

    /// The wheels at the ends, which have three pictures each.
    fn turn_rollers(&mut self, first: usize, backward: bool) {
        let turn = |look: &mut u8, by: u8, from: u8, to: u8| {
            *look = look.wrapping_add(by);
            if *look == from {
                *look = to;
            }
        };
        let (left, right) = self.sprites[first..].split_at_mut(1);
        if backward {
            turn(&mut left[0].look, 0xFF, 0x4F, 0x52);
            turn(&mut right[0].look, 1, 0xD3, 0xD0);
        } else {
            turn(&mut left[0].look, 1, 0x53, 0x50);
            turn(&mut right[0].look, 0xFF, 0xCF, 0xD2);
        }
    }

    fn carry_mario(&mut self) {
        let push = match self.mario.y {
            0x50 => self.level.belts[TOP_BELT].push,
            0x78 => self.level.middle_push(self.mario.x),
            0xC8 => self.level.belts[LOW].push,
            _ => return,
        };
        self.mario.x = self.mario.x.wrapping_add(push);
        self.sprites[slot::MARIO].x = self.mario.x;
        let (left, right) = self.walls();
        if right {
            self.mario.x -= 1;
        } else if left {
            self.mario.x += 1;
        }
    }

    /// The ladders at the sides slide down, stay for a while and come up again.
    pub(super) fn sliding_ladders(&mut self) {
        if self.kind != 2 {
            return;
        }
        let i = usize::from(self.frame & 1 == 0);
        let mut s = self.level.sliding[i];
        match s.state {
            0 => {
                s.wait = s.wait.wrapping_sub(1);
                let goes = s.wait == 0;
                if goes {
                    s.state = 1;
                }
                if self.is_on(&s) {
                    self.mario.ladder_is_broken = goes;
                }
            }
            1 => {
                s.step_wait -= 1;
                if s.step_wait == 0 {
                    s.step_wait = 4;
                    s.y += 1;
                    self.sprites[slot::LADDERS + i].y = s.y;
                    if s.y == 0x78 {
                        s.state = 2;
                    }
                    if self.is_on(&s) {
                        self.slide_mario();
                    }
                }
            }
            2 => {
                if self.random & 0x3C == 0 {
                    s.state = 3;
                }
            }
            _ => {
                s.step_wait -= 1;
                if s.step_wait == 0 {
                    s.step_wait = 2;
                    s.y -= 1;
                    self.sprites[slot::LADDERS + i].y = s.y;
                    if s.y == 0x68 {
                        (s.state, s.wait) = (0, 0x80);
                    }
                }
            }
        }
        self.level.sliding[i] = s;
    }

    fn is_on(&self, s: &SlidingLadder) -> bool {
        self.mario.y < 0x7A && !self.mario.in_air && self.mario.x == s.x
    }

    fn slide_mario(&mut self) {
        let m = &mut self.mario;
        if m.y >= 0x68 && m.y & 1 == 0 {
            m.half_step = m.y & 2 != 0;
            return;
        }
        m.y += 1;
        let shown = &mut self.sprites[slot::MARIO];
        (shown.look, shown.y) = (3, shown.y.wrapping_add(1));
    }
}

impl Belt {
    fn count(&mut self, again: u8) {
        self.wait = self.wait.wrapping_sub(1);
        if self.wait == 0 {
            self.wait = again;
            // It turns round at its next step.
            self.way = if self.way & 0x80 != 0 { 2 } else { 0xFE };
        }
    }
}

impl Level {
    /// The two halves of the middle belt go opposite ways.
    fn middle_push(&self, x: u8) -> u8 {
        let push = self.belts[MIDDLE].push;
        if x >= 0x80 { push } else { push.wrapping_neg() }
    }
}
