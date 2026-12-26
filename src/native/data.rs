//! What the game takes from the owner's ROM set: level layouts, words, poses
//! and paths. Nothing in it is run; it is only looked up.
use super::{Sprite, BLANK};

/// Ten sprites that together make Kong.
pub type Pose = [Sprite; 10];

/// Something drawn from one point to another, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub kind: u8,
    pub from: (u8, u8),
    pub to: (u8, u8),
}

pub const LADDER: u8 = 0;
pub const BROKEN_LADDER: u8 = 1;
pub const GIRDER: u8 = 2;
pub const CONVEYOR: u8 = 3;

pub struct Message {
    pub place: usize,
    pub letters: Vec<u8>,
}

/// How a thing looks, and how far from its middle it can be touched.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub look: u8,
    pub colour: u8,
    pub w: u8,
    pub h: u8,
}

/// A step of a barrel out of Kong's hands.
#[derive(Clone, Copy, Debug)]
pub struct Toss {
    pub x: u8,
    pub turn: bool,
    pub y: u8,
}

pub struct Poses {
    pub standing: Pose,
    pub climbing: Pose,
    /// Taking a barrel, holding it, and putting it down.
    pub barrel: [Pose; 4],
    pub left_arm: Pose,
    pub right_arm: Pose,
    pub upside_down: Pose,
}

pub struct Data {
    pub poses: Poses,
    pub pauline: [Sprite; 2],
    pub messages: Vec<Message>,
    /// The high scores of a machine just switched on.
    pub scores: Vec<u8>,
    /// What each kind of prize is worth: hundreds, thousands, and six more
    /// that only the broken bonus of level 22 reaches.
    pub points: Vec<u32>,
    /// The kinds of level in the order they are played.
    pub order: Vec<u8>,
    pub levels: [Vec<Shape>; 4],
    pub intro_level: Vec<Shape>,
    pub intro_first_bend: Vec<Shape>,
    pub intro_bends: [Vec<Shape>; 5],
    pub intro_jump: Vec<i8>,
    pub intro_hop: Vec<i8>,
    pub collapse: [Vec<Shape>; 4],
    pub reunion: Vec<Shape>,
    pub bonus_box: [[u8; 3]; 6],
    pub title: Vec<(usize, usize)>,
    pub heights: Vec<[u8; 3]>,
    pub rivets: [usize; 8],
    pub name_marker: Vec<(u8, u8)>,
    /// The demo's buttons, and how long each is held. The original reads past
    /// the end of its list if the demo lasts, and so does this.
    pub demo: Vec<(u8, u8)>,
    pub tosses: [Vec<Toss>; 2],
    pub spring: Vec<i8>,
    pub fire_bob: [i8; 18],
    pub fire_leaves_oil: Vec<u8>,
    pub fire_leaves_pie_oil: Vec<u8>,
    pub fire_corners: [[(u8, u8); 4]; 2],
    pub ladders: [(u8, u8, u8, u8, u8); 2],
    pub setup: Setup,
}

/// Where things are when a level starts.
pub struct Setup {
    pub stack: [Sprite; 4],
    /// The last one is for the rivet level.
    pub fires: [Look; 2],
    pub oil: [(u8, u8, Look); 2],
    pub oil_can: [Sprite; 2],
    pub hammer: Look,
    pub hammers: [[(u8, u8); 2]; 3],
    pub pie: Look,
    pub ladders: [Sprite; 2],
    pub rollers: [Sprite; 6],
    pub prizes: [[Sprite; 3]; 3],
    pub barrel: Look,
    pub spring: Look,
    pub lift: Look,
    pub lifts: [(u8, u8); 6],
    pub lift_ends: [Sprite; 4],
    pub gap: Look,
    pub gaps: [(u8, u8); 2],
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn sprites<const N: usize>(&self, at: usize) -> [Sprite; N] {
        std::array::from_fn(|i| {
            let b = &self.0[at + i * 4..];
            Sprite { x: b[0], look: b[1], colour: b[2], y: b[3] }
        })
    }
    fn look(&self, at: usize) -> Look {
        let b = &self.0[at..];
        Look { look: b[0], colour: b[1], w: b[2], h: b[3] }
    }
    fn pairs<const N: usize>(&self, at: usize) -> [(u8, u8); N] {
        std::array::from_fn(|i| (self.0[at + i * 2], self.0[at + i * 2 + 1]))
    }
    fn until(&self, at: usize, end: u8) -> &[u8] {
        let from = &self.0[at..];
        &from[..from.iter().position(|b| *b == end).unwrap_or(0)]
    }
    fn signed(&self, at: usize) -> Vec<i8> {
        self.until(at, 0x7F).iter().map(|b| *b as i8).collect()
    }
    fn shapes(&self, at: usize) -> Vec<Shape> {
        let lines = self.0[at..].chunks(5).take_while(|c| c[0] != 0xAA);
        lines.map(|c| Shape { kind: c[0], from: (c[1], c[2]), to: (c[3], c[4]) }).collect()
    }
    /// A place on the screen.
    fn place(&self, at: usize) -> usize {
        usize::from(u16::from_le_bytes([self.0[at], self.0[at + 1]])) & 0x3FF
    }
    fn message(&self, at: usize) -> Message {
        Message { place: self.place(at), letters: self.until(at + 2, 0x3F).to_vec() }
    }
    fn tosses(&self, at: usize) -> Vec<Toss> {
        self.until(at, 0x7F).chunks(2).map(|c| Toss { x: c[0] & 0x7F, turn: c[0] & 0x80 != 0, y: c[1] }).collect()
    }
}

impl Data {
    pub fn new(rom: &[u8]) -> Self {
        let r = Reader(rom);
        let word = |at: usize| usize::from(u16::from_le_bytes([rom[at], rom[at + 1]]));
        let setup = Setup {
            stack: r.sprites(0x3DDC),
            fires: [0x3DEC, 0x3DF0].map(|a| r.look(a)),
            oil: [0x3DF4, 0x3DFA].map(|a| (rom[a], rom[a + 3], Look { look: rom[a + 1], colour: rom[a + 2], w: rom[a + 4], h: rom[a + 5] })),
            oil_can: r.sprites(0x3E00),
            hammer: r.look(0x3E08),
            hammers: [0x3E0C, 0x3E10, 0x3E14].map(|a| r.pairs(a)),
            pie: r.look(0x3E18),
            ladders: r.sprites(0x3E1C),
            rollers: r.sprites(0x3E24),
            prizes: [0x3E3C, 0x3E48, 0x3E54].map(|a| r.sprites(a)),
            barrel: r.look(0x101B),
            spring: r.look(0x11A2),
            lift: r.look(0x3E60),
            lifts: r.pairs(0x3E64),
            lift_ends: r.sprites(0x1121),
            gap: r.look(0x117E),
            gaps: r.pairs(0x1182),
        };
        // The last five lines are the high scores, which change.
        let messages = (0..32).map(|i| word(0x364B + i * 2)).map(|a| if a < 0x4000 { r.message(a) } else { Message { place: 0, letters: vec![BLANK; 0] } });
        let mut title = Vec::new();
        let mut at = 0x3D08;
        while rom[at] != 0 {
            title.push((r.place(at + 1), usize::from(rom[at])));
            at += 3;
        }
        Self {
            poses: Poses {
                standing: r.sprites(0x385C),
                climbing: r.sprites(0x388C),
                barrel: [0, 1, 2, 3].map(|i| r.sprites(0x3932 + 40 * i)),
                left_arm: r.sprites(0x39CF),
                right_arm: r.sprites(0x39F7),
                upside_down: r.sprites(0x3A1F),
            },
            pauline: r.sprites(0x3884),
            messages: messages.collect(),
            scores: rom[0x3565..0x3565 + 0xAA].to_vec(),
            points: rom[0x3529..0x3529 + 26 * 3].chunks(3).map(|c| super::from_digits([c[0], c[1], c[2]])).collect(),
            order: r.until(0x3A65, 0x7F).to_vec(),
            levels: [0x3AE4, 0x3B5D, 0x3BE5, 0x3C8B].map(|a| r.shapes(a)),
            intro_level: r.shapes(0x380D),
            intro_first_bend: r.shapes(0x392C),
            intro_bends: [0, 1, 2, 3, 4].map(|i| r.shapes(0x38DC + i * 16)),
            intro_jump: r.signed(0x38B4),
            intro_hop: r.signed(0x38CB),
            collapse: [0x3A47, 0x3A4D, 0x3A53, 0x3A59].map(|a| r.shapes(a)),
            reunion: r.shapes(0x3A5F),
            bonus_box: std::array::from_fn(|i| std::array::from_fn(|k| rom[0x384A + i * 3 + k])),
            title,
            heights: (0..6).map(|i| std::array::from_fn(|k| rom[0x3CF0 + i * 4 + k])).collect(),
            rivets: std::array::from_fn(|i| r.place(0x0D17 + i * 2)),
            name_marker: r.pairs::<30>(0x360F).to_vec(),
            demo: r.pairs::<24>(0x21D1).to_vec(),
            tosses: [r.tosses(0x39C3), r.tosses(0x39CC)],
            spring: r.signed(0x39AA),
            fire_bob: std::array::from_fn(|i| rom[0x3A7A + i] as i8),
            fire_leaves_oil: r.until(0x3A8C, 0xAA).to_vec(),
            fire_leaves_pie_oil: r.until(0x3AAC, 0xAA).to_vec(),
            fire_corners: [r.pairs(0x3AC4), r.pairs(0x3AD4)],
            ladders: [0x3D9C, 0x3DA4].map(|a| (rom[a], rom[a + 1], rom[a + 2], rom[a + 3], rom[a + 4])),
            setup,
        }
    }
}
