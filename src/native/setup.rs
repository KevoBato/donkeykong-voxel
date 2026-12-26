//! What is where when a level starts.
use super::data::{BROKEN_LADDER, LADDER};
use super::*;

impl World {
    pub(super) fn set_up(&mut self) {
        self.mario = Mario::default();
        self.sprites = [Sprite::default(); SPRITES];
        let bonus = self.turn.level.wrapping_mul(10).wrapping_add(40).min(80);
        let mut l = Level {
            rivets_left: 8,
            rivets: [true; 8],
            rivet_near: true,
            bonus_start: bonus,
            bonus,
            bonus_for_blue: bonus,
            bonus_ticks: (220 - 2 * bonus).max(40),
            bonus_wait: (220 - 2 * bonus).max(40),
            kong_wait: 1,
            lift_wait: 0x34,
            flame_wait: 4,
            flare: 16,
            ..Level::default()
        };
        for (belt, (wait, way)) in l.belts.iter_mut().zip([(0x80, 1), (0xC0, 0xFF), (0xFF, 0xFF)]) {
            *belt = Belt { wait, way, push: 0 };
        }
        for (s, (_, wait, x, y, step_wait)) in l.sliding.iter_mut().zip(self.data.ladders) {
            *s = SlidingLadder { state: 0, wait, x, y, step_wait };
        }
        let kind = usize::from(self.kind.clamp(1, 4)) - 1;
        for s in &self.data.levels[kind] {
            let ladder = Ladder { x: s.from.0, top: s.from.1, bottom: s.to.1 };
            match s.kind {
                LADDER => l.ladders.push(ladder),
                BROKEN_LADDER => l.broken_ladders.push(ladder),
                _ => {}
            }
        }
        let (d, show) = (&self.data.setup, &mut self.sprites);
        if self.kind != 4 {
            for (i, s) in show[slot::HELP..][..3].iter_mut().enumerate() {
                *s = Sprite { x: 0x4F + 16 * i as u8, look: 0x3A, colour: 0x0F, y: 0x18 };
            }
        }
        l.fires.iter_mut().for_each(|f| f.body.dress(d.fires[usize::from(self.kind == 4)]));
        if self.kind < 3 {
            let (x, y, look) = d.oil[kind];
            (l.oil.here, l.oil.x, l.oil.y) = (true, x, y);
            l.oil.dress(look);
            show[slot::OIL] = l.oil.sprite();
            show[slot::OIL_CAN] = d.oil_can[kind];
        }
        if self.kind != 3 {
            let places = d.hammers[[0, 1, 0, 2][kind]];
            for (i, (h, (x, y))) in l.hammers.iter_mut().zip(places).enumerate() {
                (h.body.here, h.body.x, h.body.y) = (true, x, y);
                h.body.dress(d.hammer);
                show[slot::HAMMERS + i] = h.body.sprite();
            }
        }
        if self.kind != 1 {
            show[slot::PRIZES..][..3].copy_from_slice(&d.prizes[kind - 1]);
        }
        match self.kind {
            1 => {
                show[slot::STACK..][..4].copy_from_slice(&d.stack);
                l.barrels.iter_mut().for_each(|b| b.body.dress(d.barrel));
            }
            2 => {
                for (i, p) in l.pies.iter_mut().enumerate() {
                    p.dress(d.pie);
                    show[slot::PIES + i] = p.sprite();
                }
                show[slot::LADDERS..][..2].copy_from_slice(&d.ladders);
                show[slot::ROLLERS..][..6].copy_from_slice(&d.rollers);
                l.flame = 1;
            }
            3 => {
                for (i, (lift, (x, y))) in l.lifts.iter_mut().zip(d.lifts).enumerate() {
                    (lift.body.here, lift.body.x, lift.body.y) = (true, x, y);
                    lift.way = if i < 3 { 8 } else { 0 };
                    lift.body.dress(d.lift);
                    show[slot::LIFTS + i] = lift.body.sprite();
                }
                for (fire, (x, y)) in l.fires.iter_mut().zip([(0x58, 0x80), (0xEB, 0x60)]) {
                    (fire.body.here, fire.body.x, fire.x, fire.body.y, fire.y) = (true, x, x, y, y);
                }
                show[slot::LIFT_ENDS..][..4].copy_from_slice(&d.lift_ends);
            }
            _ => {
                for (i, (gap, (x, y))) in l.gaps.iter_mut().zip(d.gaps).enumerate() {
                    (gap.here, gap.x, gap.y) = (true, x, y);
                    gap.dress(d.gap);
                    show[slot::GAPS + i] = gap.sprite();
                }
            }
        }
        if matches!(self.kind, 2 | 3) {
            for (i, s) in l.springs.iter_mut().enumerate() {
                s.body.dress(d.spring);
                show[slot::BARRELS + i] = s.body.sprite();
            }
        }
        self.level = l;
    }
}
