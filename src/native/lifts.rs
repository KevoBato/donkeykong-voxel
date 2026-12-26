//! The level with lifts and springs.
use super::*;

const DOWN_WAY: u8 = 4;
const UP_WAY: u8 = 8;

impl World {
    pub(super) fn lifts(&mut self) {
        if self.kind != 3 {
            return;
        }
        if self.mario.y >= 0xF0 {
            return self.crushed();
        }
        // They are slower in the first level: every fourth tick, and not every second.
        let (carries, moves) = match (self.turn.level, self.frame & 3) {
            (1, part) => (part == 1, part == 0),
            (_, part) => (part & 1 == 0, part & 1 == 1),
        };
        if carries {
            self.ride_lift();
        } else if moves {
            self.move_lifts();
            for (lift, s) in self.level.lifts.iter().zip(&mut self.sprites[slot::LIFTS..]) {
                (s.x, s.y) = (lift.body.x, lift.body.y);
            }
        }
    }

    fn crushed(&mut self) {
        (self.mario.alive, self.level.on_lift) = (false, false);
    }

    fn ride_lift(&mut self) {
        if !self.level.on_lift || self.mario.in_air {
            return;
        }
        match self.mario.x {
            0x2C..=0x42 => {
                if self.mario.y < 0x71 {
                    return self.crushed();
                }
                self.mario.y -= 1;
            }
            0x6C..=0x82 => {
                if self.mario.y >= 0xE8 {
                    return self.crushed();
                }
                self.mario.y += 1;
            }
            _ => {
                (self.level.on_lift, self.mario.slipped) = (false, true);
                return;
            }
        }
        self.sprites[slot::MARIO].y = self.mario.y;
    }

    fn move_lifts(&mut self) {
        let l = &mut self.level;
        for lift in l.lifts.iter_mut().filter(|l| l.body.here) {
            if lift.way & UP_WAY != 0 {
                lift.body.y = lift.body.y.wrapping_sub(1);
                if lift.body.y == 0x60 {
                    (lift.body.x, lift.way) = (0x77, DOWN_WAY);
                }
            } else {
                lift.body.y = lift.body.y.wrapping_add(1);
                if lift.body.y == 0xF8 {
                    lift.body.here = false;
                }
            }
        }
        if l.lift_wait == 0 {
            let Some(lift) = l.lifts.iter_mut().find(|l| !l.body.here) else { return };
            (lift.body.here, lift.body.x, lift.body.y, lift.way) = (true, 0x37, 0xF8, UP_WAY);
            l.lift_wait = 0x34;
        }
        l.lift_wait -= 1;
    }

    /// The springs hop along the top and drop off its end.
    pub(super) fn springs(&mut self) {
        if self.kind != 3 || !self.mario.alive {
            return;
        }
        for i in 0..10 {
            let mut s = self.level.springs[i];
            if s.body.here {
                self.spring(&mut s, i);
            } else if std::mem::take(&mut self.level.spring_due) {
                let x = (self.roll() & 15).wrapping_add(0xF8);
                (s.body.here, s.body.x, s.body.y) = (true, x, 0x50);
                (s.dropping, s.path) = (false, 0);
            }
            self.level.springs[i] = s;
        }
    }

    fn spring(&mut self, s: &mut Spring, i: usize) {
        if self.frame & 15 == 0 {
            self.sprites[slot::BARRELS + i].look ^= 7;
        }
        if s.dropping {
            s.body.y = s.body.y.wrapping_add(3);
            if s.body.y >= 0xF8 {
                (s.body.x, s.body.here) = (0, false);
            }
        } else {
            s.body.x = s.body.x.wrapping_add(2);
            if let Some(y) = self.data.spring.get(s.path) {
                s.body.y = s.body.y.wrapping_add_signed(*y);
                s.path += 1;
            } else {
                s.path = 0;
                self.effect(SPRING);
                if s.body.x >= 0xB7 {
                    s.dropping = true;
                    self.sounds.effects[SPRING] = 0;
                    self.effect(FALL);
                }
            }
        }
        let shown = &mut self.sprites[slot::BARRELS + i];
        (shown.x, shown.y) = (s.body.x, s.body.y);
    }
}
