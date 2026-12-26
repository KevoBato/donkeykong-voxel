//! Mario: walking, climbing, jumping, landing, the hammer and what he wins.
use super::flow::next_picture;
use super::*;

const MIRROR: u8 = 0x80;
const CLIMBING: u8 = 6;
const LEAPING: u8 = 14;
const LANDED: u8 = 15;

/// What came of looking for ground under him in the air.
enum Landing {
    No,
    Side,
    Ground,
}

/// How far below the top of its row this tile's surface is, if it is one to
/// stand on, less one row.
fn surface(tile: u8) -> Option<i8> {
    if tile < 0xB0 || tile & 15 >= 8 || tile == 0xC0 {
        return None;
    }
    let slope = (tile & 15) as i8;
    Some(match tile >> 4 {
        0xB => -1,
        0xC | 0xE => slope - 9,
        _ => slope - 1,
    })
}

/// Whether there is something here that can be stood on.
pub(super) fn is_ground(tile: u8) -> bool {
    tile >= 0xB0 && tile & 15 < 8
}

impl World {
    pub(super) fn tile(&self, x: u8, y: u8) -> u8 {
        self.tiles[tile_at(x, y)]
    }

    /// Where something at this height has sunk into the ground, if it has.
    pub(super) fn ground_above(&self, x: u8, y: u8) -> Option<u8> {
        let top = (y & 0xF8).wrapping_add_signed(surface(self.tile(x, y))?);
        (top < y).then_some(top)
    }

    /// A tick of playing. It stops early while a thing is being smashed, and
    /// when the level is won or lost.
    pub(super) fn play(&mut self) {
        self.awards();
        if self.level.smashing {
            self.smash();
            return;
        }
        self.move_mario();
        self.barrels();
        self.throw_barrel();
        self.choose_barrel();
        self.fires();
        self.springs();
        self.pies();
        self.send_dangers();
        self.swing_hammer();
        self.sliding_ladders();
        self.pull_rivets();
        self.edge_of_ground();
        self.slip();
        self.lifts();
        self.belts();
        self.take_prize();
        self.kong();
        self.touch_dangers();
        self.hammer_hits();
        if self.at_the_top() || self.out_of_time() {
            return;
        }
        self.bonus_runs();
        if !self.mario.alive {
            self.quiet();
            self.effect(STOMP);
            self.go_on(0x40);
        }
    }

    pub(super) fn on_levels(&self, kinds: &[u8]) -> bool {
        kinds.contains(&self.kind)
    }

    pub(super) fn show_mario(&mut self) {
        let m = &self.mario;
        self.sprites[slot::MARIO] = Sprite { x: m.x, look: m.look, colour: m.colour, y: m.y };
    }

    /// Whether the edge of the screen, or Kong's place, stops him on the left
    /// and on the right.
    pub(super) fn walls(&self) -> (bool, bool) {
        let m = &self.mario;
        if m.x < 0x16 {
            (true, false)
        } else if m.x >= 0xEA {
            (false, true)
        } else {
            (self.kind & 1 != 0 && m.y < 0x58 && m.x < 0x6C, false)
        }
    }

    fn move_mario(&mut self) {
        let m = &mut self.mario;
        if m.in_air {
            self.fly();
            return;
        }
        if m.crouch != 0 {
            m.crouch -= 1;
            if m.crouch == 0 {
                m.hammer = m.grabbed;
                m.look &= MIRROR;
                m.stride = 0;
                self.show_mario();
            }
            return;
        }
        if !m.hammer && !m.on_ladder && self.held & JUMPED != 0 {
            self.jump();
            return;
        }
        if m.hammer || !m.on_ladder {
            let (left, right) = self.walls();
            if !right && self.held & RIGHT != 0 {
                return self.walk(1);
            }
            if !left && self.held & LEFT != 0 {
                return self.walk(-1);
            }
            if self.mario.hammer || !self.find_ladder() {
                return;
            }
        }
        self.climb_ladder();
    }

    /// Looks for a ladder here. False if there is none to go on.
    fn find_ladder(&mut self) -> bool {
        let (x, y) = ((self.mario.x | 3) & !4, self.mario.y.wrapping_add(8));
        let Some((at_top, broken, other_end)) = self.level.ladder_end(x, y) else { return false };
        let m = &mut self.mario;
        m.look = m.look & MIRROR | CLIMBING;
        m.ladder_is_broken = broken;
        if at_top {
            if broken {
                return false;
            }
            m.ladder = (y, other_end);
        } else {
            m.ladder = (other_end, y);
            if self.held & UP != 0 {
                self.climb_up();
            }
            return false;
        }
        true
    }

    fn climb_ladder(&mut self) {
        if self.held & DOWN != 0 {
            if self.mario.pause != 0 {
                self.mario.pause -= 1;
            } else {
                self.mario.pause = 3;
                self.climb_by(2);
            }
        } else if self.mario.on_ladder && self.held & UP != 0 {
            self.climb_up();
        }
    }

    fn climb_up(&mut self) {
        let m = &mut self.mario;
        if m.pause == 0 {
            m.pause = 4;
            self.climb_by(-2);
            return;
        }
        if m.ladder_is_broken {
            m.ladder_stuck = true;
            if m.ladder.1.wrapping_sub(0x13) >= m.y {
                return;
            }
        }
        m.pause -= 1;
    }

    fn climb_by(&mut self, by: i8) {
        let m = &mut self.mario;
        m.y = m.y.wrapping_add_signed(by);
        m.half_step ^= true;
        if m.half_step {
            m.x = (m.x | 3) & !4;
            m.quiet_step ^= true;
            m.on_ladder = true;
            if !m.quiet_step {
                self.effect(WALK);
            }
        } else {
            let feet = m.y.wrapping_add(8);
            if feet == m.ladder.1 || feet == m.ladder.0 {
                m.look = CLIMBING;
                (m.ladder_stuck, m.on_ladder) = (false, false);
            } else {
                // Near the top he climbs off it.
                let picture = match feet.wrapping_sub(m.ladder.0) {
                    8 => 5,
                    12 => 4,
                    _ => 3,
                };
                m.look = m.look & MIRROR ^ MIRROR | picture;
                m.on_ladder = true;
            }
        }
        self.show_mario();
    }

    fn walk(&mut self, by: i8) {
        let sloping = self.kind == 1;
        let m = &mut self.mario;
        if m.pause != 0 {
            m.x = m.x.wrapping_add_signed(by);
            if sloping {
                m.y = girders::follow_slope(m.x, m.y, by > 0);
            }
            m.pause -= 1;
        } else {
            m.stride = next_picture(m.stride, if by > 0 { 5 } else { 1 });
            m.look = m.stride & 3 | if by > 0 { MIRROR } else { 0 };
            m.pause = 2;
            if m.look & 1 != 0 {
                self.effect(WALK);
            }
        }
        self.show_mario();
    }

    fn jump(&mut self) {
        let across = if self.held & RIGHT != 0 { 0x80 } else if self.held & LEFT != 0 { -0x80 } else { 0 };
        let m = &mut self.mario;
        m.in_air = true;
        m.flight = Flight { across, rise: 0x148, ..Flight::default() };
        m.look = m.look & MIRROR | LEAPING;
        m.jumped_from = m.y;
        self.effect(LEAP);
    }

    fn fly(&mut self) {
        let m = &mut self.mario;
        m.was = (m.x, m.y);
        m.flight.step(&mut m.x, &mut m.y);
        let (left, right) = self.walls();
        let m = &mut self.mario;
        if left || right {
            // He bounces off.
            m.flight.across = if left { 0x80 } else { -0x80 };
            m.look = m.look & !MIRROR | if left { MIRROR } else { 0 };
            if !m.fell {
                m.flight.rise = m.flight.falling();
                m.flight.ticks = 0;
            }
            m.flight.step(&mut m.x, &mut m.y);
        }
        match self.landing() {
            Landing::Ground => {
                let m = &mut self.mario;
                m.in_air = false;
                m.alive = !m.fell;
                m.look = m.look & MIRROR | LANDED;
                m.crouch = 4;
                m.dropping = false;
                if m.prize_tune_due {
                    self.prize_tune();
                }
            }
            Landing::Side => {
                let m = &mut self.mario;
                m.dropping = true;
                (m.flight.across, m.flight.rise, m.flight.ticks) = (0, 0, 0);
            }
            Landing::No if self.mario.dropping => {
                let m = &mut self.mario;
                if m.y.wrapping_sub(15) >= m.jumped_from {
                    m.fell = true;
                    self.effect(FALL);
                }
            }
            Landing::No => match self.mario.flight.ticks {
                0x13 => self.grab_hammer(),
                0x14 => {
                    self.mario.dropping = true;
                    let leapt = self.leapt_over();
                    if leapt != 0 {
                        self.level.award.prize = Prize::Leap(leapt);
                        self.level.award.stage = 1;
                        self.mario.prize_tune_due = true;
                    }
                }
                _ => {}
            },
        }
        self.show_mario();
    }

    /// Looks for ground under Mario in the air, and puts him on it, or beside
    /// it if he came in from the side.
    fn landing(&mut self) -> Landing {
        let feet = self.mario.y.wrapping_add(7);
        if self.kind == 1 {
            return match self.landing_at(self.mario.x, feet) {
                Some((Landing::Side, top)) if feet.wrapping_sub(top) < 4 => {
                    self.mario.y = top.wrapping_sub(7);
                    Landing::Ground
                }
                Some((Landing::Ground, _)) => Landing::Ground,
                _ => Landing::No,
            };
        }
        let left = self.mario.x.wrapping_sub(3);
        for x in [left, left.wrapping_add(7)] {
            match self.landing_at(x, feet) {
                Some((Landing::Ground, _)) => return Landing::Ground,
                Some(_) => {
                    self.push_aside();
                    return Landing::Side;
                }
                None => {}
            }
        }
        self.land_on_lift()
    }

    fn landing_at(&mut self, x: u8, y: u8) -> Option<(Landing, u8)> {
        let tile = self.tile(x, y);
        let top = (y & 0xF8).wrapping_add_signed(surface(tile)?);
        if tile >> 4 != 0xB && top >= y {
            return None;
        }
        // Where his feet were a tick ago.
        let before = self.mario.was.1.wrapping_sub(self.mario.y).wrapping_add(y);
        if before > top {
            return Some((Landing::Side, top));
        }
        self.mario.y = top.wrapping_sub(7);
        Some((Landing::Ground, top))
    }

    fn push_aside(&mut self) {
        let m = &mut self.mario;
        // Going right (or straight) he stops at the left of it.
        m.x = if m.flight.across >= 0 { (m.x.wrapping_sub(8) | 7).wrapping_add(4) } else { (m.x | 7).wrapping_sub(4) };
        self.sprites[slot::MARIO].x = m.x;
    }

    fn land_on_lift(&mut self) -> Landing {
        if self.kind != 3 {
            return Landing::No;
        }
        let (x, y, was) = (self.mario.x, self.mario.y, self.mario.was.1);
        let Some(lift) = self.level.lifts.iter().find(|l| l.body.touches(x, y, 4, 8)) else { return Landing::No };
        let top = lift.body.y.wrapping_sub(4);
        if was.wrapping_add(5) < top {
            self.mario.y = top.wrapping_sub(8);
            self.level.on_lift = true;
            Landing::Ground
        } else if was.wrapping_sub(14) < top {
            self.push_aside();
            Landing::Side
        } else {
            // It came down on his head.
            self.mario.alive = false;
            Landing::No
        }
    }

    pub(super) fn prize_tune(&mut self) {
        self.mario.prize_tune_due = false;
        if self.kind != 1 {
            self.tune(13);
        }
    }

    /// The ground is gone: he starts to fall.
    fn slip(&mut self) {
        let m = &mut self.mario;
        if m.slipped {
            m.slipped = false;
            m.flight = Flight::default();
            (m.in_air, m.dropping) = (true, true);
            m.jumped_from = m.y;
        }
    }

    fn edge_of_ground(&mut self) {
        if self.mario.on_ladder || self.mario.in_air || self.level.on_lift {
            return;
        }
        let (x, y) = (self.mario.x.wrapping_sub(3), self.mario.y.wrapping_add(12));
        let place = tile_at(x, y);
        let held = is_ground(self.tiles[place]) || x & 7 != 0 && place >= 32 && is_ground(self.tiles[place - 32]);
        self.mario.slipped |= !held;
    }

    /// Everything that can kill him, or be hit with a hammer.
    fn dangers(&self) -> Vec<(Target, &Body)> {
        let l = &self.level;
        let fires = l.fires.iter().enumerate().map(|(i, f)| (Target::Fire(i), &f.body));
        let oil = (Target::Oil, &l.oil);
        match self.kind {
            1 => l.barrels.iter().enumerate().map(|(i, b)| (Target::Barrel(i), &b.body)).chain(fires).chain([oil]).collect(),
            2 => fires.chain(l.pies.iter().enumerate().map(|(i, p)| (Target::Pie(i), p))).chain([oil]).collect(),
            3 => fires.chain(l.springs.iter().enumerate().map(|(i, s)| (Target::Spring(i), &s.body))).collect(),
            _ => fires.chain(l.gaps.iter().enumerate().map(|(i, g)| (Target::Gap(i), g))).collect(),
        }
    }

    fn touch_dangers(&mut self) {
        let m = &self.mario;
        if self.dangers().iter().any(|(_, b)| b.touches(m.x, m.y, 4, 7)) {
            self.mario.alive = false;
        }
    }

    /// How many things are under him at the top of a jump: 1, 2 or, for more
    /// than two, 3. Only barrels are counted.
    fn leapt_over(&self) -> u8 {
        let m = &self.mario;
        let w = if self.held & (LEFT | RIGHT) == 0 { 5 } else { 0x13 };
        let under = |b: &Body| b.touches(m.x, m.y.wrapping_add(12), w, 8);
        let dangers = self.dangers();
        if self.kind == 1 {
            dangers.iter().filter(|(t, b)| *t != Target::Oil && under(b)).count().min(3) as u8
        } else {
            u8::from(dangers.iter().any(|(_, b)| under(b)))
        }
    }

    /// Shows points where they were won, and adds them.
    pub(super) fn awards(&mut self) {
        match self.level.award.stage {
            1 => {
                let chance = self.random;
                let a = &mut self.level.award;
                (a.left, a.stage) = (0x40, 2);
                // Which points, and the picture of them.
                let (points, look) = match a.prize {
                    Prize::Leap(1) => (1, 0x7B),
                    Prize::Leap(2) => (3, 0x7D),
                    Prize::Leap(_) => (5, 0x7F),
                    Prize::LuckySmash if chance & 1 != 0 => (5, 0x7E),
                    Prize::LuckySmash if chance & 2 != 0 => (8, 0x7F),
                    Prize::Item if self.turn.level == 2 => (5, 0x7E),
                    Prize::Item if self.turn.level != 1 => (8, 0x7F),
                    _ => (3, 0x7D),
                };
                let (x, y) = if let Prize::Leap(_) = a.prize {
                    (self.mario.x, self.mario.y.wrapping_add(0x14))
                } else {
                    let from = &mut self.sprites[a.slot];
                    (std::mem::take(&mut from.x), from.y)
                };
                let sound = a.prize == Prize::Item || self.on_levels(&[1, 3]);
                self.later(Task::AddPoints(points));
                self.sprites[slot::POINTS] = Sprite { x, look, colour: 7, y };
                if sound {
                    self.effect(PRIZE);
                }
            }
            2 => {
                self.level.award.left -= 1;
                if self.level.award.left == 0 {
                    self.sprites[slot::POINTS].x = 0;
                    self.level.award.stage = 0;
                }
            }
            _ => {}
        }
    }

    /// Pauline's hat, parasol and bag.
    fn take_prize(&mut self) {
        let m = &self.mario;
        let Some(i) = (slot::PRIZES..slot::PRIZES + 3).find(|i| self.sprites[*i].x == m.x) else { return };
        if self.sprites[i].y == m.y && self.sprites[i].look & 8 == 0 {
            self.level.award = Award { stage: 1, prize: Prize::Item, slot: i, ..self.level.award };
        }
    }

    /// The hammer's hit is shown while all else stands still.
    fn smash(&mut self) {
        let l = &mut self.level;
        match l.smash_stage {
            0 => {
                let (sprite, lucky) = match l.target {
                    Target::Barrel(i) => {
                        l.barrels[i].body.here = false;
                        (slot::BARRELS + i, l.barrels[i].blue)
                    }
                    Target::Fire(i) => {
                        l.fires[i].body.here = false;
                        (slot::FIRES + i, l.fires[i].flicker != 0)
                    }
                    Target::Gap(i) => {
                        l.gaps[i].here = false;
                        (slot::FIRES + 5 + i, false)
                    }
                    Target::Pie(i) => {
                        l.pies[i].here = false;
                        (slot::PIES + i, l.pies.get(i + 1).is_some_and(|p| p.y != 0))
                    }
                    Target::Spring(i) => {
                        l.springs[i].body.here = false;
                        (slot::BARRELS + i, false)
                    }
                    Target::Oil => {
                        l.oil.here = false;
                        (slot::BARRELS, false)
                    }
                };
                l.award.prize = if lucky { Prize::LuckySmash } else { Prize::Smash };
                let from = std::mem::take(&mut self.sprites[sprite].x);
                self.sprites[slot::SMASH] = Sprite { x: from, look: 0x60, colour: 0x0C, y: self.sprites[sprite].y };
                (l.smash_stage, l.smash_wait, l.smash_left) = (1, 6, 5);
                self.tune(6);
            }
            1 => {
                l.smash_wait -= 1;
                if l.smash_wait == 0 {
                    l.smash_wait = 6;
                    l.smash_left -= 1;
                    if l.smash_left == 0 {
                        l.smash_left = 4;
                        l.smash_stage = 2;
                    } else {
                        self.sprites[slot::SMASH].look ^= 1;
                    }
                }
            }
            _ => {
                l.smash_wait -= 1;
                if l.smash_wait == 0 {
                    l.smash_wait = 12;
                    l.smash_left -= 1;
                    if l.smash_left == 0 {
                        (l.smash_stage, l.smashing) = (0, false);
                        (l.award.stage, l.award.slot) = (1, slot::SMASH);
                    } else {
                        self.sprites[slot::SMASH].look += 1;
                    }
                }
            }
        }
    }

    fn grab_hammer(&mut self) {
        if self.kind == 3 {
            return;
        }
        let (x, y) = (self.mario.x, self.mario.y);
        let touched = self.level.hammers.iter().position(|h| h.body.touches(x, y, 4, 8));
        self.mario.grabbed = touched.is_some();
        self.sounds.effects[PRIZE] = if touched.is_some() { 0x40 } else { 0 };
        if let Some(i) = touched {
            self.level.hammers[i].taken = true;
        }
    }

    fn swing_hammer(&mut self) {
        if self.kind == 3 || !self.mario.alive {
            return;
        }
        let which = usize::from(!self.level.hammers[0].taken);
        let frame = self.frame;
        let (m, l) = (&mut self.mario, &mut self.level);
        let h = &mut l.hammers[which];
        h.offset = (0, 0xF0);
        let mirror = m.look & MIRROR;
        let (mut look, mut colour) = (0x1E | mirror, 7);
        if m.hammer {
            m.grabbed = false;
            self.sounds.background = 4;
            (h.body.w, h.body.h) = (6, 3);
            let mut holding = m.look << 1 | mirror | 8;
            if l.hammer_ticks & 8 != 0 {
                look |= 1;
                holding |= 1;
                (h.body.w, h.body.h) = (5, 6);
                h.offset = (if holding & MIRROR != 0 { 0x10 } else { 0xF0 }, 0);
            }
            let shown = &mut self.sprites[slot::MARIO].look;
            *shown = holding;
            l.hammer_ticks = l.hammer_ticks.wrapping_add(1);
            if l.hammer_ticks == 0 {
                l.hammer_rounds += 1;
            }
            if l.hammer_ticks == 0 && l.hammer_rounds == 2 {
                (l.hammer_rounds, m.hammer, h.taken, h.body.here) = (0, false, false, false);
                h.offset.0 = m.x.wrapping_neg();
                *shown = m.look;
                self.sounds.background = l.tune_before_hammer;
            } else if l.hammer_rounds != 0 && frame & 8 != 0 {
                // It blinks when it is nearly over.
                colour = 1;
            }
        } else if m.grabbed {
            (h.body.w, h.body.h) = (6, 3);
            l.tune_before_hammer = self.sounds.background;
        } else {
            return;
        }
        (h.body.x, h.body.y) = (m.x.wrapping_add(h.offset.0), m.y.wrapping_add(h.offset.1));
        self.sprites[slot::HAMMERS + which] = Sprite { x: h.body.x, look, colour, y: h.body.y };
    }

    fn hammer_hits(&mut self) {
        let Some(h) = self.level.hammers.iter().find(|h| h.taken).map(|h| h.body) else { return };
        let hit = self.dangers().iter().find(|(_, b)| b.touches(h.x, h.y, h.w, h.h)).map(|(t, _)| *t);
        if let Some(target) = hit {
            (self.level.smashing, self.level.target) = (true, target);
        }
    }

    /// Walking over a rivet takes it out.
    fn pull_rivets(&mut self) {
        if self.kind != 4 {
            return;
        }
        if matches!(self.mario.x, 0x4B | 0xB3) {
            self.level.rivet_near = true;
            return;
        }
        if !std::mem::take(&mut self.level.rivet_near) {
            return;
        }
        let y = self.mario.y.wrapping_sub(1);
        if y >= 0xD0 {
            return;
        }
        // Four floors with a rivet on each side.
        let height = y >> 5;
        let floor = usize::from(height >> 2) * 2 + usize::from(height & 1 != 0 || height == 6);
        let right = usize::from(self.mario.x & 0x80 != 0);
        let which = floor * 2 + right;
        if !std::mem::take(&mut self.level.rivets[which]) {
            return;
        }
        self.level.rivets_left -= 1;
        let place = [0x2CB, 0x12B][right] + 5 * floor;
        self.tiles[place - 1..place + 2].fill(BLANK);
        (self.level.award.stage, self.level.award.prize) = (1, Prize::Leap(1));
        self.mario.prize_tune_due = true;
        if !self.mario.in_air {
            self.prize_tune();
        }
    }

    fn at_the_top(&mut self) -> bool {
        let (x, y) = (self.mario.x, self.mario.y);
        let won = match self.kind {
            4 => self.level.rivets_left == 0,
            2 => y < 0x51,
            _ => y < 0x31,
        };
        if won {
            if self.kind != 4 {
                self.sprites[slot::MARIO].look = if self.kind == 2 && x < 0x80 { MIRROR } else { 0 };
            }
            self.step = Step::Won;
        }
        won
    }

    /// The bonus ran out. True when that ends the level.
    fn out_of_time(&mut self) -> bool {
        let l = &mut self.level;
        match l.time_up {
            1 => (l.time_up, l.time_up_wait) = (2, 0),
            2 => {
                l.time_up_wait = l.time_up_wait.wrapping_sub(1);
                if l.time_up_wait == 0 {
                    l.time_up = 3;
                }
            }
            3 if !self.mario.in_air => {
                self.go_on(0x40);
                return true;
            }
            _ => {}
        }
        false
    }

    /// On all but the girders, time takes the bonus down.
    fn bonus_runs(&mut self) {
        if self.kind == 1 {
            return;
        }
        let l = &mut self.level;
        l.bonus_wait -= 1;
        if l.bonus_wait != 0 {
            return;
        }
        (l.flame, l.spring_due) = (3, true);
        l.bonus_wait = l.bonus_ticks;
        l.bonus = l.bonus.wrapping_sub(1);
        if l.bonus == 0 {
            l.time_up = 1;
        }
        self.later(Task::CountBonus);
    }
}

impl Level {
    /// The ladder that starts or ends here: whether this is its top, whether
    /// it is broken, and where its other end is.
    pub(super) fn ladder_end(&self, x: u8, y: u8) -> Option<(bool, bool, u8)> {
        let all = self.ladders.iter().map(|l| (l, false)).chain(self.broken_ladders.iter().map(|l| (l, true)));
        all.filter(|(l, _)| l.x == x).find_map(|(l, broken)| {
            if l.top == y {
                Some((true, broken, l.bottom))
            } else {
                (l.bottom == y).then_some((false, broken, l.top))
            }
        })
    }
}
