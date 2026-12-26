//! The 3D views: reads what the arcade machine is showing and stands it up
//! in space. x and y are arcade pixels (y down), z is toward the viewer.
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;

use crate::game::{Game, H, W};
use crate::level::{self, Kind, Map, BLANK, COLS, LADDER_Z, ROWS};
use crate::sculpt::{self, Ape, Arms, Legs, STRIDE};
use crate::settings::View;
use crate::steer::{Sight, Steering};
use crate::voxel::{self, Form, Ink, Mesh, P};

const SLOTS: usize = 128;
/// Where people and barrels go up and down, in front of the ladders.
const CLIMB_Z: f32 = LADDER_Z + 5.6;
/// How near a ladder must be for a push to the side to take it.
const REACH: f32 = 18.0;
/// Rows of pixels in each of the bars: the scores above, lives and bonus below.
const BAR: usize = 16;

/// Something solid: its model, place, and its own right, down and front.
#[derive(Clone, Debug)]
pub struct Solid {
    pub mesh: Arc<Mesh>,
    pub at: P,
    pub axes: [P; 3],
}

/// Light from a fire.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub at: P,
    pub radius: f32,
    pub rgb: P,
}

/// Most lights at once.
pub const MAX_LIGHTS: usize = 12;

/// A square or soft round spot, in window pixels.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub half: f32,
    pub rgba: [f32; 4],
}

/// All that is needed to draw one picture.
pub struct Frame {
    pub size: (usize, usize),
    /// Rows that turn a place into OpenGL's clip space.
    pub camera: [[f32; 4]; 4],
    pub stars: Vec<Spot>,
    pub solids: Vec<Solid>,
    /// Dark and see-through, on the floors.
    pub shadows: Vec<Solid>,
    /// Where it is seen from.
    pub eye: P,
    /// Where the main light comes from.
    pub sun: P,
    pub lights: Vec<Light>,
    pub glows: Vec<Spot>,
    /// `W` by two bars, 0 where empty: the scores, then lives and bonus.
    pub bars: Arc<Vec<u32>>,
    /// Window pixels to each of its pixels.
    pub bar_scale: usize,
    /// The arcade picture for the map, and its window pixels to a pixel.
    pub radar: Option<(Arc<Vec<u32>>, f32)>,
    /// Window pixels at the right to keep the map out of.
    pub margin: usize,
}

/// One of the machine's sprites, as it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sprite {
    code: u8,
    colour: u8,
    /// Mirrored, and upside down.
    flip: (bool, bool),
    /// Its middle.
    at: (f32, f32),
}

impl Sprite {
    fn read(game: &Game, slot: usize) -> Option<Self> {
        let v: [u8; 4] = std::array::from_fn(|k| game.peek(game.sprites_at() + (slot * 4 + k) as u16));
        if v[0] == 0 || v[3] == 0 {
            return None;
        }
        Some(Self {
            code: v[1] & 0x7F,
            colour: v[2] & 0x0F,
            flip: (v[1] & 0x80 != 0, v[2] & 0x80 != 0),
            at: (f32::from(v[0]) - 15.0, f32::from(v[3])),
        })
    }
}

/// What a thing looks like; one model is made for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Look {
    Mario(Legs, Arms),
    Kong(Ape),
    /// Waving or not.
    Pauline(bool),
    /// Going for the oil or not.
    Barrel(bool),
    Hammer,
    /// Its shape, and whether it is a fox.
    Fire(bool, bool),
    Platform,
    Ladder,
    Picture(u8, Form),
}

/// Something in the level.
#[derive(Clone, Copy, Debug)]
struct Thing {
    slot: usize,
    look: Look,
    colour: u8,
    at: P,
    /// Turned about the upright: 0 faces the viewer, more turns to the right.
    yaw: f32,
    /// Turned about its own front, clockwise.
    roll: f32,
    /// Barrels standing on their ends.
    upright: bool,
    /// Light it gives: colour and how far.
    light: Option<(P, f32)>,
    shadow: f32,
}

impl Thing {
    fn new(slot: usize, look: Look, colour: u8, at: P) -> Self {
        Self { slot, look, colour, at, yaw: 0.0, roll: 0.0, upright: false, light: None, shadow: 0.0 }
    }

    /// Whether this can be the same thing a tick later than `before`.
    fn follows(&self, before: &Self) -> bool {
        self.slot == before.slot
            && std::mem::discriminant(&self.look) == std::mem::discriminant(&before.look)
            && (0..3).all(|k| (self.at[k] - before.at[k]).abs() < 12.0)
    }
}

fn sprite_look(code: u8) -> Look {
    let form = match code {
        0x18 => return Look::Barrel(false),
        0x15..=0x17 => return Look::Barrel(false),
        0x19..=0x1B => return Look::Barrel(true),
        0x1E | 0x1F => return Look::Hammer,
        0x3D | 0x3E => return Look::Fire(code == 0x3E, false),
        0x4D | 0x4E => return Look::Fire(code == 0x4E, true),
        0x44 => return Look::Platform,
        0x46 => return Look::Ladder,
        0x40..=0x43 => Form::Burning,
        0x45 => Form::Deep(12),
        0x50..=0x52 => Form::Deep(11),
        0x3B | 0x3C | 0x49 | 0x4B | 0x73 | 0x75 => Form::Turned,
        0x39 | 0x60..=0x63 | 0x7B..=0x7F => Form::Flat,
        _ => Form::Rounded,
    };
    Look::Picture(code, form)
}

/// `to` less `from`, the short way round.
fn turned_by(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(2.0 * PI) - PI
}

#[derive(Clone, Copy, Debug)]
struct Camera {
    eye: P,
    /// 0 looks away from the viewer, at the level; more turns right.
    yaw: f32,
    /// How far it looks up.
    pitch: f32,
    /// Across and up: how far the picture is stretched and shifted.
    zoom: [f32; 2],
    shift: [f32; 2],
    /// Nothing nearer is drawn.
    near: f32,
}

const FAR: f32 = 3000.0;

impl Camera {
    fn new(eye: P, yaw: f32, pitch: f32, half: f32, aspect: f32, near: f32) -> Self {
        Self { eye, yaw, pitch, zoom: [1.0 / (half * aspect), 1.0 / half], shift: [0.0; 2], near }
    }

    /// The nearest camera in front of the level that shows all of it between
    /// the bars, looking down a little.
    fn fit((w, h): (usize, usize), bar: usize) -> Self {
        let aspect = w as f32 / h as f32;
        let (pitch, half, top) = (-0.2f32, 0.36, 20.0);
        let room = [0.98, 1.0 - 2.0 * bar as f32 / h as f32 - 0.02];
        let middle = [W as f32 / 2.0, (top + H as f32) / 2.0];
        let at = |far: f32| {
            Self::new([middle[0], middle[1] + far * pitch.sin(), far * pitch.cos()], 0.0, pitch, half, aspect, 20.0)
        };
        let measure = |cam: &Self| {
            let (mut wide, mut low, mut high) = (0.0f32, f32::INFINITY, f32::NEG_INFINITY);
            for (x, y, z) in [(0.0, top, level::DEEP), (0.0, H as f32, level::DEEP), (0.0, top, -level::DEEP), (0.0, H as f32, -level::DEEP)] {
                let [px, py, _] = cam.project([x, y, z]);
                wide = wide.max(px.abs());
                (low, high) = (low.min(py), high.max(py));
            }
            (wide, low, high)
        };
        let (mut near, mut far) = (150.0, 6000.0);
        for _ in 0..30 {
            let middle = (near + far) / 2.0;
            let (wide, low, high) = measure(&at(middle));
            if wide <= room[0] && (high - low) / 2.0 <= room[1] { far = middle } else { near = middle }
        }
        let mut cam = at(far);
        let (_, low, high) = measure(&cam);
        cam.shift[1] = -(low + high) / 2.0;
        cam
    }

    /// Part of the way from this camera to another.
    fn toward(&self, to: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let pair = |a: [f32; 2], b: [f32; 2]| [mix(a[0], b[0]), mix(a[1], b[1])];
        Self {
            eye: std::array::from_fn(|k| mix(self.eye[k], to.eye[k])),
            yaw: mix(self.yaw, to.yaw),
            pitch: mix(self.pitch, to.pitch),
            zoom: pair(self.zoom, to.zoom),
            shift: pair(self.shift, to.shift),
            near: mix(self.near, to.near),
        }
    }

    fn rows(&self) -> [[f32; 4]; 4] {
        let ((ys, yc), (ps, pc)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        let e = self.eye;
        let row = |v: P| [v[0], v[1], v[2], -(v[0] * e[0] + v[1] * e[1] + v[2] * e[2])];
        let (right, up, ahead) = (row([yc, 0.0, ys]), row([-ps * ys, -pc, ps * yc]), row([pc * ys, -ps, -pc * yc]));
        let mix = |a: [f32; 4], k: f32, b: f32| std::array::from_fn(|i| a[i] * k + ahead[i] * b);
        let mut depth: [f32; 4] = ahead.map(|v| v * (FAR + self.near) / (FAR - self.near));
        depth[3] -= 2.0 * FAR * self.near / (FAR - self.near);
        [mix(right, self.zoom[0], self.shift[0]), mix(up, self.zoom[1], self.shift[1]), depth, ahead]
    }

    /// Across and up from -1 to 1, and the distance.
    fn project(&self, p: P) -> P {
        let [x, y, _, w] = self.rows().map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        [x / w, y / w, w]
    }
}

/// A number that changes each tick: the last tick's and this one's.
#[derive(Clone, Copy, Debug, Default)]
struct Eased(f32, f32);

impl Eased {
    fn at(v: f32) -> Self {
        Self(v, v)
    }

    /// Goes a `part` of the way to `to`.
    fn go(&mut self, to: f32, part: f32) {
        self.0 = self.1;
        self.1 += (to - self.1) * part;
        if (to - self.1).abs() < 0.001 {
            self.1 = to;
        }
    }

    fn between(self, alpha: f32) -> f32 {
        self.0 + (self.1 - self.0) * alpha
    }
}

/// Where Mario is and what he does, for the cameras.
#[derive(Clone, Copy, Debug)]
struct Hero {
    x: f32,
    feet: f32,
    z: f32,
    facing: f32,
    climbing: bool,
}

pub struct Scene {
    now: Vec<Thing>,
    before: Vec<Thing>,
    models: HashMap<(Look, [u32; 3]), Arc<Mesh>>,
    /// The colours of each of the sprites' 16 sets when last used.
    sets: [[u32; 3]; 16],
    /// Smoothed turns, and how far barrels have rolled, by slot.
    yaws: [f32; SLOTS],
    rolls: [f32; SLOTS],
    /// How far Mario has walked.
    walked: f32,
    /// The tiles as last read, and what was made of them.
    built: Vec<u8>,
    written: Vec<u8>,
    palette: u8,
    map: Map,
    text: Arc<Mesh>,
    bars: Arc<Vec<u32>>,
    city: Arc<Mesh>,
    shade: Arc<Mesh>,
    stars: Vec<(P, f32)>,
    ticks: u32,
    fitted: Option<((usize, usize), Camera)>,
    hero: Option<Hero>,
    /// The way he last walked.
    facing: f32,
    steering: Steering,
    /// How far the camera is along from the whole level to Mario, and from
    /// third person to first.
    ride: Eased,
    first: Eased,
    /// Where the cameras are looking.
    x: Eased,
    y: Eased,
    z: Eased,
    lead: Eased,
    yaw: Eased,
    pitch: Eased,
    sway: Eased,
    picture: Arc<Vec<u32>>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        let middle = W as f32 / 2.0;
        Self {
            now: Vec::new(),
            before: Vec::new(),
            models: HashMap::new(),
            sets: [[0; 3]; 16],
            yaws: [0.0; SLOTS],
            rolls: [0.0; SLOTS],
            walked: 0.0,
            built: Vec::new(),
            written: Vec::new(),
            palette: 0xFF,
            map: Map::new(&[], |_, _| ([0; 64], [0; 64])),
            text: Arc::new(Mesh::new(Vec::new())),
            bars: Arc::new(vec![0; W * BAR * 2]),
            city: Arc::new(level::city()),
            shade: Arc::new(shade()),
            stars: make_stars(),
            ticks: 0,
            fitted: None,
            hero: None,
            facing: 1.0,
            steering: Steering::default(),
            ride: Eased::default(),
            first: Eased::default(),
            x: Eased::at(middle),
            y: Eased::at(H as f32),
            z: Eased::default(),
            lead: Eased::at(1.0),
            yaw: Eased::at(PI / 2.0),
            pitch: Eased::default(),
            sway: Eased::default(),
            picture: Arc::new(vec![0; W * H]),
        }
    }

    /// The cabinet's buttons for the player's: in first person directions
    /// are Mario's own.
    pub fn steer(&mut self, held: u8, view: View) -> u8 {
        let Some(hero) = self.hero.filter(|_| view == View::First && self.ride.1 > 0.5) else {
            self.steering = Steering::default();
            return held;
        };
        let find = |up: bool| {
            let fixed = self.map.ladder(hero.x, hero.feet, up, REACH).map(|x| x - hero.x);
            // Those of the pie factory that slide up and down.
            let moving = self.now.iter().filter(|t| t.look == Look::Ladder).map(|t| (t.at[0] - hero.x, t.at[1]));
            let mut near = moving.filter(|(off, y)| off.abs() <= REACH && !up && (y - 8.0 - hero.feet - 8.0).abs() < 5.0);
            fixed.or_else(|| near.next().map(|n| n.0))
        };
        let sight = Sight { facing: self.facing, climbing: hero.climbing, up: find(true), down: find(false) };
        self.steering.map(held, &sight)
    }

    /// Looks at the machine; call after each of its ticks.
    pub fn tick(&mut self, game: &mut Game, view: View) {
        if view.rides() {
            self.picture = Arc::new(game.picture().to_vec());
        }
        let game = &*game;
        self.ticks = self.ticks.wrapping_add(1);
        self.read_tiles(game);
        let sprites: Vec<Option<Sprite>> = (0..SLOTS).map(|slot| Sprite::read(game, slot)).collect();
        self.before = std::mem::take(&mut self.now);
        self.hero = None;
        self.people(game, &sprites);
        self.things(&sprites);
        self.settle();
        for i in 0..self.now.len() {
            let t = self.now[i];
            self.model(game, t.look, t.colour);
        }
        self.move_camera(view, game.riding());
    }

    /// Mario, Kong and Pauline, who are made of several sprites or have
    /// many shapes.
    fn people(&mut self, game: &Game, sprites: &[Option<Sprite>]) {
        let find = |codes: &[u8]| sprites[..12].iter().flatten().find(|s| codes.contains(&s.code));
        if let Some(s) = find(&[0x11, 0x12, 0x13]) {
            let mut t = Thing::new(0, Look::Pauline(s.code == 0x12), s.colour, [s.at.0, s.at.1 + 5.0, 0.0]);
            // Her head says which way she looks.
            t.yaw = if find(&[0x10]).unwrap_or(s).flip.0 { -0.75 } else { 0.75 };
            self.now.push(t);
        }
        let kong = |pose: Ape, x: f32, y: f32, yaw: f32| Thing { yaw, shadow: 13.0, ..Thing::new(2, Look::Kong(pose), 8, [x, y, 0.0]) };
        if let Some(s) = find(&[0x2E]) {
            self.now.push(kong(Ape::Reach, s.at.0, s.at.1 + 8.0, if s.flip.0 { 1.25 } else { -1.25 }));
        } else if let (Some(a), Some(b)) = (find(&[0x32]), find(&[0x33])) {
            let up = find(&[0x34]).is_some();
            self.now.push(kong(Ape::Climb(up), (a.at.0 + b.at.0) / 2.0, a.at.1 + 24.0, PI));
        } else if let Some(s) = find(&[0x25]) {
            let arm = |code: u8| find(&[code]).map(|s| s.flip.0);
            let pose = match (arm(0x28), find(&[0x2A])) {
                (Some(flipped), _) => Ape::Stamp(!flipped),
                (_, Some(_)) => Ape::Hold,
                _ if find(&[0x24]).is_some() => Ape::Grin,
                _ => Ape::Stand,
            };
            let mut t = kong(pose, s.at.0, s.at.1 + 8.0, 0.0);
            if s.flip.1 {
                // He has fallen on his head.
                (t.roll, t.at[1]) = (PI, s.at.1 - 8.0);
            }
            self.now.push(t);
        }
        // Where there is no floor under him he climbs or leaps in front of
        // the level, with whoever he carries.
        if let Some(t) = self.now.iter_mut().find(|t| matches!(t.look, Look::Kong(_))) {
            let lands = (-1..=1).any(|d| self.map.at(t.at[0], t.at[1] + d as f32) == Kind::Floor);
            // Pauline's floor is lower than he is tall.
            let under = !game.riding() && (6..30).any(|d| [-12.0, 0.0, 12.0].iter().any(|x| self.map.at(t.at[0] + x, t.at[1] - d as f32) == Kind::Floor));
            let out = under && t.roll == 0.0 || matches!(t.look, Look::Kong(Ape::Climb(_))) || (!lands && t.roll == 0.0);
            let from = self.before.iter().find(|b| b.slot == t.slot).map_or(if out { 20.0 } else { 0.0 }, |b| b.at[2]);
            t.at[2] = from + (if out { 20.0 } else { 0.0 } - from).clamp(-1.5, 1.5);
        }

        let Some(s) = sprites[19].filter(|s| s.code < 0x10 || (0x78..=0x7A).contains(&s.code)) else { return };
        let feet = s.at.1 + 8.0;
        let before = self.before.iter().find(|t| t.slot == 19).copied();
        // At the top he keeps his back to us until he walks.
        let away = (3..=6).contains(&s.code);
        let climbing = game.peek(0x6215) != 0;
        let dead = s.code >= 0x78;
        if !away && !climbing && !dead {
            self.facing = if s.flip.0 { 1.0 } else { -1.0 };
        }
        let moved = before.map_or(0.0, |b| s.at.0 - b.at[0]).abs();
        self.walked = if s.code == 0 && moved == 0.0 { 0.0 } else { self.walked + moved.min(3.0) };
        let step = Legs::Walk((self.walked / 18.0 * f32::from(STRIDE)) as u8 % STRIDE);
        // The three with a hammer up have even codes.
        let (legs, arms) = match s.code {
            0..=2 => (if self.walked == 0.0 { Legs::Stand } else { step }, Arms::Swing),
            3..=6 if !climbing => (Legs::Stand, Arms::Swing),
            3..=6 => (Legs::Climb(feet as i32 / 4 % 2 == 0), Arms::Climb(feet as i32 / 4 % 2 == 0)),
            8..=0xD => (if s.code < 0xA { Legs::Stand } else { step }, if s.code % 2 == 0 { Arms::Up } else { Arms::Front }),
            0xE => (Legs::Jump, Arms::Out),
            0xF => (Legs::Stand, Arms::Out),
            _ => (Legs::Jump, Arms::Out),
        };
        let z = if climbing { CLIMB_Z } else { 0.0 };
        let mut t = Thing::new(19, Look::Mario(legs, arms), s.colour, [s.at.0, feet, z]);
        t.shadow = 4.6;
        t.yaw = if away || climbing { PI } else if dead { 0.0 } else { self.facing * 1.15 };
        if dead {
            // Turning over, then lying down.
            t.roll = match (s.code, s.flip) {
                (0x78, (_, over)) => if over { PI } else { 0.0 },
                (0x79, (over, _)) => if over { PI / 2.0 } else { -PI / 2.0 },
                _ => -PI / 2.0,
            };
            // About his middle, not his feet.
            t.at = [s.at.0 - t.roll.sin() * 8.0, s.at.1 + t.roll.cos() * 8.0, 0.0];
            if s.code == 0x7A {
                t.at[1] = feet - 3.0;
            }
        } else {
            self.hero = Some(Hero { x: s.at.0, feet, z, facing: self.facing, climbing });
        }
        self.now.push(t);
    }

    /// All the rest, one sprite each.
    fn things(&mut self, sprites: &[Option<Sprite>]) {
        let kong = self.now.iter().find(|t| matches!(t.look, Look::Kong(Ape::Hold))).map(|t| t.at[0]);
        for (slot, s) in sprites.iter().enumerate() {
            let Some(s) = s else { continue };
            // People, and sprites that only cover or fill something.
            if s.code < 0x14 && s.code != 0x07 || (0x23..=0x37).contains(&s.code) || matches!(s.code, 0x07 | 0x3A | 0x3F | 0x70 | 0x72 | 0x78..=0x7A) {
                continue;
            }
            let look = sprite_look(s.code);
            let mut t = Thing::new(slot, look, s.colour, [s.at.0, s.at.1, 0.0]);
            let sign = if s.flip.0 { -1.0 } else { 1.0 };
            match look {
                Look::Barrel(_) => {
                    t.shadow = 5.0;
                    match s.code {
                        0x18 => t.upright = true,
                        0x15 | 0x19 => {}
                        // Coming down a ladder, or in Kong's hands.
                        _ => (t.yaw, t.at[2]) = (PI / 2.0, CLIMB_Z),
                    }
                    if kong.is_some_and(|x| (x - s.at.0).abs() < 14.0) {
                        t.at[2] = 12.0;
                    }
                }
                Look::Hammer if s.code == 0x1E => t.at[1] += 1.0,
                Look::Hammer => {
                    t.roll = -sign * PI / 2.0;
                    t.at[0] -= sign * 1.5;
                    t.at[1] += 2.0;
                }
                Look::Fire(..) => {
                    t.at[1] += 7.5;
                    t.shadow = 5.0;
                    t.light = Some((if s.colour == 0 { [0.3, 0.6, 1.0] } else { [1.0, 0.5, 0.15] }, 46.0));
                }
                Look::Picture(_, Form::Burning) => t.light = Some(([1.0, 0.45, 0.12], 60.0)),
                Look::Picture(_, Form::Flat) => t.at[2] = level::DEEP + 2.0,
                // Hats and bags turn slowly, to be noticed.
                Look::Picture(0x73..=0x75, _) => t.yaw = self.ticks as f32 * 0.03,
                Look::Picture(0x14, _) => t.at[2] = 24.0,
                Look::Ladder => t.at[2] = 0.0,
                _ => {}
            }
            if let Look::Picture(code, _) = look {
                if s.flip.1 {
                    t.roll = PI;
                }
                if s.flip.0 && !(0x73..=0x75).contains(&code) {
                    t.yaw += PI;
                }
            }
            self.now.push(t);
        }
    }

    /// Smooths turns, and rolls barrels as far as they go.
    fn settle(&mut self) {
        for t in &mut self.now {
            let before = self.before.iter().find(|b| t.follows(b));
            let old = self.yaws[t.slot];
            match (before, t.look) {
                (Some(b), Look::Fire(..)) => {
                    // It looks where it goes.
                    let by = t.at[0] - b.at[0];
                    let to = if by.abs() > 0.1 { by.signum() * 0.9 } else { old };
                    t.yaw = old + (to - old) * 0.12;
                }
                (Some(_), Look::Mario(..) | Look::Kong(_) | Look::Pauline(_)) => t.yaw = old + turned_by(old, t.yaw) * 0.22,
                (Some(b), Look::Barrel(_)) if !t.upright => {
                    let by = (t.at[0] - b.at[0]) + if t.yaw != 0.0 { t.at[1] - b.at[1] } else { 0.0 };
                    self.rolls[t.slot] = (self.rolls[t.slot] + by / 5.8).rem_euclid(2.0 * PI);
                    t.roll = self.rolls[t.slot];
                }
                _ => {}
            }
            self.yaws[t.slot] = t.yaw;
        }
    }

    fn move_camera(&mut self, view: View, playing: bool) {
        let part = |on: bool| if on { 1.0 } else { 0.0 };
        // Between games there is nobody to go along with. A death is worth
        // seeing from outside.
        let there = view.rides() && playing;
        self.ride.go(part(there), 0.07);
        if view.rides() {
            self.first.go(part(view == View::First && self.hero.is_some()), 0.09);
        }
        let middle = W as f32 / 2.0;
        let Some(hero) = self.hero else {
            for e in [&mut self.x, &mut self.y, &mut self.z, &mut self.lead, &mut self.yaw, &mut self.pitch, &mut self.sway] {
                e.go(e.1, 1.0);
            }
            return;
        };
        self.sway.go((hero.x - middle) * 0.12, 0.04);
        let far = (hero.x - self.x.1).abs() > 30.0 || (hero.feet - self.y.1).abs() > 40.0;
        if far && self.ride.1 < 0.1 {
            (self.x, self.y) = (Eased::at(hero.x), Eased::at(hero.feet));
        }
        let first = self.first.1;
        self.x.go(hero.x, 0.14 + 0.86 * first);
        self.y.go(hero.feet, 0.09 + 0.36 * first);
        self.z.go(hero.z, 0.15);
        self.lead.go(hero.facing, 0.03);
        // A quarter turn right to look right; ladders are straight ahead.
        let side = self.steering.glance();
        let (yaw, pitch) = if hero.climbing {
            let up = hero.feet - self.before.iter().find(|t| t.slot == 19).map_or(hero.feet, |t| t.at[1]);
            (0.0, if up < 0.0 { 0.45 } else if up > 0.0 { -0.55 } else { self.pitch.1 })
        } else {
            let down = side * hero.facing > 0.0;
            (hero.facing * PI / 2.0 + side * if down { 0.8 } else { 1.15 }, if side == 0.0 { -0.04 } else if down { -0.3 } else { 0.1 })
        };
        self.yaw.go(yaw, 0.17);
        self.pitch.go(pitch, 0.12);
    }

    fn read_tiles(&mut self, game: &Game) {
        let mut codes: Vec<u8> = (0..COLS * ROWS).map(|i| game.peek(0x7400 + place(i) as u16)).collect();
        // Black squares hide what the level has behind them.
        for s in (0..SLOTS).filter_map(|slot| Sprite::read(game, slot)).filter(|s| s.code == 0x3A) {
            for (i, code) in codes.iter_mut().enumerate() {
                let (x, y) = ((i % COLS * 8 + 4) as f32, (i / COLS * 8 + 4) as f32);
                if (x - s.at.0).abs() < 8.0 && (y - s.at.1).abs() < 8.0 {
                    *code = BLANK;
                }
            }
        }
        // The bonus box is only there during a level.
        let level = codes[5 * COLS + 21] == 0x8F;
        let in_bars = |i: usize| i < 2 * COLS || level && ((2..8).contains(&(i / COLS)) && i % COLS >= 21 || i / COLS == 3 && codes[i] == 0xFF);
        let (mut built, mut written) = (vec![BLANK; codes.len()], vec![BLANK; codes.len()]);
        let mut bars = vec![0; W * BAR * 2];
        for (i, code) in codes.iter().copied().enumerate().filter(|c| c.1 != BLANK) {
            let (x, y) = (i % COLS * 8, i / COLS);
            if !in_bars(i) {
                *if level::is_built(code) { &mut built[i] } else { &mut written[i] } = code;
                continue;
            }
            // Leave the box's frame out.
            let row = match (y, code) {
                (0..=1, _) => y * 8,
                (3, 0xFF) => BAR + 6,
                (3, _) => BAR + 6,
                (5, 0x6C..=0x6F) => BAR,
                (6, 0..=9) => BAR + 8,
                _ => continue,
            };
            // The level's number goes left, clear of the bonus.
            let x = if y == 3 && code != 0xFF { x - 72 } else { x };
            for (k, rgb) in game.tile_picture(code, place(i)).into_iter().enumerate().filter(|p| p.1 != 0) {
                bars[(row + k / 8) * W + x + k % 8] = rgb;
            }
        }
        if *self.bars != bars {
            self.bars = Arc::new(bars);
        }
        let changed = game.palette() != self.palette;
        if changed || built != self.built {
            self.map = Map::new(&built, |code, i| (game.tile_pens(code), game.tile_picture(code, place(i))));
            self.built = built;
        }
        if changed || written != self.written {
            let mut out = Vec::new();
            for (i, code) in written.iter().copied().enumerate().filter(|c| c.1 != BLANK) {
                let mut letters = voxel::model(&game.tile_picture(code, place(i)), 8, 8, Form::Flat);
                for c in letters.chunks_mut(voxel::FLOATS) {
                    c[0] += (i % COLS * 8 + 4) as f32;
                    c[1] += (i / COLS * 8 + 4) as f32;
                    c[2] += level::DEEP + 1.0;
                }
                out.append(&mut letters);
            }
            self.text = Arc::new(Mesh::new(out));
            self.written = written;
        }
        self.palette = game.palette();
    }

    fn model(&mut self, game: &Game, look: Look, colour: u8) {
        let set = game.colours(colour);
        self.models.entry((look, set)).or_insert_with(|| {
            let [a, b, c] = set;
            Arc::new(Mesh::new(match look {
                Look::Mario(legs, arms) => sculpt::mario(legs, arms, [b, c, a]),
                Look::Kong(pose) => sculpt::kong(pose, [a, c, b]),
                Look::Pauline(help) => sculpt::pauline(help, [game.colours(9)[1], c, a, game.colours(8)[1]]),
                Look::Barrel(true) => sculpt::barrel([a, c, b], true),
                Look::Barrel(false) => sculpt::barrel([a, b, c], false),
                Look::Hammer => sculpt::hammer([a, b, c]),
                Look::Fire(second, fox) => sculpt::fire([b, a, c], second, fox),
                Look::Platform => built(game, 0x44, colour),
                Look::Ladder => built(game, 0x46, colour),
                Look::Picture(code, form) => voxel::model(&game.sprite_picture(code, colour), 16, 16, form),
            }))
        });
        self.sets[usize::from(colour)] = set;
    }

    /// The scene `alpha` of the way from the last tick but one to the last.
    pub fn frame(&mut self, alpha: f32, size: (usize, usize), radar: bool) -> Frame {
        let (w, h) = size;
        let aspect = w as f32 / h as f32;
        let bar_scale = (h / H).min(w / W).max(1);
        if self.fitted.as_ref().is_none_or(|c| c.0 != size) {
            self.fitted = Some((size, Camera::fit(size, BAR * bar_scale)));
        }
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let (ride, first) = (smooth(self.ride.between(alpha)), smooth(self.first.between(alpha)));
        let mut camera = self.fitted.as_ref().expect("just set").1;
        // Moves aside with Mario but keeps looking at the middle.
        camera.eye[0] += self.sway.between(alpha);
        camera.shift[0] = -camera.project([W as f32 / 2.0, H as f32 / 2.0, 0.0])[0];
        let look = self.yaw.between(alpha);
        if ride > 0.0 {
            let (x, y) = (self.x.between(alpha), self.y.between(alpha));
            let lead = self.lead.between(alpha);
            // From the front, so that left stays left: a little ahead of him
            // and above.
            let (yaw, pitch, away) = (lead * 0.17, -0.2f32, 100.0);
            let to = [x + lead * 14.0, y - 17.0, 0.0];
            let eye = [to[0] - yaw.sin() * away, to[1] + pitch.sin() * away, pitch.cos() * yaw.cos() * away];
            let third = Camera::new(eye, yaw, pitch, 0.42f32.max(0.6 / aspect), aspect, 6.0);
            let eye = [x + look.sin() * 1.2, y - 12.8, self.z.between(alpha) + 2.0 * (1.0 - look.sin().abs())];
            let inside = Camera::new(eye, look, self.pitch.between(alpha), 0.62f32.max(0.72 / aspect), aspect, 0.7);
            camera = camera.toward(&third.toward(&inside, first), ride);
        }
        let still = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let fixed = |mesh: &Arc<Mesh>| Solid { mesh: mesh.clone(), at: [0.0; 3], axes: still };
        let mut solids = vec![fixed(&self.city), fixed(&self.map.mesh), fixed(&self.text)];
        let (mut shadows, mut lights, mut glows) = (Vec::new(), Vec::new(), Vec::new());
        let pixels = |p: P| {
            let [x, y, far] = camera.project(p);
            let scale = camera.zoom[1] * h as f32 / 2.0 / far;
            ((x + 1.0) * w as f32 / 2.0, (1.0 - y) * h as f32 / 2.0, scale, far)
        };
        for t in &self.now {
            let old = self.before.iter().find(|b| t.follows(b)).unwrap_or(t);
            // A hair apart, so sides that touch don't flicker.
            let mut at: P = std::array::from_fn(|k| old.at[k] + (t.at[k] - old.at[k]) * alpha);
            at[2] += t.slot as f32 * 0.004;
            let mut yaw = t.yaw;
            if matches!(t.look, Look::Picture(_, Form::Flat)) {
                // Always read from the front.
                yaw = -camera.yaw;
                at[2] *= 1.0 - ride * first;
            }
            let roll = old.roll + turned_by(old.roll, t.roll) * alpha;
            let hidden = matches!(t.look, Look::Mario(..)) && ride * first > 0.75;
            if !hidden {
                let axes = if t.upright { [[0.9, 0.0, 0.0], [0.0, 0.0, 0.9], [0.0, 1.29, 0.0]] } else { axes(yaw, roll) };
                let mesh = &self.models[&(t.look, self.sets[usize::from(t.colour)])];
                if matches!(t.look, Look::Picture(_, Form::Burning)) {
                    // Two crossed, to be seen from every side.
                    solids.push(Solid { mesh: mesh.clone(), at, axes: self::axes(yaw + PI / 2.0, roll) });
                }
                solids.push(Solid { mesh: mesh.clone(), at, axes });
            }
            if t.shadow > 0.0 && t.roll.abs() < 7.0 {
                let foot = if matches!(t.look, Look::Barrel(_)) { at[1] + 5.0 } else { at[1] };
                if let Some(floor) = self.map.floor(at[0], foot).filter(|f| at[2] > -6.0 && f - foot < 40.0) {
                    let size = t.shadow * (1.0 - (floor - foot).max(0.0) / 60.0);
                    let axes = [[size, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, size * 0.8]];
                    shadows.push(Solid { mesh: self.shade.clone(), at: [at[0], floor - 0.12, at[2]], axes });
                }
            }
            if let Some((rgb, reach)) = t.light {
                let flicker = 1.0 + 0.12 * (self.ticks as f32 * 0.7 + t.slot as f32).sin();
                let middle = [at[0], at[1] - 6.0, at[2]];
                lights.push(Light { at: [middle[0], middle[1], middle[2] + 4.0], radius: reach * flicker, rgb: rgb.map(|v| v * 1.1) });
                let (x, y, scale, far) = pixels(middle);
                if far > 5.0 {
                    glows.push(Spot { x, y, half: reach * 0.5 * scale * flicker, rgba: [rgb[0], rgb[1], rgb[2], 0.3] });
                }
            }
        }
        lights.truncate(MAX_LIGHTS);
        let mut stars = Vec::with_capacity(self.stars.len());
        for (way, light) in &self.stars {
            let (x, y, _, far) = pixels(std::array::from_fn(|k| camera.eye[k] + way[k] * 1000.0));
            if far > 0.0 && x > 0.0 && y > 0.0 && x < w as f32 && y < h as f32 {
                stars.push(Spot { x, y, half: (h as f32 / 1100.0).max(0.6), rgba: [0.75, 0.82, 1.0, *light] });
            }
        }
        let radar_scale = (h as f32 * 0.36 / H as f32).min(w as f32 * 0.25 / W as f32);
        let radar = (radar && ride > 0.5).then(|| (self.picture.clone(), radar_scale));
        let sun = [-0.35, -0.75, 0.7 - 0.25 * ride * first];
        Frame { size, camera: camera.rows(), eye: camera.eye, stars, solids, shadows, sun, lights, glows, bars: self.bars.clone(), bar_scale, radar, margin: 0 }
    }
}

/// A tile's place in the picture's memory: it starts at the top right and
/// goes down, column by column.
fn place(i: usize) -> usize {
    (29 - i % COLS) * 32 + i / COLS
}

/// Right, down and front of something rolled about its front, then turned
/// about the upright.
fn axes(yaw: f32, roll: f32) -> [P; 3] {
    let ((ys, yc), (rs, rc)) = (yaw.sin_cos(), roll.sin_cos());
    [[yc * rc, rs, -ys * rc], [-yc * rs, rc, ys * rs], [ys, 0.0, yc]]
}

/// A moving platform or ladder, made as the fixed ones are.
fn built(game: &Game, code: u8, colour: u8) -> Vec<f32> {
    let picture = game.sprite_picture(code, colour);
    let solid = |y: usize| picture[y * 16..y * 16 + 16].iter().all(|p| *p != 0);
    let mut out = Vec::new();
    level::build(&mut out, 16, 16, [0.0; 2], |x, y| {
        let rgb = picture[y * 16 + x];
        let kind = if rgb == 0 { Kind::Empty } else if code == 0x46 { Kind::Ladder } else if solid(y) { Kind::Floor } else { Kind::Web };
        (kind, rgb, false)
    });
    for c in out.chunks_mut(voxel::FLOATS) {
        c[0] -= 8.0;
        c[1] -= 8.0;
    }
    out
}

/// A dark round spot, one pixel from its middle to its edge.
fn shade() -> Mesh {
    let mut out = Vec::new();
    let point = |i: usize| {
        let (s, c) = (i as f32 / 20.0 * 2.0 * PI).sin_cos();
        [c, 0.0, s]
    };
    for i in 0..20 {
        for p in [[0.0; 3], point(i), point(i + 1)] {
            out.extend(p);
            out.extend([0.0, -1.0, 0.0]);
            let Ink(_, shine) = Ink(0, 1.0);
            out.extend([0.0, 0.0, 0.0, shine]);
        }
    }
    Mesh::new(out)
}

/// Which way each star is, and how bright.
fn make_stars() -> Vec<(P, f32)> {
    let mut seed = 0x0DD0_1981_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    (0..700)
        .map(|_| {
            let (turn, up) = ((next() - 0.5) * 2.0 * PI, next() * 1.1 - 0.12);
            let flat = (1.0 - up * up).max(0.0).sqrt();
            ([turn.sin() * flat, -up, -turn.cos() * flat], 0.12 + next().powi(3) * 0.75)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_level_fits_in_any_window() {
        for size in [(1280, 720), (896, 1024), (720, 1280), (3840, 2160), (224, 256), (2560, 1080)] {
            let bar = BAR * (size.1 / H).min(size.0 / W).max(1);
            let cam = Camera::fit(size, bar);
            let room = 1.0 - 2.0 * bar as f32 / size.1 as f32;
            let mut filled = false;
            for (x, y) in [(0.0, 20.0), (W as f32, 20.0), (0.0, H as f32), (W as f32, H as f32)] {
                let [px, py, far] = cam.project([x, y, level::DEEP]);
                assert!(px.abs() <= 0.985 && py.abs() <= room && far > 20.0, "{size:?}: {px} {py} {far}");
                filled |= px.abs() > 0.95 || py.abs() > room - 0.05;
            }
            assert!(filled, "{size:?} leaves room unused");
        }
    }

    #[test]
    fn right_is_right_and_up_is_up() {
        let ahead = Camera::new([0.0, 0.0, 50.0], 0.0, 0.0, 0.5, 1.0, 1.0);
        let [x, y, far] = ahead.project([5.0, -5.0, 0.0]);
        assert!(x > 0.0 && y > 0.0 && (far - 50.0).abs() < 0.01);
        // Looking right along a girder, its ladders are on the left.
        let along = Camera::new([0.0; 3], PI / 2.0, 0.0, 0.5, 1.0, 1.0);
        let [x, _, far] = along.project([30.0, 0.0, LADDER_Z]);
        assert!(x < 0.0 && (far - 30.0).abs() < 0.01);
    }

    #[test]
    fn people_turn_the_way_they_face() {
        let front = axes(PI / 2.0, 0.0)[2];
        assert!((front[0] - 1.0).abs() < 1e-5, "right is {front:?}");
        // A quarter turn clockwise puts his feet on the left.
        assert!((axes(0.0, PI / 2.0)[1][0] + 1.0).abs() < 1e-5);
    }

    #[test]
    fn tiles_start_at_the_top_right() {
        assert_eq!((place(0), place(COLS - 1), place(COLS)), (29 * 32, 2 * 32, 29 * 32 + 1));
    }
}
