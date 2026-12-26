//! Steering from Mario's own eyes: ahead is the way he faces, and a push to
//! the side takes the ladder there.
use crate::game::{DOWN, JUMP, LEFT, RIGHT, UP};

/// What is around Mario. Places are how far away in pixels, right being more.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    /// 1 when he faces right, -1 left.
    pub facing: f32,
    pub climbing: bool,
    /// The nearest ladders up and down.
    pub up: Option<f32>,
    pub down: Option<f32>,
}

/// How near a ladder's middle the arcade lets him take it.
const GRABS: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Steering {
    held: u8,
    /// The way he goes for as long as "back" is held.
    back: Option<f32>,
    /// `UP` or `DOWN` for as long as a side is held.
    climb: Option<u8>,
}

impl Steering {
    /// Turns directions as seen by Mario into the cabinet's.
    pub fn map(&mut self, held: u8, sight: &Sight) -> u8 {
        let fresh = held & !self.held;
        self.held = held;
        let rest = held & !(UP | DOWN | LEFT | RIGHT);
        // One turn for a push, however long it is held.
        if fresh & DOWN != 0 && !sight.climbing {
            self.back = Some(-sight.facing);
        }
        if held & DOWN == 0 {
            self.back = None;
        }
        // The ladders are on his left when he faces right.
        let wall = if sight.facing > 0.0 { LEFT } else { RIGHT };
        if held & (LEFT | RIGHT) == 0 {
            self.climb = None;
        } else if self.climb.is_none() && !sight.climbing {
            let (up, down) = (sight.up.map(|_| UP), sight.down.map(|_| DOWN));
            self.climb = if held & wall != 0 { up.or(down) } else { down.or(up) };
        }
        let walk = |way: f32| if way > 0.0 { RIGHT } else { LEFT };
        if sight.climbing {
            let way = if held & UP != 0 { UP } else if held & DOWN != 0 { DOWN } else { self.climb.unwrap_or(0) };
            return rest | way;
        }
        if held & JUMP != 0 && fresh & JUMP != 0 {
            self.climb = None;
        }
        if let Some(way) = self.climb {
            match if way == UP { sight.up } else { sight.down } {
                // Step in front of it first.
                Some(off) if off.abs() > GRABS - 1.0 => return rest | walk(off),
                Some(_) => return rest | way,
                None => {}
            }
        }
        if let Some(way) = self.back {
            return rest | walk(way);
        }
        rest | if held & UP != 0 { walk(sight.facing) } else { 0 }
    }

    /// Which side he looks to, from -1 for left to 1.
    pub fn glance(&self) -> f32 {
        f32::from(u8::from(self.held & RIGHT != 0)) - f32::from(u8::from(self.held & LEFT != 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHTWARD: Sight = Sight { facing: 1.0, climbing: false, up: None, down: None };

    #[test]
    fn ahead_is_the_way_he_faces() {
        let mut s = Steering::default();
        assert_eq!(s.map(UP, &RIGHTWARD), RIGHT);
        assert_eq!(s.map(UP | JUMP, &Sight { facing: -1.0, ..RIGHTWARD }), LEFT | JUMP);
        assert_eq!(s.map(0, &RIGHTWARD), 0);
    }

    #[test]
    fn back_turns_him_once_and_walks_on() {
        let mut s = Steering::default();
        assert_eq!(s.map(DOWN, &RIGHTWARD), LEFT);
        // Now he faces left, and keeps going.
        for _ in 0..100 {
            assert_eq!(s.map(DOWN, &Sight { facing: -1.0, ..RIGHTWARD }), LEFT);
        }
        s.map(0, &Sight { facing: -1.0, ..RIGHTWARD });
        assert_eq!(s.map(DOWN, &Sight { facing: -1.0, ..RIGHTWARD }), RIGHT);
    }

    #[test]
    fn a_push_to_the_side_steps_to_the_ladder_and_climbs_it_once() {
        let mut s = Steering::default();
        let at = |off: f32| Sight { up: Some(off), ..RIGHTWARD };
        assert_eq!(s.map(LEFT, &at(7.0)), RIGHT);
        assert_eq!(s.map(LEFT, &at(1.0)), UP);
        assert_eq!(s.map(LEFT, &Sight { climbing: true, ..RIGHTWARD }), UP);
        // At the top the same ladder leads down; he stays there.
        assert_eq!(s.map(LEFT, &Sight { down: Some(0.0), ..RIGHTWARD }), 0);
        s.map(0, &RIGHTWARD);
        assert_eq!(s.map(LEFT, &Sight { down: Some(0.0), ..RIGHTWARD }), DOWN);
    }

    #[test]
    fn with_ladders_both_ways_the_side_chooses() {
        let both = Sight { up: Some(0.0), down: Some(0.0), ..RIGHTWARD };
        assert_eq!(Steering::default().map(LEFT, &both), UP);
        assert_eq!(Steering::default().map(RIGHT, &both), DOWN);
        let left = Sight { facing: -1.0, ..both };
        assert_eq!(Steering::default().map(RIGHT, &left), UP);
    }

    #[test]
    fn on_a_ladder_ahead_is_up() {
        let on = Sight { climbing: true, ..RIGHTWARD };
        let mut s = Steering::default();
        assert_eq!((s.map(UP, &on), s.map(DOWN, &on), s.map(0, &on)), (UP, DOWN, 0));
        // Held at the bottom, "down" must not turn him round.
        s.map(DOWN, &on);
        assert_eq!(s.map(DOWN, &RIGHTWARD), 0);
    }
}
