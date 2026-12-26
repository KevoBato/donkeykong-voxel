//! The first level: Kong throws barrels, and they roll, fall and take ladders.
use super::flow::next_picture;
use super::*;

/// Keeps something level with sloping girders as it goes a pixel right or
/// left: they rise or fall by one every 16.
pub(super) fn follow_slope(x: u8, y: u8, right: bool) -> u8 {
    let (at_step, by) = if right { (x & 15 == 0, 1) } else { (x & 15 == 15, 0xFF) };
    if !at_step {
        return y;
    }
    match y {
        // The lowest is flat on its left half, the highest but for its right end.
        0xF0 if x & 0x80 == 0 => y,
        0xF0 => y.wrapping_sub(by),
        0x4C if x < 0x98 => y,
        0x4C => y.wrapping_add(by),
        _ if y & 0x20 != 0 => y.wrapping_sub(by),
        _ => y.wrapping_add(by),
    }
}

impl World {
    pub(super) fn barrels(&mut self) {
        if self.kind != 1 {
            return;
        }
        for i in 0..10 {
            let mut b = self.level.barrels[i];
            if !b.body.here || b.held {
                continue;
            }
            self.barrel(&mut b);
            self.sprites[slot::BARRELS + i] = b.body.sprite();
            self.level.barrels[i] = b;
        }
    }

    fn barrel(&mut self, b: &mut Barrel) {
        if b.wild {
            self.fall_wild(b);
        } else if b.on_ladder {
            b.body.y = b.body.y.wrapping_add(1);
            if b.body.y == b.ladder_end {
                b.body.look = 0x15 + 4 * u8::from(b.blue);
                b.on_ladder = false;
                b.roll = if b.roll == Roll::Right { Roll::Left } else { Roll::Right };
            } else {
                rock(b);
            }
        } else if b.roll == Roll::Fall {
            self.fall_off(b);
        } else {
            self.roll_on(b);
        }
    }

    fn roll_on(&mut self, b: &mut Barrel) {
        let right = b.roll == Roll::Right;
        b.body.x = b.body.x.wrapping_add(if right { 1 } else { 0xFF });
        if b.body.x & 7 == 3 {
            self.take_ladder(b);
            return;
        }
        b.body.y = follow_slope(b.body.x, b.body.y.wrapping_sub(3), right).wrapping_add(3);
        turn(b, !right);
        if self.into_oil(b) {
            return;
        }
        // Off the end of the girder.
        let across = match b.body.x {
            0..=0x1B => -0x60,
            0xE4.. => 0x60,
            _ => return,
        };
        b.flight = Flight { across, rise: -0x10, ..Flight::default() };
        b.bounces = 0;
        b.roll = Roll::Fall;
    }

    /// Goes down a ladder now and then: more often when it is harder, and
    /// only if Mario is below.
    fn take_ladder(&mut self, b: &mut Barrel) {
        let feet = b.body.y.wrapping_add(5);
        let Some((true, _, bottom)) = self.level.ladder_end(b.body.x, feet) else { return };
        b.ladder_end = bottom.wrapping_sub(5);
        if self.level.oil_lit {
            let (x, y) = self.mario();
            if y.wrapping_sub(4) < feet || self.random & 3 > self.level.difficulty / 2 {
                return;
            }
            let mario_comes = match x.cmp(&b.body.x) {
                std::cmp::Ordering::Equal => true,
                std::cmp::Ordering::Greater => self.held & LEFT != 0,
                std::cmp::Ordering::Less => self.held & RIGHT != 0,
            };
            if !mario_comes && self.random & 0x18 != 0 {
                return;
            }
        }
        b.body.look = b.body.look.wrapping_add(1);
        b.on_ladder = true;
    }

    /// Over the edge and down to the next girder, where it bounces.
    fn fall_off(&mut self, b: &mut Barrel) {
        b.flight.step(&mut b.body.x, &mut b.body.y);
        if self.barrel_lands(b) {
            b.bounces = b.bounces.wrapping_add(1);
            let right = b.flight.across >> 8 == 1;
            match b.bounces {
                1 => {
                    if b.blue || b.body.y.wrapping_sub(0x16) < self.mario.y {
                        b.flight.across = if b.flight.across >> 8 == 0 { -0x100 } else { 0x100 };
                    }
                    b.flight = Flight { across: b.flight.across, rise: bounce(&b.flight), ..Flight::default() };
                }
                2 => b.flight = Flight { across: b.flight.across, rise: bounce(&b.flight), ..Flight::default() },
                _ => b.roll = if right { Roll::Right } else { Roll::Left },
            }
        } else if b.body.x.wrapping_add(8) < 16 {
            (b.body.here, b.body.x) = (false, 0);
        } else if !self.into_oil(b) {
            turn(b, b.flight.across >> 8 & 1 != 0);
        }
    }

    fn barrel_lands(&self, b: &mut Barrel) -> bool {
        let Some(top) = self.ground_above(b.body.x, b.body.y.wrapping_add(4)) else { return false };
        b.body.y = top.wrapping_sub(4);
        true
    }

    /// Thrown straight down, it bounces from girder to girder.
    fn fall_wild(&mut self, b: &mut Barrel) {
        b.flight.step(&mut b.body.x, &mut b.body.y);
        if b.body.y.wrapping_sub(0x1A) >= b.last_y {
            if self.barrel_lands(b) {
                if b.body.y >= 0xE0 {
                    b.body.look = b.body.look & !3 | 1;
                    (b.wild, b.on_ladder, b.roll) = (false, false, Roll::Fall);
                    b.flight = Flight { across: -0x100, rise: 0xB0, ..Flight::default() };
                    b.bounces = 1;
                } else {
                    let across = self.wild_way(b.body.x);
                    b.flight = Flight { across, rise: b.flight.rise, ..Flight::default() };
                    b.last_y = b.body.y;
                }
                return;
            }
            if self.into_oil(b) {
                return;
            }
        }
        if b.body.x.wrapping_add(8) < 16 {
            (b.body.here, b.body.x) = (false, 0);
        } else {
            rock(b);
        }
    }

    /// Which way it bounces: at random, or towards Mario when it is harder.
    fn wild_way(&self, x: u8) -> i16 {
        let by = |n: u8| i16::from_be_bytes([(n & 1).wrapping_sub(1), n]);
        if !self.level.oil_lit {
            return by(match self.turn.level {
                1 => 1,
                2 => 0xB1,
                _ => 0xE9,
            });
        }
        match self.level.difficulty {
            0..=2 => by(self.random),
            3 | 4 => i16::from_be_bytes([if self.mario.x < x { 0xFF } else { 1 }, self.random]),
            _ => {
                let to = self.mario.x.wrapping_sub(x);
                let side = if self.mario.x < x { 0xFC } else { 0 };
                i16::from_be_bytes([side | to >> 6, to.rotate_left(2)])
            }
        }
    }

    /// At the bottom left it goes into the oil. A blue one sets it on fire.
    fn into_oil(&mut self, b: &mut Barrel) -> bool {
        if b.body.y < 0xE8 || !(0x20..0x2A).contains(&b.body.x) {
            return false;
        }
        if b.blue {
            self.level.flame = 3;
        }
        (b.body.here, b.body.x) = (false, 0);
        self.effect(STOMP);
        self.level.oil_lit = true;
        true
    }

    /// Kong picks up a barrel, holds it and lets it go.
    pub(super) fn throw_barrel(&mut self) {
        if self.kind != 1 || !self.mario.alive {
            return;
        }
        if !self.level.throwing {
            let l = &mut self.level;
            if !l.throw_due {
                return;
            }
            let Some(i) = l.barrels.iter().position(|b| !b.body.here && !b.held) else { return };
            l.throw_barrel = i;
            l.throwing = true;
            l.bonus = l.bonus.wrapping_sub(1);
            if l.bonus == 0 {
                l.time_up = 1;
            }
            // The last ones come from the stack.
            if l.bonus < 4 {
                self.sprites[slot::STACK + usize::from(l.bonus)].x = 0;
            }
            let b = &mut l.barrels[i];
            (b.held, b.blue) = (true, l.throw_blue);
            (b.body.look, b.body.colour) = if b.blue { (0x19, 0x0C) } else { (0x15, 0x0B) };
            self.later(Task::CountBonus);
        }
        self.level.kong_wait = self.level.kong_wait.wrapping_sub(1);
        if self.level.kong_wait != 0 {
            return;
        }
        self.level.kong_wait = 0x18;
        if self.level.throw_pose != 0 {
            let pose = usize::from(self.level.throw_pose - u8::from(!self.level.throw_wild));
            self.pose(|d| &d.poses.barrel[pose]);
            self.level.throw_pose -= 1;
            if self.level.throw_pose == 0 {
                self.level.kong_wait = 1;
                if self.level.throw_wild {
                    self.level.toss = (1, 0);
                }
            }
        }
        self.toss();
    }

    fn toss(&mut self) {
        let (path, step) = self.level.toss;
        let i = self.level.throw_barrel;
        let b = &mut self.level.barrels[i];
        let shown = &mut self.sprites[slot::BARRELS + i];
        if let Some(t) = self.data.tosses[path].get(step) {
            if t.turn {
                b.body.look ^= 3;
            }
            *shown = Sprite { x: t.x, look: b.body.look, colour: b.body.colour, y: t.y };
            self.level.toss.1 += 1;
            return;
        }
        self.level.toss = (0, 0);
        b.wild = self.level.throw_wild;
        if !b.wild {
            (b.roll, b.on_ladder) = (Roll::Right, false);
        }
        (b.held, b.body.here, b.turn_wait) = (false, true, 1);
        b.flight = Flight { x_part: b.flight.x_part, y_part: b.flight.y_part, ..Flight::default() };
        (b.body.x, b.body.y) = (shown.x, shown.y);
        (self.level.throwing, self.level.throw_due) = (false, false);
        self.pose(|d| &d.poses.standing);
        self.move_kong(0, 0xFC);
    }

    /// Decides whether the next barrel comes, and which kind it is.
    pub(super) fn choose_barrel(&mut self) {
        let l = &self.level;
        if self.kind != 1 || !self.mario.alive || l.throwing || l.bonus == 0 {
            return;
        }
        let left = l.bonus;
        let first = l.bonus_start.wrapping_sub(2) < left;
        let mut skip = false;
        let wild = if first {
            // The very first is wild, and the second blue.
            left == l.bonus_start
        } else if l.throw_skip {
            false
        } else {
            let part = self.frame & 31;
            if l.difficulty != 0 && !(1..=l.difficulty).contains(&part) {
                return;
            }
            if l.bonus_start / 2 >= left && self.spin & 1 == 0 {
                return;
            }
            self.roll() & 15 == 0
        };
        if first && !wild {
            skip = true;
        }
        let l = &mut self.level;
        (l.throw_wild, l.throw_skip, l.throw_blue) = (wild, skip, false);
        l.throw_pose = if wild { 2 } else { 3 };
        l.throw_due = true;
        if l.bonus_for_blue == left {
            l.bonus_for_blue = left.wrapping_sub(8);
            l.throw_blue = l.fires.iter().any(|f| !f.body.here);
        }
    }

    /// Kong moves with his belt, and beats his chest from time to time.
    pub(super) fn kong(&mut self) {
        if self.kind == 2 {
            self.move_kong(self.level.belts[0].push, 0);
            self.level.kong_x = self.sprites[4].x.wrapping_sub(0x3B);
        }
        if !self.level.kong_beats {
            self.level.kong_beats = self.frame == 0;
        }
        if self.level.kong_beats {
            let l = &mut self.level;
            l.kong_beat = l.kong_beat.wrapping_add(1);
            let beat = l.kong_beat;
            let moved = if beat == 0x80 {
                (l.kong_beat, l.kong_beats) = (0, false);
                !l.throwing && {
                    self.pose(|d| &d.poses.standing);
                    true
                }
            } else {
                !l.throwing && beat & 31 == 0 && {
                    self.beat_chest(beat & 32 != 0);
                    self.effect(STOMP);
                    true
                }
            };
            if moved {
                match self.kind {
                    1 => self.move_kong(0, 0xFC),
                    2 => self.move_kong(self.level.kong_x, 0),
                    4 => self.move_kong(0x44, 0),
                    _ => {}
                }
            }
        }
        self.pauline();
    }

    /// Pauline calls for help while Kong beats his chest.
    fn pauline(&mut self) {
        let beat = self.level.kong_beat;
        let calls = beat & 0x40 != 0;
        if self.kind == 4 {
            // On the rivet level she looks at Mario.
            self.three(at(12, 3), BLANK);
            self.three(at(17, 3), BLANK - 3);
            let mirror = if self.mario.x < 0x80 { 0x80 } else { 0 };
            if calls {
                let (place, tile) = if mirror != 0 { (at(12, 3), 0xDF) } else { (at(17, 3), 0xEF) };
                self.three(place, tile);
            }
            for s in &mut self.sprites[..2] {
                s.look = s.look & 0x7F | mirror;
            }
        } else {
            self.three(at(15, 4), if calls { 0xEF } else { BLANK });
        }
        if calls && beat & 7 == 0 {
            self.sprites[1].look ^= 3;
        }
    }

    /// The fire on the oil flickers, and flares up when something falls in.
    pub(super) fn oil_flame(&mut self) {
        if !self.on_levels(&[1, 2]) || !self.mario.alive || self.level.smashing {
            return;
        }
        let l = &mut self.level;
        l.flame_wait = l.flame_wait.wrapping_sub(1);
        if l.flame_wait != 0 {
            return;
        }
        l.flame_wait = 4;
        if l.flame & 1 == 0 {
            return;
        }
        let flares = l.flame & 2 != 0;
        (l.oil.w, l.oil.h) = (2, if flares { 2 } else { 0 });
        self.sprites[slot::OIL].look = if flares { 0x42 } else { 0x40 } + u8::from(self.spin & 1 == 0);
        if flares {
            l.flare = l.flare.wrapping_sub(1);
            if l.flare != 0 {
                return;
            }
            // Out of the flare comes a new fire.
            (l.flame, l.fire_due) = (1, true);
        }
        l.flare = 16;
    }
}

/// A barrel bounces up again at a quarter of its speed.
fn bounce(f: &Flight) -> i16 {
    (f.falling() as u16 >> 2) as i16
}

/// Rolling along it turns, every fourth tick.
fn turn(b: &mut Barrel, left: bool) {
    b.turn_wait = b.turn_wait.wrapping_sub(1);
    if b.turn_wait != 0 {
        return;
    }
    b.turn_wait = 4;
    let now = b.body.look >> 7 << 1 | b.body.colour >> 7;
    let next = next_picture(now, if left { 7 } else { 3 });
    b.body.colour = b.body.colour & 0x7F | next << 7;
    b.body.look = b.body.look & 0x7F | next >> 1 << 7;
}

/// Seen from its end it goes between two pictures.
fn rock(b: &mut Barrel) {
    b.turn_wait = b.turn_wait.wrapping_sub(1);
    if b.turn_wait == 0 {
        b.body.look ^= 1;
        b.turn_wait = 4;
    }
}
