//! Solid shapes made of small cubes, and the triangles for them.
//!
//! x goes right, y down and z toward the viewer, all in arcade pixels.
use std::sync::atomic::{AtomicU64, Ordering};

/// Floats per corner: place, outward direction, colour, and how much it
/// shines by itself.
pub const FLOATS: usize = 10;

pub type P = [f32; 3];

/// Which way each side of a cube looks: right, left, down, up, front, back.
pub const SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// Triangles for the graphics card.
#[derive(Debug)]
pub struct Mesh {
    /// Different for every mesh ever made.
    pub id: u64,
    pub corners: Vec<f32>,
}

impl Mesh {
    pub fn new(corners: Vec<f32>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self { id: NEXT.fetch_add(1, Ordering::Relaxed), corners }
    }
}

/// A colour (0xRRGGBB), and how much it shines by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink(pub u32, pub f32);

impl Ink {
    pub fn of(rgb: u32) -> Self {
        Self(rgb & 0xFF_FFFF, 0.0)
    }

    /// Toward black (0) or white (2).
    pub fn shade(self, k: f32) -> Self {
        let part = |s: u32| {
            let v = ((self.0 >> s) & 0xFF) as f32;
            (if k <= 1.0 { v * k } else { v + (255.0 - v) * (k - 1.0) }) as u32
        };
        Self(part(16) << 16 | part(8) << 8 | part(0), self.1)
    }

    pub fn shining(self, by: f32) -> Self {
        Self(self.0, by)
    }

    fn parts(self, dim: f32) -> [f32; 3] {
        [16, 8, 0].map(|s| (((self.0 >> s) & 0xFF) as f32 / 255.0 * dim).min(1.0))
    }
}

/// Adds one side of a box from `low` to `high`.
pub fn face(out: &mut Vec<f32>, low: P, high: P, side: usize, normal: P, ink: Ink, dim: f32) {
    let axis = side / 2;
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let colour = ink.parts(dim);
    for (da, db) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
        let mut c = low;
        c[axis] = if side % 2 == 0 { high[axis] } else { low[axis] };
        if da == 1 {
            c[a] = high[a];
        }
        if db == 1 {
            c[b] = high[b];
        }
        out.extend(c);
        out.extend(normal);
        out.extend(colour);
        out.push(ink.1);
    }
}

pub fn brick(out: &mut Vec<f32>, low: P, high: P, ink: Ink) {
    for (side, n) in SIDES.iter().enumerate() {
        face(out, low, high, side, n.map(|v| v as f32), ink, 1.0);
    }
}

/// A block of small cubes to build a model in.
pub struct Block {
    fine: i32,
    low: [i32; 3],
    size: [i32; 3],
    /// 0 where empty, else one more than the place in `inks`.
    cells: Vec<u8>,
    inks: Vec<Ink>,
    /// What is added on the right is added on the left too.
    pub paired: bool,
    /// Only colours what is there already.
    painting: bool,
}

impl Block {
    /// Room from `low` to `high`, with `fine` cubes to an arcade pixel.
    pub fn new(low: P, high: P, fine: i32) -> Self {
        let from: [i32; 3] = std::array::from_fn(|i| (low[i] * fine as f32).floor() as i32);
        let size: [i32; 3] = std::array::from_fn(|i| (high[i] * fine as f32).ceil() as i32 - from[i] + 1);
        let cells = vec![0; size.iter().product::<i32>() as usize];
        Self { fine, low: from, size, cells, inks: Vec::new(), paired: false, painting: false }
    }

    fn index(&self, c: [i32; 3]) -> Option<usize> {
        let k: [i32; 3] = std::array::from_fn(|i| c[i] - self.low[i]);
        (0..3).all(|i| (0..self.size[i]).contains(&k[i])).then(|| ((k[2] * self.size[1] + k[1]) * self.size[0] + k[0]) as usize)
    }

    fn at(&self, c: [i32; 3]) -> u8 {
        self.index(c).map_or(0, |i| self.cells[i])
    }

    fn ink(&mut self, ink: Ink) -> u8 {
        let at = self.inks.iter().position(|i| *i == ink).unwrap_or_else(|| {
            assert!(self.inks.len() < 255, "too many colours in a model");
            self.inks.push(ink);
            self.inks.len() - 1
        });
        at as u8 + 1
    }

    /// Goes through the cubes between `low` and `high`, setting each to the
    /// colour `what` gives for its middle.
    pub fn each(&mut self, low: P, high: P, what: impl Fn(P) -> Option<Ink>) {
        let fine = self.fine as f32;
        let from: [i32; 3] = std::array::from_fn(|i| ((low[i] * fine).floor() as i32).max(self.low[i]));
        let to: [i32; 3] = std::array::from_fn(|i| ((high[i] * fine).ceil() as i32 - 1).min(self.low[i] + self.size[i] - 1));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let Some(ink) = what([x, y, z].map(|v| (v as f32 + 0.5) / fine)) else { continue };
                    let number = self.ink(ink);
                    for side in [x, -1 - x].into_iter().take(1 + usize::from(self.paired)) {
                        if let Some(i) = self.index([side, y, z]) {
                            if !self.painting || self.cells[i] != 0 {
                                self.cells[i] = number;
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn fill(&mut self, low: P, high: P, ink: Ink, inside: impl Fn(P) -> bool) {
        self.each(low, high, |p| inside(p).then_some(ink));
    }

    pub fn ball(&mut self, c: P, r: P, ink: Ink) {
        let (low, high) = (std::array::from_fn(|i| c[i] - r[i]), std::array::from_fn(|i| c[i] + r[i]));
        self.fill(low, high, ink, |p| (0..3).map(|i| ((p[i] - c[i]) / r[i]).powi(2)).sum::<f32>() <= 1.0);
    }

    /// A round rod from `a` to `b`, of a thickness at each end.
    pub fn limb(&mut self, a: P, b: P, (ra, rb): (f32, f32), ink: Ink) {
        let r = ra.max(rb);
        let (low, high) = (std::array::from_fn(|i| a[i].min(b[i]) - r), std::array::from_fn(|i| a[i].max(b[i]) + r));
        let along: P = std::array::from_fn(|i| b[i] - a[i]);
        let long = along.iter().map(|v| v * v).sum::<f32>().max(1e-6);
        self.fill(low, high, ink, |p| {
            let t = ((0..3).map(|i| (p[i] - a[i]) * along[i]).sum::<f32>() / long).clamp(0.0, 1.0);
            let away = (0..3).map(|i| (p[i] - a[i] - along[i] * t).powi(2)).sum::<f32>();
            away <= (ra + (rb - ra) * t).powi(2)
        });
    }

    /// Rods end to end through (place, thickness).
    pub fn chain(&mut self, points: &[(P, f32)], ink: Ink) {
        for w in points.windows(2) {
            self.limb(w[0].0, w[1].0, (w[0].1, w[1].1), ink);
        }
    }

    pub fn slab(&mut self, low: P, high: P, ink: Ink) {
        self.fill(low, high, ink, |p| (0..3).all(|i| p[i] >= low[i] && p[i] <= high[i]));
    }

    /// Recolours what `add` covers instead of adding to it.
    pub fn paint(&mut self, add: impl FnOnce(&mut Self)) {
        self.painting = true;
        add(self);
        self.painting = false;
    }

    /// Its triangles, shaded softly by the shape around each cube.
    pub fn mesh(&self) -> Vec<f32> {
        let mut out = Vec::new();
        let high: [i32; 3] = std::array::from_fn(|i| self.low[i] + self.size[i]);
        for z in self.low[2]..high[2] {
            for y in self.low[1]..high[1] {
                for x in self.low[0]..high[0] {
                    let cell = self.at([x, y, z]);
                    let open = |n: &[i32; 3]| self.at([x + n[0], y + n[1], z + n[2]]) == 0;
                    if cell == 0 || !SIDES.iter().any(open) {
                        continue;
                    }
                    let (round, crowd) = self.surroundings([x, y, z]);
                    let ink = self.inks[cell as usize - 1];
                    let dim = if ink.1 > 0.5 { 1.0 } else { (1.42 - crowd * 0.75).clamp(0.55, 1.06) };
                    let low = [x, y, z].map(|v| v as f32 / self.fine as f32);
                    let top = [x, y, z].map(|v| (v + 1) as f32 / self.fine as f32);
                    for (side, n) in SIDES.iter().enumerate().filter(|s| open(s.1)) {
                        // Between the cube's own side and the shape's.
                        let normal = std::array::from_fn(|k| n[k] as f32 * 0.55 + round[k] * 0.75);
                        face(&mut out, low, top, side, normal, ink, dim);
                    }
                }
            }
        }
        out
    }

    /// Which way the shape faces here, and how much of the space near is full.
    fn surroundings(&self, c: [i32; 3]) -> (P, f32) {
        let (mut away, mut full) = ([0.0; 3], 0.0);
        for dz in -2..=2i32 {
            for dy in -2..=2i32 {
                for dx in -2..=2i32 {
                    if self.at([c[0] + dx, c[1] + dy, c[2] + dz]) != 0 {
                        full += 1.0 / 125.0;
                        for (a, d) in away.iter_mut().zip([dx, dy, dz]) {
                            *a -= d as f32;
                        }
                    }
                }
            }
        }
        let long = away.iter().map(|v| v * v).sum::<f32>().sqrt();
        (if long > 1.0 { away.map(|v| v / long) } else { [0.0; 3] }, full)
    }
}

/// How a flat picture becomes solid. All have its middle at the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// Thicker away from its edges, the same front and back.
    Rounded,
    /// The same, and shining.
    Burning,
    /// One pixel thick, and shining.
    Flat,
    /// The same all the way through, this many pixels each way.
    Deep(u8),
    /// Turned on a lathe, about an upright line through its middle.
    Turned,
}

/// Models a `w` by `h` picture, 0 where empty.
pub fn model(picture: &[u32], w: usize, h: usize, form: Form) -> Vec<f32> {
    let (half_w, half_h) = (w as f32 / 2.0, h as f32 / 2.0);
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0 } else { picture[y as usize * w + x as usize] }
    };
    let (fine, deep) = match form {
        Form::Rounded | Form::Burning => (2, 7.0),
        Form::Flat => (1, 1.0),
        Form::Deep(z) => (1, f32::from(z)),
        Form::Turned => (2, half_w),
    };
    let mut b = Block::new([-half_w, -half_h, -deep], [half_w, half_h, deep], fine);
    let depth = depths(picture, w, h);
    let rows: Vec<Option<(f32, f32)>> = (0..h)
        .map(|y| {
            let full = |x: &usize| picture[y * w + x] != 0;
            let (first, last) = ((0..w).find(full)?, (0..w).rfind(full)?);
            Some(((first + last + 1) as f32 / 2.0 - half_w, (last + 1 - first) as f32 / 2.0))
        })
        .collect();
    b.each([-half_w, -half_h, -deep], [half_w, half_h, deep], |p| {
        let (x, y) = ((p[0] + half_w).floor() as i32, (p[1] + half_h).floor() as i32);
        let rgb = at(x, y);
        if rgb == 0 {
            return None;
        }
        let inside = match form {
            Form::Rounded | Form::Burning => p[2].abs() < depth[y as usize * w + x as usize],
            Form::Flat => (0.0..1.0).contains(&p[2]),
            Form::Deep(z) => p[2].abs() < f32::from(z),
            Form::Turned => rows[y as usize].is_some_and(|(c, r)| (p[0] - c).powi(2) + p[2].powi(2) <= r * r),
        };
        inside.then(|| Ink::of(rgb).shining(match form {
            Form::Flat => 1.0,
            Form::Burning => 0.85,
            _ => 0.0,
        }))
    });
    b.mesh()
}

/// How far each pixel's solid reaches from the middle: more further in.
fn depths(picture: &[u32], w: usize, h: usize) -> Vec<f32> {
    let empty: Vec<(i32, i32)> = (-1..=h as i32)
        .flat_map(|y| (-1..=w as i32).map(move |x| (x, y)))
        .filter(|(x, y)| *x < 0 || *y < 0 || *x >= w as i32 || *y >= h as i32 || picture[*y as usize * w + *x as usize] == 0)
        .collect();
    (0..w * h)
        .map(|i| {
            if picture[i] == 0 {
                return 0.0;
            }
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            let near = empty.iter().map(|e| (e.0 - x).pow(2) + (e.1 - y).pow(2)).min().unwrap_or(1);
            (near as f32).sqrt().powf(0.75) * 1.3
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces(m: &[f32]) -> usize {
        m.len() / FLOATS / 6
    }

    #[test]
    fn pictures_have_their_middle_in_the_middle() {
        let m = model(&[0xFFFF_FFFF; 4], 2, 2, Form::Deep(1));
        // Eight cubes with three open sides each.
        assert_eq!(faces(&m), 24);
        assert!(m.chunks(FLOATS).all(|c| c[..3].iter().all(|v| v.abs() <= 1.0)));
    }

    #[test]
    fn rounded_pictures_are_thicker_inside_and_the_same_both_ways() {
        let m = model(&[0xFFFF_FFFF; 81], 9, 9, Form::Rounded);
        let reach = |x: f32| m.chunks(FLOATS).filter(|c| (c[0] - x).abs() < 0.1).map(|c| c[2]).fold(0.0, f32::max);
        assert!(reach(0.0) > reach(4.5) + 1.0);
        let (front, back) = m.chunks(FLOATS).fold((0.0f32, 0.0f32), |(a, b), c| (a.max(c[2]), b.min(c[2])));
        assert_eq!(front, -back);
    }

    #[test]
    fn turned_pictures_are_as_deep_as_wide() {
        let m = model(&[0xFFFF_FFFF; 64], 8, 8, Form::Turned);
        let most = |k: usize| m.chunks(FLOATS).map(|c| c[k]).fold(0.0, f32::max);
        assert_eq!((most(0), most(2)), (4.0, 4.0));
    }

    #[test]
    fn flat_pictures_are_one_pixel_thick() {
        let m = model(&[0xFFFFFF; 4], 2, 2, Form::Flat);
        let z: Vec<f32> = m.chunks(FLOATS).map(|c| c[2]).collect();
        assert!(!z.is_empty());
        assert!(z.iter().all(|z| (0.0..=1.0).contains(z)));
    }

    #[test]
    fn pairs_mirror_exactly() {
        let mut b = Block::new([-4.0; 3], [4.0; 3], 2);
        b.paired = true;
        b.ball([2.0, 0.0, 0.0], [1.0; 3], Ink::of(0xFFFFFF));
        let m = b.mesh();
        let (low, high) = m.chunks(FLOATS).fold((0.0f32, 0.0f32), |(a, b), c| (a.min(c[0]), b.max(c[0])));
        assert_eq!(low, -high);
    }
}
