//! The fires that come out of the oil and hunt Mario.
use super::girders::follow_slope;
use super::mario::is_ground;
use super::*;

const MIRROR: u8 = 0x80;

impl World {
    pub(super) fn fires(&mut self) {
        // They rest now and then, less often when it is harder.
        let part = self.frame & 7;
        let moves = match self.level.difficulty {
            0 | 1 => part & 1 == 1,
            2 => part < 5,
            3 | 4 => part & 3 < 3,
            _ => part < 7,
        };
        if !moves || !self.new_fires() {
            return;
        }
        if self.level.difficulty >= 3 && self.random & 3 == 1 && self.frame == 1 {
            self.level.fires[1].lurks = true;
            self.level.fires[3].lurks = true;
        }
        for i in 0..5 {
            if self.level.fires[i].body.here {
                let mut f = self.level.fires[i];
                self.fire(&mut f);
                self.level.fires[i] = f;
            }
        }
        for (f, s) in self.level.fires.iter().zip(&mut self.sprites[slot::FIRES..]) {
            if f.body.here {
                *s = f.body.sprite();
            }
        }
    }

    /// Brings in a fire that is due. False when there are none at all.
    fn new_fires(&mut self) -> bool {
        // They turn blue when Mario has the hammer.
        let colour = u8::from(!self.mario.hammer);
        let kind = self.kind;
        let l = &mut self.level;
        let mut count = 0;
        for f in &mut l.fires {
            if f.body.here {
                count += 1;
                f.body.colour = colour;
                continue;
            }
            // The pie level has no more of them than it is hard.
            if kind == 2 && l.difficulty == count {
                return true;
            }
            if l.fire_due {
                (f.body.here, f.leaving, l.fire_due) = (true, true, false);
                count += 1;
            }
        }
        l.fire_due = false;
        count != 0
    }

    fn fire(&mut self, f: &mut Fire) {
        if f.leaving {
            match self.kind {
                1 => self.leap_from_oil(f),
                2 => self.leap_from_pie_oil(f),
                _ => self.come_from_corner(f),
            }
            return;
        }
        let climbs = |f: &Fire| matches!(f.heading, Heading::Down | Heading::Up);
        let was_climbing = climbs(f);
        let decides = if was_climbing {
            true
        } else if f.lurks {
            self.lurk(f);
            true
        } else {
            self.think(f);
            self.random & 3 == 0
        };
        // Without a heading it drifts left, but for the ticks it decides in.
        if was_climbing || !decides || f.heading != Heading::Still {
            if decides {
                self.look_for_ladder(f);
            }
            if climbs(f) {
                climb(f);
            } else {
                self.wander(f);
            }
        }
        // It bobs up and down as it goes.
        f.bob = if f.bob == 0 { 17 } else { f.bob - 1 };
        f.body.x = f.x;
        f.body.y = f.y.wrapping_add_signed(self.data.fire_bob[usize::from(f.bob)]);
    }

    fn wander(&mut self, f: &mut Fire) {
        let right = f.heading == Heading::Right;
        f.body.look = f.body.look & !MIRROR | if right { MIRROR } else { 0 };
        f.x = f.x.wrapping_add(if right { 1 } else { 0xFF });
        flicker(f);
        self.keep_level(f);
        if !is_ground(self.tile(f.x, f.y.wrapping_add(12))) {
            // The edge: back again.
            (f.heading, f.x) = if right { (Heading::Left, f.x.wrapping_sub(1)) } else { (Heading::Right, f.x.wrapping_add(1)) };
            self.keep_level(f);
        } else if f.x < 0x10 {
            f.heading = Heading::Right;
        } else if f.x >= 0xF0 {
            f.heading = Heading::Left;
        }
    }

    fn keep_level(&self, f: &mut Fire) {
        if self.kind == 1 {
            f.y = follow_slope(f.x, f.y, f.heading == Heading::Right);
        }
    }

    /// Makes up its mind again every 44 ticks.
    fn think(&mut self, f: &mut Fire) {
        if f.think == 0 {
            f.think = 0x2B;
            f.heading = if self.random & 1 != 0 { Heading::Right } else { Heading::Still };
        }
        f.think -= 1;
    }

    /// Waits at the top of a ladder it came up while Mario is below.
    fn lurk(&mut self, f: &mut Fire) {
        if f.lurk_wait != 0 {
            f.lurk_wait -= 1;
            if f.lurk_wait != 0 {
                f.heading = Heading::Still;
                return;
            }
        } else if !f.climbed {
            self.think(f);
            return;
        } else {
            f.climbed = false;
            if self.mario.y >= f.y {
                f.lurk_wait = 0xFF;
                f.heading = Heading::Still;
                return;
            }
        }
        (f.lurks, f.lurk_wait) = (false, 0);
        self.think(f);
    }

    /// Takes any ladder up, and one down if Mario is below. On one, looks for its end.
    fn look_for_ladder(&mut self, f: &mut Fire) {
        let feet = f.y.wrapping_add(8);
        match f.heading {
            Heading::Up => {
                if feet == f.ladder_end {
                    f.heading = Heading::Still;
                    f.climbed |= f.lurks;
                }
                return;
            }
            Heading::Down => {
                if feet == f.ladder_end {
                    f.heading = Heading::Still;
                }
                return;
            }
            _ => {}
        }
        if self.kind != 4 && f.y < 0x59 {
            return;
        }
        let Some((at_top, _, other_end)) = self.level.ladder_end(f.x, feet) else { return };
        f.ladder_end = other_end;
        if !at_top {
            f.heading = Heading::Up;
        } else if f.y < self.mario.y {
            f.heading = Heading::Down;
        }
    }

    fn leap_from_oil(&mut self, f: &mut Fire) {
        if f.path == 0 {
            f.body.x = 0x26;
        }
        f.body.x = f.body.x.wrapping_add(1);
        follow_path(f, &self.data.fire_leaves_oil);
    }

    fn leap_from_pie_oil(&mut self, f: &mut Fire) {
        if f.path == 0 {
            // Away from Mario.
            (f.heading, f.body.x) = if self.mario.x & 0x80 != 0 { (Heading::Right, 0x7E) } else { (Heading::Left, 0x80) };
        }
        f.body.x = f.body.x.wrapping_add(if f.heading == Heading::Right { 1 } else { 0xFF });
        follow_path(f, &self.data.fire_leaves_pie_oil);
    }

    /// On the rivet level they appear on the side where Mario is not.
    fn come_from_corner(&mut self, f: &mut Fire) {
        if self.kind == 3 {
            return;
        }
        let side = usize::from(self.mario.x & 0x80 != 0);
        let (x, y) = self.data.fire_corners[side][usize::from(self.spin >> 1 & 3)];
        (f.body.x, f.x, f.body.y, f.y) = (x, x, y, y);
        (f.heading, f.leaving, f.lurk_wait) = (Heading::Still, false, 0);
    }
}

fn follow_path(f: &mut Fire, path: &[u8]) {
    if let Some(y) = path.get(f.path) {
        f.body.y = *y;
        f.path += 1;
        return;
    }
    (f.bob, f.leaving, f.heading, f.lurk_wait, f.path) = (0, false, Heading::Still, 0, 0);
    (f.x, f.y) = (f.body.x, f.body.y);
}

fn climb(f: &mut Fire) {
    flicker(f);
    if f.heading == Heading::Down {
        f.y = f.y.wrapping_add(1);
    } else if f.climb_wait != 0 {
        f.climb_wait -= 1;
    } else {
        f.climb_wait = 2;
        f.y = f.y.wrapping_sub(1);
    }
}

fn flicker(f: &mut Fire) {
    if f.flicker != 0 {
        f.flicker -= 1;
        return;
    }
    f.flicker = 2;
    f.body.look = f.body.look.wrapping_add(1);
    if f.body.look & 15 == 15 {
        f.body.look ^= 2;
    }
}
