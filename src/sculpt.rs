//! The people, the ape and what they throw, built from rounded solids in the
//! colours the arcade gives them.
//!
//! Everyone faces the viewer (z) and stands on y = 0, with up being minus.
use std::f32::consts::{PI, TAU};

use crate::voxel::{Block, Ink, P};

const WHITE: Ink = Ink(0xF4_F4_F4, 0.0);
const DARK: Ink = Ink(0x18_10_14, 0.0);
const METAL: Ink = Ink(0x9A_A6_B8, 0.0);

/// Steps in a whole stride.
pub const STRIDE: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Legs {
    Stand,
    Walk(u8),
    Jump,
    Climb(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arms {
    Swing,
    /// Holding a hammer over his head, or down in front.
    Up,
    Front,
    Climb(bool),
    /// Thrown out to the sides.
    Out,
}

/// Mario; `colours` are his red, blue and skin.
pub fn mario(legs: Legs, arms: Arms, [red, blue, skin]: [u32; 3]) -> Vec<f32> {
    let [red, blue, skin] = [red, blue, skin].map(Ink::of);
    let hair = Ink(0x5A_30_18, 0.0);
    let boot = Ink(0x7A_42_1C, 0.0);
    let mut b = Block::new([-9.0, -20.0, -7.0], [9.0, 1.0, 9.0], 3);
    // Each leg's swing, forward being more, and how high its foot is.
    let phase = match legs {
        Legs::Walk(n) => f32::from(n) / f32::from(STRIDE) * TAU,
        _ => 0.0,
    };
    for (side, turn) in [(1.0, 0.0), (-1.0, PI)] {
        let (forward, up) = match legs {
            Legs::Stand => (0.2, 0.0),
            Legs::Walk(_) => ((phase + turn).sin() * 3.4, (phase + turn).cos().max(0.0) * 1.7),
            Legs::Jump => (if side > 0.0 { 3.2 } else { -3.0 }, if side > 0.0 { 2.6 } else { 1.2 }),
            Legs::Climb(right) => (1.0, if right == (side > 0.0) { 3.0 } else { 0.0 }),
        };
        let foot = [side * 1.75, -1.1 - up, forward];
        let knee = [side * 1.8, -2.9 - up * 0.6, forward * 0.5 + 0.7];
        b.chain(&[([side * 1.45, -5.0, 0.0], 1.75), (knee, 1.5), (foot, 1.25)], red);
        b.ball([foot[0], foot[1] + 0.1, foot[2] + 0.7], [1.45, 1.05, 2.25], boot);
        b.fill([foot[0] - 1.6, foot[1] + 0.6, foot[2] - 1.8], [foot[0] + 1.6, foot[1] + 1.1, foot[2] + 3.1], DARK, |p| {
            ((p[0] - foot[0]) / 1.5).powi(2) + ((p[2] - foot[2] - 0.7) / 2.3).powi(2) <= 1.0
        });
    }
    // Shirt, and the overalls over it.
    b.ball([0.0, -7.6, 0.0], [3.0, 2.7, 2.4], blue);
    b.ball([0.0, -5.9, 0.0], [3.15, 2.3, 2.6], red);
    b.paired = true;
    b.limb([1.35, -9.2, 1.4], [1.5, -6.0, 2.5], (0.6, 0.6), red);
    b.limb([1.35, -9.2, -1.4], [1.0, -6.0, -2.4], (0.6, 0.6), red);
    b.ball([1.45, -7.3, 2.55], [0.55, 0.55, 0.5], Ink(0xFF_D8_40, 0.2));
    b.slab([0.0, -7.6, 1.6], [1.3, -5.5, 2.75], red);
    b.paired = false;
    // Arms. A swinging one goes against its leg.
    for (side, turn) in [(1.0, PI), (-1.0, 0.0)] {
        let shoulder = [side * 2.7, -8.8, 0.0];
        let (elbow, hand): (P, P) = match arms {
            Arms::Swing => {
                let s = if legs == Legs::Stand { 0.1 } else { (phase + turn).sin() };
                ([side * 3.8, -7.0, -0.4 + s * 1.2], [side * 3.7, -5.6, 0.7 + s * 2.6])
            }
            Arms::Up => ([side * 3.6, -11.2, 0.8], [side * 1.4, -14.2, 3.4]),
            Arms::Front => ([side * 3.4, -7.8, 1.8], [side * 0.9, -7.4, 4.6]),
            Arms::Climb(right) => {
                let y = if right == (side > 0.0) { -13.0 } else { -9.6 };
                ([side * 3.9, (y - 8.8) / 2.0 + 0.8, 1.4], [side * 2.8, y, 3.4])
            }
            Arms::Out => ([side * 4.6, -9.8, 0.2], [side * 6.6, -11.2, 0.6]),
        };
        b.chain(&[(shoulder, 1.25), (elbow, 1.1), (hand, 0.95)], blue);
        b.ball(hand, [1.25; 3], WHITE);
    }
    // The head.
    b.ball([0.0, -12.2, 0.2], [3.0, 2.75, 2.8], skin);
    b.ball([0.0, -12.3, -1.0], [3.0, 2.4, 2.2], hair);
    b.paired = true;
    b.slab([2.4, -12.8, -0.4], [2.95, -10.8, 0.9], hair);
    b.ball([3.0, -11.9, -0.1], [0.6, 0.95, 0.75], skin.shade(0.92));
    b.ball([1.05, -12.75, 2.55], [0.75, 1.0, 0.55], WHITE);
    b.ball([0.95, -12.65, 2.95], [0.42, 0.75, 0.4], Ink(0x20_38_A8, 0.0));
    b.limb([0.4, -10.95, 3.0], [2.0, -10.75, 2.2], (0.62, 0.35), hair);
    b.paired = false;
    b.ball([0.0, -11.8, 3.3], [0.95, 0.85, 0.95], skin.shade(1.12));
    // The cap, its peak and badge.
    b.fill([-3.4, -16.4, -3.2], [3.4, -13.3, 3.4], red, |p| {
        (p[0] / 3.25).powi(2) + ((p[1] + 13.5) / 2.6).powi(2) + ((p[2] - 0.1) / 3.1).powi(2) <= 1.0
    });
    b.fill([-3.0, -14.1, 1.0], [3.0, -13.3, 5.2], red.shade(0.86), |p| {
        (p[0] / 2.9).powi(2) + ((p[2] - 1.6) / 3.3).powi(2) <= 1.0
    });
    b.ball([0.0, -14.9, 2.75], [0.9, 0.85, 0.5], WHITE);
    b.mesh()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ape {
    Stand,
    /// Showing his teeth.
    Grin,
    /// With a barrel in both hands.
    Hold,
    /// One arm up (his left, on the viewer's right, if true), stamping.
    Stamp(bool),
    /// On all fours, reaching ahead.
    Reach,
    /// One arm over his head.
    Climb(bool),
}

/// Donkey Kong; `fur` is his dark, light and skin colour, `face` his face's.
pub fn kong(pose: Ape, [dark, light, skin]: [u32; 3]) -> Vec<f32> {
    let [fur, light, skin] = [dark, light, skin].map(Ink::of);
    // The arcade's few colours had no brown.
    let fur = Ink((fur.0 & 0xFEFEFE) / 2 + 0x32_1A_0A, 0.0);
    let mut b = Block::new([-25.0, -43.0, -22.0], [25.0, 1.0, 26.0], 2);
    let feet = |b: &mut Block, at: P, side: f32| {
        b.ball(at, [3.9, 1.7, 5.0], skin);
        for toe in 0..4 {
            b.ball([at[0] + (toe as f32 - 1.5) * 1.7 + side * 0.4, at[1] + 0.4, at[2] + 4.4], [0.95, 1.1, 1.4], skin.shade(1.1));
        }
    };
    if pose == Ape::Reach {
        // Rump, back and chest.
        b.ball([0.0, -11.5, -9.5], [8.5, 8.0, 8.0], fur);
        b.chain(&[([0.0, -13.0, -8.0], 8.0), ([0.0, -19.5, 2.0], 9.0)], fur);
        b.ball([0.0, -20.0, 3.5], [10.5, 8.5, 7.5], fur);
        b.paint(|b| {
            b.ball([0.0, -9.5, -2.0], [5.5, 5.5, 9.0], light);
            b.ball([0.0, -14.0, 7.5], [6.0, 5.5, 5.0], skin);
        });
        for side in [1.0, -1.0] {
            b.chain(&[([side * 6.0, -9.5, -9.0], 5.2), ([side * 7.2, -5.0, -5.5], 4.2), ([side * 7.0, -3.3, -10.0], 3.2)], fur);
            feet(&mut b, [side * 7.2, -1.6, -8.5], side);
            let hand = [side * 5.0, -3.0, 15.5];
            b.chain(&[([side * 9.8, -19.5, 4.5], 4.8), ([side * 10.6, -11.0, 9.0], 3.9), (hand, 3.1)], fur);
            fist(&mut b, [hand[0], hand[1] + 0.6, hand[2] + 1.2], skin);
        }
        head(&mut b, [0.0, -24.5, 11.0], false, fur, light, skin);
        return b.mesh();
    }
    // Legs, short and bent.
    for side in [1.0, -1.0] {
        let lifted = matches!(pose, Ape::Stamp(right) if right != (side > 0.0));
        let climbing = matches!(pose, Ape::Climb(right) if right == (side > 0.0));
        let (x, up) = if lifted { (15.5, 3.2) } else if climbing { (9.0, 5.0) } else { (10.5, 0.0) };
        b.chain(&[([side * 5.5, -10.0, 0.0], 5.6), ([side * (x - 0.6), -7.0 - up, 1.5], 4.6), ([side * x, -3.6 - up, 0.2], 3.5)], fur);
        feet(&mut b, [side * (x + 0.6), -1.6 - up, 2.4], side);
    }
    b.ball([0.0, -11.0, 0.0], [8.8, 6.5, 6.8], fur);
    b.ball([0.0, -18.0, -0.6], [11.2, 9.0, 7.8], fur);
    b.paired = true;
    b.ball([10.6, -21.0, -0.4], [5.6, 5.2, 5.4], fur);
    // Muscles down the back.
    b.ball([4.6, -19.0, -5.4], [4.6, 6.4, 3.4], fur);
    // Chest and belly.
    b.ball([3.5, -18.4, 5.2], [3.9, 3.3, 2.9], skin);
    b.paired = false;
    b.ball([0.0, -12.6, 4.4], [6.4, 4.6, 3.6], skin);
    b.paint(|b| {
        b.slab([-0.35, -21.0, 5.0], [0.35, -9.0, 9.0], light);
        b.slab([-6.0, -15.4, 5.0], [6.0, -14.8, 9.0], light);
        for side in [1.0, -1.0] {
            b.ball([side * 4.1, -17.9, 8.0], [1.0, 1.0, 1.0], light.shade(0.8));
        }
        b.ball([0.0, -11.6, 8.0], [0.7, 0.9, 1.0], light.shade(0.7));
    });
    for side in [1.0, -1.0] {
        let (elbow, hand): (P, P) = match pose {
            Ape::Hold => ([side * 17.5, -13.5, 2.5], [side * 9.0, -6.0, 9.0]),
            Ape::Stamp(right) if right == (side > 0.0) => ([side * 18.0, -23.5, 1.5], [side * 15.5, -32.0, 3.0]),
            Ape::Climb(right) if right == (side > 0.0) => ([side * 15.0, -28.0, 3.5], [side * 10.5, -37.0, 6.0]),
            Ape::Climb(_) => ([side * 17.0, -14.5, 3.0], [side * 13.5, -13.0, 9.5]),
            _ => ([side * 18.2, -14.6, 0.5], [side * 11.6, -10.0, 5.0]),
        };
        b.chain(&[([side * 12.6, -21.0, -0.2], 4.9), (elbow, 4.1), (hand, 3.2)], fur);
        fist(&mut b, hand, skin);
    }
    head(&mut b, [0.0, -26.2, 3.0], matches!(pose, Ape::Grin | Ape::Stamp(_)), fur, light, skin);
    b.mesh()
}

fn fist(b: &mut Block, at: P, skin: Ink) {
    b.ball(at, [3.1, 2.8, 3.0], skin);
    for finger in 0..4 {
        b.ball([at[0] + (finger as f32 - 1.5) * 1.35, at[1] + 0.4, at[2] + 2.3], [0.85, 1.7, 1.1], skin.shade(1.1));
    }
}

fn head(b: &mut Block, [x, y, z]: P, grin: bool, fur: Ink, light: Ink, skin: Ink) {
    let at = |dx: f32, dy: f32, dz: f32| [x + dx, y + dy, z + dz];
    b.ball(at(0.0, -0.8, 0.0), [6.0, 5.6, 5.6], fur);
    // A crest.
    b.ball(at(0.0, -5.2, -0.6), [2.6, 1.8, 3.4], fur);
    b.ball(at(0.0, -1.4, 3.2), [4.7, 2.7, 2.9], skin);
    b.ball(at(0.0, 2.6, 3.8), [5.5, 3.5, 3.9], skin);
    for side in [1.0, -1.0] {
        b.ball(at(side * 6.0, -0.8, -0.2), [1.5, 2.0, 1.1], skin);
        b.ball(at(side * 6.3, -0.8, 0.5), [0.8, 1.2, 0.8], light);
        b.ball(at(side * 1.8, -1.6, 5.3), [1.5, 1.65, 1.0], WHITE);
        b.ball(at(side * 1.5, -1.3, 6.0), [0.7, 0.9, 0.6], DARK);
        // Brows, low in the middle.
        b.limb(at(side * 0.5, -3.0, 5.6), at(side * 3.8, -4.2, 4.6), (1.0, 0.8), fur.shade(0.8));
        b.ball(at(side * 0.95, 0.7, 7.1), [0.6, 0.5, 0.7], DARK);
    }
    b.paint(|b| {
        if grin {
            b.slab(at(-4.6, 2.2, 3.5), at(4.6, 5.0, 9.0), DARK);
            b.slab(at(-4.2, 2.6, 3.5), at(4.2, 4.6, 9.0), WHITE);
            for k in -3..=3 {
                b.slab(at(k as f32 * 1.3 - 0.2, 2.5, 3.5), at(k as f32 * 1.3 + 0.2, 4.7, 9.0), DARK);
            }
            b.slab(at(-4.2, 3.4, 3.5), at(4.2, 3.8, 9.0), DARK);
        } else {
            b.slab(at(-4.2, 3.2, 3.5), at(4.2, 3.9, 9.0), DARK);
            b.slab(at(-4.9, 3.6, 3.5), at(-3.9, 4.4, 9.0), DARK);
            b.slab(at(3.9, 3.6, 3.5), at(4.9, 4.4, 9.0), DARK);
        }
    });
}

/// Pauline: `hair` has her hair, `dress` her dress and shoes. She waves with
/// `help`.
pub fn pauline(help: bool, [hair, dress, shoes, skin]: [u32; 4]) -> Vec<f32> {
    let [hair, dress, shoes, skin] = [hair, dress, shoes, skin].map(Ink::of);
    let mut b = Block::new([-8.0, -26.0, -8.0], [8.0, 1.0, 8.0], 3);
    for side in [1.0, -1.0] {
        let forward = if help { side * 1.4 } else { side * 0.5 };
        b.limb([side * 1.2, -6.0, 0.0], [side * 1.4, -1.4, forward], (1.0, 0.75), skin);
        b.ball([side * 1.4, -0.8, forward + 0.7], [1.0, 0.8, 1.8], shoes);
        b.slab([side * 1.4 - 0.4, -0.9, forward - 0.9], [side * 1.4 + 0.4, 0.0, forward - 0.3], shoes);
    }
    // The skirt, wavy at the hem.
    let skirt = |p: P| {
        let turn = p[2].atan2(p[0]);
        let r = 2.0 + (p[1] + 12.5) * 0.46 + (turn * 7.0).sin() * 0.05 * (p[1] + 12.5);
        (p[0].powi(2) + p[2].powi(2)).sqrt() <= r
    };
    b.fill([-6.5, -12.5, -6.5], [6.5, -4.2, 6.5], dress, skirt);
    b.paint(|b| {
        b.slab([-7.0, -5.1, -7.0], [7.0, -4.0, 7.0], WHITE);
        b.slab([-4.0, -12.7, -4.0], [4.0, -11.8, 4.0], shoes);
    });
    b.ball([0.0, -14.0, 0.0], [2.5, 2.7, 1.9], dress);
    b.limb([0.0, -16.0, 0.0], [0.0, -18.0, 0.2], (0.85, 0.8), skin);
    for side in [1.0, -1.0] {
        let hand = if help { [side * 5.4, -20.5, 1.6] } else { [side * 3.6, -10.8, 2.0] };
        let elbow = if help { [side * 4.6, -16.6, 0.6] } else { [side * 3.9, -13.0, -0.2] };
        b.ball([side * 2.5, -15.2, 0.0], [1.2, 1.2, 1.2], dress);
        b.chain(&[([side * 2.7, -15.2, 0.0], 0.8), (elbow, 0.7), (hand, 0.65)], skin);
        b.ball(hand, [0.85; 3], skin);
    }
    // Long hair down her back.
    b.ball([0.0, -20.6, -0.7], [3.1, 3.0, 2.7], hair);
    b.chain(&[([0.0, -20.0, -2.0], 2.5), ([0.0, -16.5, -3.0], 2.1), ([0.0, -13.0, -3.0], 1.0)], hair);
    b.ball([0.0, -20.0, 0.7], [2.45, 2.6, 2.2], skin);
    b.fill([-3.0, -23.6, -1.0], [3.0, -21.4, 3.2], hair, |p| {
        (p[0] / 2.75).powi(2) + ((p[1] + 20.4) / 3.0).powi(2) + ((p[2] - 0.6) / 2.6).powi(2) <= 1.0
    });
    b.paint(|b| {
        for side in [1.0, -1.0] {
            b.ball([side * 0.95, -20.1, 2.7], [0.42, 0.7, 0.7], Ink(0x20_38_A8, 0.0));
        }
        b.slab([-0.7, -18.7, 2.0], [0.7, -18.2, 3.4], Ink(0xD0_20_40, 0.0));
    });
    b.mesh()
}

/// A barrel lying along z with its middle in the middle. `skull` marks the
/// ones that go for the oil.
pub fn barrel([hoop, wood, end]: [u32; 3], skull: bool) -> Vec<f32> {
    let [hoop, wood, end] = [hoop, wood, end].map(Ink::of);
    let mut b = Block::new([-6.5; 3].map(|v: f32| v), [6.5; 3], 3);
    b.each([-6.0, -6.0, -6.2], [6.0, 6.0, 6.2], |p| {
        let (r, turn) = ((p[0].powi(2) + p[1].powi(2)).sqrt(), p[1].atan2(p[0]));
        let along = p[2].abs();
        // Fatter in the middle, with raised hoops.
        let side = 5.6 - (along / 6.2).powi(2) * 0.9;
        let banded = (2.6..3.5).contains(&along) || (5.0..5.9).contains(&along);
        if r > side + if banded { 0.3 } else { 0.0 } || (along > 5.7 && r < side - 0.9) {
            return None;
        }
        if along > 5.3 && r < side - 0.8 {
            // Boards across the end, with a mark to show it roll.
            if skull {
                let eye = (p[0].abs() - 1.4).hypot(p[1] + 0.8) < 1.0;
                let teeth = (1.6..2.6).contains(&p[1]) && p[0].abs() < 1.8;
                return Some(if eye || teeth { WHITE.shining(0.4) } else { end });
            }
            let bung = (p[0] - 2.0).hypot(p[1]) < 1.0;
            let gap = (p[1].rem_euclid(2.0) - 1.0).abs() < 0.17;
            return Some(if bung { DARK } else if gap { wood.shade(0.6) } else { end });
        }
        let stave = ((turn / TAU * 12.0).rem_euclid(1.0) - 0.5).abs() > 0.42;
        Some(if banded { hoop } else if stave { wood.shade(0.62) } else { wood.shade(if turn.rem_euclid(TAU / 6.0) < TAU / 12.0 { 1.0 } else { 0.9 }) })
    });
    b.mesh()
}

/// A hammer standing on its handle: the head's middle is the middle.
pub fn hammer([head, shaft, shine]: [u32; 3]) -> Vec<f32> {
    let [head, shaft, shine] = [head, shaft, shine].map(Ink::of);
    let mut b = Block::new([-5.5, -3.5, -3.5], [5.5, 9.5, 3.5], 3);
    b.limb([0.0, 0.0, 0.0], [0.0, 9.0, 0.0], (0.65, 0.65), shaft);
    b.fill([-5.0, -3.0, -3.0], [5.0, 3.0, 3.0], head, |p| {
        p[1].hypot(p[2]) <= if p[0].abs() > 3.6 { 2.8 } else { 2.4 } && p[0].abs() <= 4.7
    });
    b.paint(|b| {
        b.slab([-3.4, -3.0, -0.7], [2.6, -1.4, 1.2], shine);
        b.slab([-3.7, -3.0, -3.0], [-3.4, 3.0, 3.0], METAL);
        b.slab([3.4, -3.0, -3.0], [3.7, 3.0, 3.0], METAL);
    });
    b.mesh()
}

/// A living flame, in the first or second of its two shapes.
pub fn fire([outer, inner, eye]: [u32; 3], second: bool, fox: bool) -> Vec<f32> {
    let [outer, inner, eye] = [outer, inner, eye].map(|c| Ink::of(c).shining(0.85));
    let mut b = Block::new([-7.0, -17.0, -7.0], [7.0, 0.5, 7.0], 3);
    b.ball([0.0, -5.2, 0.0], [5.2, 5.0, 5.0], outer);
    let lean = if second { 1.0 } else { -1.0 };
    // Tongues of flame, blown back.
    for (i, (x, z, high)) in [(0.0, -1.0, 15.5), (2.6, -1.8, 12.5), (-2.6, -1.4, 13.0), (1.4, 2.0, 10.5), (-1.6, 1.8, 10.0), (0.4, -3.8, 11.0)].into_iter().enumerate() {
        let way = if i % 2 == 0 { lean } else { -lean };
        let high = high - if fox { 2.5 } else { 0.0 } + way * 0.7;
        b.chain(&[([x, -6.0, z], 2.5), ([x * 1.2 + way * 0.9, -high * 0.72, z - 0.8], 1.4), ([x * 1.1 - way * 0.8, -high, z - 2.0], 0.3)], outer);
    }
    b.paint(|b| b.ball([0.0, -4.6, 2.4], [4.2, 4.1, 3.8], inner));
    b.paired = true;
    b.ball([1.7, -5.4, 4.6], [1.35, 1.7, 1.0], eye);
    b.ball([1.5, -5.1, 5.4], [0.65, 0.95, 0.5], DARK);
    b.paired = false;
    if fox {
        b.paired = true;
        b.chain(&[([2.4, -8.5, 1.0], 1.4), ([3.6, -12.0, 0.6], 0.4)], inner);
        b.paired = false;
        b.chain(&[([0.0, -3.0, -4.0], 1.8), ([lean, -4.5, -6.4], 0.8)], inner);
    }
    b.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::FLOATS;

    /// The lowest and highest it reaches each way.
    fn reach(m: &[f32]) -> ([f32; 3], [f32; 3]) {
        m.chunks(FLOATS).fold(([9e9; 3], [-9e9; 3]), |(a, b), c| {
            (std::array::from_fn(|i| a[i].min(c[i])), std::array::from_fn(|i| b[i].max(c[i])))
        })
    }

    #[test]
    fn everyone_stands_on_the_floor_and_is_the_right_height() {
        let c = [0xFF0000, 0x0000FF, 0xFFCC99];
        for n in 0..STRIDE {
            let (low, high) = reach(&mario(Legs::Walk(n), Arms::Swing, c));
            assert!((-0.4..0.5).contains(&high[1]), "step {n}: feet at {}", high[1]);
            assert!((-17.0..-15.0).contains(&low[1]), "step {n}: top at {}", low[1]);
        }
        for pose in [Ape::Stand, Ape::Grin, Ape::Hold, Ape::Stamp(true), Ape::Reach, Ape::Climb(false)] {
            let (low, high) = reach(&kong(pose, c));
            assert!((-0.5..0.6).contains(&high[1]), "{pose:?}: feet at {}", high[1]);
            assert!(low[1] < -30.0 && low[0] > -25.0 && high[0] < 25.0, "{pose:?}: {low:?} {high:?}");
        }
        assert!((-0.5..0.6).contains(&reach(&pauline(true, [1, 2, 3, 4])).1[1]));
    }

    #[test]
    fn a_barrel_is_round_and_centred() {
        let (low, high) = reach(&barrel([0x0000FF, 0xCC6600, 0xFFCC99], false));
        assert!((0..3).all(|i| (low[i] + high[i]).abs() < 0.01), "{low:?} {high:?}");
        assert!((high[0] - 6.0).abs() < 0.4);
    }
}
