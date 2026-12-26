//! The level: tells girders from ladders in the arcade's tiles, and builds
//! them deep enough to walk on.
use crate::game::{H, W};
use crate::voxel::{brick, face, Ink, Mesh, SIDES};

pub const COLS: usize = 28;
pub const ROWS: usize = 32;
pub const BLANK: u8 = 0x10;

/// How far girders reach toward the viewer and away.
pub const DEEP: f32 = 11.0;
/// Where ladders stand: behind the girders, so nobody walks into them.
pub const LADDER_Z: f32 = -13.7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Empty,
    /// All the way through.
    Floor,
    /// The lattice between a girder's plates, on its front and back.
    Web,
    Ladder,
    /// A thin post or cable, at the back so that nobody runs into it.
    Pole,
}

/// The tiles levels are made of; all others are letters and marks.
pub fn is_built(code: u8) -> bool {
    matches!(code, 0xB0..=0xB8 | 0xC0..=0xC7 | 0xD0..=0xD7 | 0xE0..=0xE7 | 0xF0..=0xF7 | 0xFC..=0xFE)
}

/// What each pixel of a tile is, from its colour numbers.
pub fn kinds(code: u8, pens: &[u8; 64]) -> [Kind; 64] {
    let solid = |row: usize| pens[row * 8..row * 8 + 8].iter().all(|p| *p != 0);
    std::array::from_fn(|i| match (pens[i], code) {
        (0, _) => Kind::Empty,
        // Rivets, in the colour ladders have elsewhere.
        (_, 0xB4..=0xB8) => Kind::Floor,
        (3, _) => Kind::Ladder,
        (_, 0xFC | 0xFD) => Kind::Pole,
        _ if solid(i / 8) && code != 0xFE => Kind::Floor,
        _ => Kind::Web,
    })
}

/// Slices from back to front.
const SLICES: [(f32, f32); 6] = [(-14.4, -13.0), (-DEEP, -9.6), (-9.6, -7.6), (-7.6, -2.6), (-2.6, 9.6), (9.6, DEEP)];
/// Those left out where a ladder comes up through a floor.
const HATCH: u8 = 0b1110;

fn slices(kind: Kind) -> u8 {
    match kind {
        Kind::Empty => 0,
        Kind::Ladder => 1,
        Kind::Floor => 0b11_1110,
        Kind::Web => 0b10_0010,
        Kind::Pole => 0b00_0100,
    }
}

/// Adds a `w` by `h` picture of girders and ladders, moved by `from`. `get`
/// gives what a pixel is, its colour, and whether a hatch is there.
pub fn build(out: &mut Vec<f32>, w: usize, h: usize, from: [f32; 2], get: impl Fn(usize, usize) -> (Kind, u32, bool)) {
    let cells: Vec<(u8, u32)> = (0..w * h)
        .map(|i| get(i % w, i / w))
        .map(|(k, rgb, open)| (slices(k) & if open { !HATCH } else { 0xFF }, rgb & 0xFF_FFFF))
        .collect();
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0 } else { cells[y as usize * w + x as usize].0 }
    };
    for (slice, (back, front)) in SLICES.into_iter().enumerate() {
        let bit = 1u8 << slice;
        for (side, n) in SIDES.iter().enumerate() {
            for y in 0..h {
                let open = |x: usize| {
                    let (x, y) = (x as i32, y as i32);
                    // The ladder's slice touches no other.
                    let next = match n[2] {
                        0 => at(x + n[0], y + n[1]) & bit != 0,
                        1 => slice != 0 && at(x, y) & (bit << 1) != 0,
                        _ => slice > 1 && at(x, y) & (bit >> 1) != 0,
                    };
                    at(x, y) & bit != 0 && !next
                };
                let mut x = 0;
                while x < w {
                    if !open(x) {
                        x += 1;
                        continue;
                    }
                    // Join what looks the same, a plate at a time: seams
                    // between plates show how fast one walks.
                    let (first, rgb) = (x, cells[y * w + x].1);
                    let plate = (first + from[0] as usize) / 8;
                    while x < w && open(x) && cells[y * w + x].1 == rgb && (n[0] == 0 || x == first) && (x + from[0] as usize) / 8 == plate {
                        x += 1;
                    }
                    let low = [first as f32 + from[0], y as f32 + from[1], back];
                    let high = [x as f32 + from[0], y as f32 + 1.0 + from[1], front];
                    let dim = if side == 3 && plate % 2 == 1 { 0.84 } else { 1.0 };
                    face(out, low, high, side, n.map(|v| v as f32), Ink::of(rgb), dim);
                }
            }
        }
    }
}

/// The level as it is now.
pub struct Map {
    kinds: Vec<Kind>,
    pub mesh: std::sync::Arc<Mesh>,
}

impl Map {
    /// `tiles` are the codes in rows, `tile` gives one's colour numbers and
    /// colours, for its code and place.
    pub fn new(tiles: &[u8], tile: impl Fn(u8, usize) -> ([u8; 64], [u32; 64])) -> Self {
        let mut all = vec![(Kind::Empty, 0); W * H];
        for (i, code) in tiles.iter().enumerate().filter(|t| is_built(*t.1)) {
            let (pens, rgb) = tile(*code, i);
            for (k, kind) in kinds(*code, &pens).into_iter().enumerate() {
                all[(i / COLS * 8 + k / 8) * W + i % COLS * 8 + k % 8] = (kind, rgb[k]);
            }
        }
        let mut hatches = vec![false; W * H];
        let at = |x: usize, y: usize| if y < H { all[y * W + x].0 } else { Kind::Empty };
        for (left, y) in (0..COLS).flat_map(|c| (0..H).map(move |y| (c * 8, y))) {
            // A floor's top, with a ladder just under the girder, or a gap
            // that a moving ladder fills.
            if at(left, y) != Kind::Floor || y > 0 && matches!(at(left, y - 1), Kind::Floor | Kind::Web) {
                continue;
            }
            let under = (y + 8..y + 34).map(|y| at(left, y)).find(|k| *k != Kind::Empty);
            if under == Some(Kind::Ladder) {
                for (x, y) in (left.saturating_sub(4)..(left + 12).min(W)).flat_map(|x| (y.saturating_sub(1)..(y + 9).min(H)).map(move |y| (x, y))) {
                    hatches[y * W + x] = true;
                }
            }
        }
        let mut out = Vec::new();
        build(&mut out, W, H, [0.0; 2], |x, y| (all[y * W + x].0, all[y * W + x].1, hatches[y * W + x]));
        Self { kinds: all.into_iter().map(|c| c.0).collect(), mesh: std::sync::Arc::new(Mesh::new(out)) }
    }

    pub fn at(&self, x: f32, y: f32) -> Kind {
        if x < 0.0 || y < 0.0 || x >= W as f32 || y >= H as f32 {
            return Kind::Empty;
        }
        self.kinds[y as usize * W + x as usize]
    }

    /// The floor at or just below `y`, if there is one near.
    pub fn floor(&self, x: f32, y: f32) -> Option<f32> {
        let from = (y - 3.0).floor();
        (0..48).map(|d| from + d as f32).find(|y| self.at(x, *y) == Kind::Floor)
    }

    /// The middle of the nearest ladder within `reach` of someone standing
    /// at `x`, `y`: one going up, or one going down.
    pub fn ladder(&self, x: f32, y: f32, up: bool, reach: f32) -> Option<f32> {
        // Below, the girder comes first.
        let rows = if up { [y - 3.0, y - 5.0] } else { [y + 9.5, y + 11.5] };
        (0..COLS)
            .map(|c| c as f32 * 8.0)
            .filter(|left| rows.iter().all(|y| self.at(left + 0.5, *y) == Kind::Ladder && self.at(left + 7.5, *y) == Kind::Ladder))
            .map(|left| left + 4.0)
            .filter(|middle| (middle - x).abs() <= reach)
            .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
    }
}

/// A dark city around the building site, open toward the viewer.
pub fn city() -> Mesh {
    let mut seed = 0x1981_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let mut out = Vec::new();
    let (middle, ground) = (W as f32 / 2.0, H as f32 + 60.0);
    for i in 0..46 {
        // Round the back, from one side to the other.
        let turn = (i as f32 / 45.0 - 0.5) * 3.5;
        let far = 560.0 + next() * 260.0;
        let (x, z) = (middle + turn.sin() * far, -turn.cos() * far);
        let (wide, tall) = (22.0 + next() * 26.0, 90.0 + next().powi(2) * 330.0);
        let wall = Ink(0x0C_10_20, 1.0).shade(0.45 + next() * 0.55);
        brick(&mut out, [x - wide, ground - tall, z - wide], [x + wide, ground + 900.0, z + wide], wall);
        // Lit windows on the sides that can be seen.
        let step = 11.0;
        let (across, up) = ((wide * 2.0 / step) as i32, (tall / step) as i32);
        for (a, b) in (1..across).flat_map(|a| (-30..up).map(move |b| (a, b))) {
            if next() > 0.2 {
                continue;
            }
            let ink = if next() < 0.75 { Ink(0x6A_55_2C, 1.0) } else { Ink(0x33_4A_66, 1.0) }.shade(0.5 + next() * 0.5);
            let (off, y) = (a as f32 * step - wide, ground - b as f32 * step);
            let toward = -(x - middle).signum() * (wide + 0.6);
            let half = [1.7, 2.4];
            brick(&mut out, [x + off - half[0], y - half[1], z + wide], [x + off + half[0], y + half[1], z + wide + 0.6], ink);
            brick(&mut out, [x + toward - 0.6, y - half[1], z + off - half[0]], [x + toward + 0.6, y + half[1], z + off + half[0]], ink);
        }
    }
    Mesh::new(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const F0: [&str; 8] = ["11111111", "22222222", "..111...", ".11.11..", "11...11.", "1.....11", "11111111", "22222222"];
    const C0: [&str; 8] = ["3......3", "33333333", "3......3", "3......3", "3......3", "33333333", "3......3", "3......3"];

    fn tile(rows: [&str; 8]) -> [u8; 64] {
        let all: Vec<u8> = rows.iter().flat_map(|r| r.bytes()).map(|b| if b == b'.' { 0 } else { b - b'0' }).collect();
        all.try_into().unwrap()
    }

    /// Two floors at 96 and 128, with a ladder between them at column 5.
    fn site() -> Map {
        let mut tiles = vec![BLANK; COLS * ROWS];
        for c in 0..COLS {
            tiles[12 * COLS + c] = 0xF0;
            tiles[16 * COLS + c] = 0xF0;
        }
        for r in 13..16 {
            tiles[r * COLS + 5] = 0xC0;
        }
        Map::new(&tiles, |code, _| (tile(if code == 0xF0 { F0 } else { C0 }), [0xFFFFFF; 64]))
    }

    #[test]
    fn plates_are_solid_and_the_lattice_is_not() {
        let k = kinds(0xF0, &tile(F0));
        assert_eq!((k[0], k[8], k[16], k[18], k[48]), (Kind::Floor, Kind::Floor, Kind::Empty, Kind::Web, Kind::Floor));
        assert!(kinds(0xC0, &tile(C0)).iter().all(|k| matches!(k, Kind::Empty | Kind::Ladder)));
    }

    #[test]
    fn ladders_are_found_from_both_ends() {
        let m = site();
        assert_eq!(m.ladder(46.0, 128.0, true, 3.0), Some(44.0));
        assert_eq!(m.ladder(46.0, 96.0, false, 3.0), Some(44.0));
        assert_eq!(m.ladder(50.0, 128.0, true, 3.0), None);
        assert_eq!(m.ladder(44.0, 96.0, true, 3.0), None);
        assert_eq!(m.ladder(44.0, 128.0, false, 3.0), None);
    }

    #[test]
    fn floors_are_found_under_a_jump() {
        let m = site();
        assert_eq!(m.floor(20.0, 96.0), Some(96.0));
        assert_eq!(m.floor(20.0, 110.0), Some(128.0));
        assert_eq!(m.floor(20.0, 140.0), None);
    }
}
