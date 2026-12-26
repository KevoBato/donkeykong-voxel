//! The arcade machine: the C core in `core/`, and what this game does
//! around it (high scores, putting in coins).
use std::ffi::c_void;
use std::ptr::NonNull;

use crate::rom::{Roms, SIZE};
use crate::z80::{self, Bus, Z80};

pub const W: usize = 224;
pub const H: usize = 256;
/// Samples a tick makes, give or take a few, and how many play a second.
pub const SAMPLES: usize = 792;
pub const SAMPLE_RATE: u32 = 48_000;

pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;
pub const JUMP: u8 = 16;
pub const COIN: u8 = 32;
pub const START1: u8 = 64;
pub const START2: u8 = 128;

/// The score table: five lines of 34 bytes, with each score written out for
/// the screen and once more as a number.
pub const SCORES: usize = 0xAA;
const LINE: usize = 0x22;
const SCORES_AT: u16 = 0x6100;
/// The top of the screen's HIGH SCORE, lowest digits first.
const TOP_SCORE_AT: u16 = 0x60B8;
/// Its first digit on the screen; the next ones are $20 lower each.
const TOP_SCORE_SHOWN_AT: u16 = 0x7641;
/// 1 for the title and demo, 2 with a coin in, 3 in a game.
const STATE_AT: u16 = 0x6005;
/// And the part of that: 12 while playing, 13 while Mario dies.
const STEP_AT: u16 = 0x600A;

#[repr(C)]
struct Dk {
    _private: [u8; 0],
}

const REGS: usize = 14;

extern "C" {
    fn dk_new(roms: *const u8, switches: u8, step: extern "C" fn(*mut c_void, u16) -> i32, interpret: i32) -> *mut Dk;
    fn dk_free(x: *mut Dk);
    fn dk_recompiled() -> i32;
    fn dk_restart(x: *mut Dk);
    fn dk_switches(x: *mut Dk, switches: u8);
    fn dk_frame(x: *mut Dk, in0: u8, in2: u8);
    fn dk_draw(x: *mut Dk) -> *const u32;
    fn dk_audio(x: *const Dk, out: *mut i16, most: i32) -> i32;
    fn dk_peek(x: *const Dk, addr: u16) -> u8;
    fn dk_poke(x: *mut Dk, addr: u16, value: u8);
    fn dk_tile(x: *const Dk, code: i32) -> *const u8;
    fn dk_tile_rgb(x: *const Dk, code: i32, place: i32, out: *mut u32);
    fn dk_sprite_rgb(x: *const Dk, code: i32, colour: i32, out: *mut u32);
    fn dk_colour(x: *const Dk, set: i32, pen: i32) -> u32;
    fn dk_latches(x: *const Dk) -> i32;
    fn dk_gaps(x: *const Dk, last: *mut u16) -> u64;
    fn dk_cpu_get(cpu: *const c_void, regs: *mut u16);
    fn dk_cpu_set(cpu: *mut c_void, regs: *const u16, cycles: u32);
    fn dk_cpu_read(cpu: *mut c_void, addr: u16) -> u8;
    fn dk_cpu_write(cpu: *mut c_void, addr: u16, value: u8);
    fn dk_begin(x: *mut Dk, in0: u8, in2: u8);
    fn dk_run(x: *mut Dk, until: u64);
    fn dk_cycles(x: *const Dk) -> u64;
    fn dk_cpu(x: *mut Dk) -> *mut c_void;
}

struct Board(*mut c_void);

// SAFETY: a `Board` is only made in `step`, from the pointer the core passed.
impl Bus for Board {
    fn read(&mut self, at: u16) -> u8 {
        unsafe { dk_cpu_read(self.0, at) }
    }
    fn write(&mut self, at: u16, value: u8) {
        unsafe { dk_cpu_write(self.0, at, value) }
    }
}

fn unpack(r: &[u16; REGS]) -> Z80 {
    let [af, bc, de, hl, af2, bc2, de2, hl2] = std::array::from_fn(|i| r[i].to_be_bytes());
    Z80 {
        a: af[0], f: af[1], b: bc[0], c: bc[1], d: de[0], e: de[1], h: hl[0], l: hl[1],
        a_alt: af2[0], f_alt: af2[1], b_alt: bc2[0], c_alt: bc2[1], d_alt: de2[0], e_alt: de2[1], h_alt: hl2[0], l_alt: hl2[1],
        ix: r[8], iy: r[9], sp: r[10], pc: r[11],
        i: (r[12] >> 8) as u8, r: r[12] as u8,
        iff1: r[13] & 1 != 0, iff2: r[13] & 2 != 0, halted: r[13] & 4 != 0, im: (r[13] >> 3) as u8,
    }
}

fn pack(c: &Z80) -> [u16; REGS] {
    let pair = |high: u8, low: u8| u16::from_be_bytes([high, low]);
    [
        pair(c.a, c.f), pair(c.b, c.c), pair(c.d, c.e), pair(c.h, c.l),
        pair(c.a_alt, c.f_alt), pair(c.b_alt, c.c_alt), pair(c.d_alt, c.e_alt), pair(c.h_alt, c.l_alt),
        c.ix, c.iy, c.sp, c.pc, pair(c.i, c.r),
        u16::from(c.iff1) | u16::from(c.iff2) << 1 | u16::from(c.halted) << 2 | u16::from(c.im) << 3,
    ]
}

/// Runs one instruction for the core.
extern "C" fn step(cpu: *mut c_void, _pc: u16) -> i32 {
    let mut regs = [0; REGS];
    // SAFETY: the core passes its own processor, and `regs` has room.
    unsafe { dk_cpu_get(cpu, regs.as_mut_ptr()) };
    let mut state = unpack(&regs);
    let Ok(cycles) = z80::step(&mut state, &mut Board(cpu)) else { return 0 };
    unsafe { dk_cpu_set(cpu, pack(&state).as_ptr(), cycles) };
    1
}

/// Lives, and the scores that win another, as the cabinet's switches give them.
pub const LIVES: [(u8, u8); 4] = [(3, 0), (4, 1), (5, 2), (6, 3)];
pub const BONUSES: [(u32, u8); 4] = [(7_000, 0), (10_000, 4), (15_000, 8), (20_000, 12)];

/// The cabinet's switches for places in `LIVES` and `BONUSES`: an upright
/// cabinet, one coin a game.
fn switches(lives: usize, bonus: usize) -> u8 {
    0x80 | LIVES[lives].1 | BONUSES[bonus].1
}

/// Which program runs the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// The recompiled one, if this was built with it.
    Recompiled,
    Interpreter,
}

pub struct Game {
    core: NonNull<Dk>,
    heard: Vec<i16>,
    /// The switches were changed since it was switched on, when it reads them.
    stale: bool,
}

// SAFETY: these are plain calls into the core. `core` is alive from
// `power_on` to `drop`, and the core keeps no state outside it.
impl Game {
    /// A machine just switched on.
    pub fn power_on(roms: &Roms, lives: usize, bonus: usize, engine: Engine) -> Self {
        assert_eq!(roms.0.len(), SIZE);
        let x = unsafe { dk_new(roms.0.as_ptr(), switches(lives, bonus), step, i32::from(engine == Engine::Interpreter)) };
        Self { core: NonNull::new(x).expect("enough memory for the game"), heard: Vec::new(), stale: false }
    }

    /// A machine at its title screen.
    pub fn new(roms: &Roms, lives: usize, bonus: usize) -> Self {
        let mut game = Self::power_on(roms, lives, bonus, Engine::Recompiled);
        game.start_up(None);
        game
    }

    /// Whether this was built with the recompiled program.
    pub fn is_recompiled() -> bool {
        unsafe { dk_recompiled() != 0 }
    }

    /// Runs until the first scores are in, then puts in the saved ones.
    fn start_up(&mut self, scores: Option<&[u8]>) {
        for _ in 0..600 {
            self.tick(0);
            if self.peek(STATE_AT) == 1 && good_table(&self.scores()) {
                break;
            }
        }
        if let Some(scores) = scores {
            self.set_scores(scores);
        }
    }

    /// Off and on again, to the title screen, with the scores kept.
    pub fn restart(&mut self) {
        let scores = self.scores();
        unsafe { dk_restart(self.core.as_ptr()) };
        self.stale = false;
        self.start_up(Some(&scores));
    }

    /// True when a restart is needed for the new lives and bonus.
    pub fn is_stale(&self) -> bool {
        self.stale
    }

    pub fn set_switches(&mut self, lives: usize, bonus: usize) {
        self.stale = true;
        unsafe { dk_switches(self.core.as_ptr(), switches(lives, bonus)) }
    }

    fn ports(buttons: u8) -> (u8, u8) {
        let press = |all: &[(u8, u8)]| all.iter().filter(|p| buttons & p.0 != 0).map(|p| p.1).sum();
        (press(&[(RIGHT, 1), (LEFT, 2), (UP, 4), (DOWN, 8), (JUMP, 16)]), press(&[(START1, 4), (START2, 8), (COIN, 128)]))
    }

    /// Runs one tick with these buttons held.
    pub fn tick(&mut self, buttons: u8) {
        let (in0, in2) = Self::ports(buttons);
        self.heard.resize(2048, 0);
        unsafe {
            dk_frame(self.core.as_ptr(), in0, in2);
            let n = dk_audio(self.core.as_ptr(), self.heard.as_mut_ptr(), 2048);
            self.heard.truncate(n as usize);
        }
    }

    /// The picture as it is now, `W` by `H`.
    pub fn picture(&mut self) -> &[u32] {
        unsafe { std::slice::from_raw_parts(dk_draw(self.core.as_ptr()), W * H) }
    }

    /// The sound the last tick made.
    pub fn sound(&self) -> &[i16] {
        &self.heard
    }

    /// A byte of the machine's memory: $6000-$6BFF, sprites $7000, tiles $7400.
    pub fn peek(&self, at: u16) -> u8 {
        unsafe { dk_peek(self.core.as_ptr(), at) }
    }

    /// Changes a byte of the machine's memory: for tests.
    pub fn poke(&mut self, at: u16, value: u8) {
        unsafe { dk_poke(self.core.as_ptr(), at, value) }
    }

    /// One of the 8 by 8 letters and marks: 0-9 from 0, A-Z from $11.
    pub fn letter(&self, code: u8) -> [[bool; 8]; 8] {
        let pens = self.tile_pens(code);
        std::array::from_fn(|y| std::array::from_fn(|x| pens[y * 8 + x] != 0))
    }

    /// Which of its palette's four colours each pixel of an upright tile has;
    /// 0 is empty.
    pub fn tile_pens(&self, code: u8) -> [u8; 64] {
        let pens = unsafe { std::slice::from_raw_parts(dk_tile(self.core.as_ptr(), i32::from(code)), 64) };
        // The screen is mounted on its side, and the game turns the picture round.
        std::array::from_fn(|i| pens[(7 - i % 8) * 8 + i / 8])
    }

    /// An 8 by 8 tile, upright and in the colours of its place in the
    /// picture's memory (from 0), 0 where empty.
    pub fn tile_picture(&self, code: u8, place: usize) -> [u32; 64] {
        assert!(place < 0x400);
        let mut out = [0; 64];
        unsafe { dk_tile_rgb(self.core.as_ptr(), i32::from(code), place as i32, out.as_mut_ptr()) };
        out
    }

    /// A 16 by 16 sprite, upright and not flipped, 0 where empty.
    pub fn sprite_picture(&self, code: u8, colour: u8) -> [u32; 256] {
        let mut out = [0; 256];
        unsafe { dk_sprite_rgb(self.core.as_ptr(), i32::from(code), i32::from(colour), out.as_mut_ptr()) };
        out
    }

    /// The three colours of one of the sprites' 16 sets.
    pub fn colours(&self, set: u8) -> [u32; 3] {
        std::array::from_fn(|i| unsafe { dk_colour(self.core.as_ptr(), i32::from(set), i as i32 + 1) })
    }

    /// Which of the four palettes is in use.
    pub fn palette(&self) -> u8 {
        (unsafe { dk_latches(self.core.as_ptr()) } & 3) as u8
    }

    /// Where the sprites shown now start.
    pub fn sprites_at(&self) -> u16 {
        0x7000 + if unsafe { dk_latches(self.core.as_ptr()) } & 4 != 0 { 0x200 } else { 0 }
    }

    /// Whether the picture is shown turned round, as it is for player one.
    pub fn flipped(&self) -> bool {
        unsafe { dk_latches(self.core.as_ptr()) & 8 != 0 }
    }

    /// How many instructions the recompiled program lacked, and where the last was.
    pub fn gaps(&self) -> (u64, u16) {
        let mut last = 0;
        (unsafe { dk_gaps(self.core.as_ptr(), &mut last) }, last)
    }

    pub fn playing(&self) -> bool {
        self.peek(STATE_AT) == 3
    }

    /// Whether Mario is being played, or dying.
    pub fn riding(&self) -> bool {
        self.playing() && matches!(self.peek(STEP_AT), 11..=13)
    }

    pub fn scores(&self) -> [u8; SCORES] {
        std::array::from_fn(|i| self.peek(SCORES_AT + i as u16))
    }

    /// Puts in a saved table, unless it is nonsense.
    pub fn set_scores(&mut self, table: &[u8]) {
        if !good_table(table) {
            return;
        }
        for (i, v) in table.iter().enumerate() {
            self.poke(SCORES_AT + i as u16, *v);
        }
        for i in 0..3 {
            self.poke(TOP_SCORE_AT + i as u16, table[LINE - 5 + i]);
        }
        for i in 0..6 {
            self.poke(TOP_SCORE_SHOWN_AT - 0x20 * i as u16, table[7 + i]);
        }
    }

    /// Makes the level about to be drawn this kind (1 girders, 2 pies, 3 lifts,
    /// 4 rivets): for tests.
    pub fn set_level_kind(&mut self, kind: u8) {
        self.poke(0x6227, kind);
    }

    /// Starts a tick for `run_to`, which goes on with it: for tests.
    pub fn begin(&mut self, buttons: u8) {
        let (in0, in2) = Self::ports(buttons);
        unsafe { dk_begin(self.core.as_ptr(), in0, in2) }
    }

    pub fn run_to(&mut self, cycles: u64) {
        unsafe { dk_run(self.core.as_ptr(), cycles) }
    }

    pub fn cycles(&self) -> u64 {
        unsafe { dk_cycles(self.core.as_ptr()) }
    }

    pub fn processor(&mut self) -> Z80 {
        let mut regs = [0; REGS];
        unsafe { dk_cpu_get(dk_cpu(self.core.as_ptr()), regs.as_mut_ptr()) };
        unpack(&regs)
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        unsafe { dk_free(self.core.as_ptr()) }
    }
}

/// Each line starts and ends with places in the picture's memory.
fn good_table(table: &[u8]) -> bool {
    let picture = |high: u8| (0x74..0x78).contains(&high);
    table.len() == SCORES && table.chunks(LINE).all(|l| picture(l[1]) && picture(l[LINE - 1]))
}

/// Puts in the coins and presses start, as a player would.
#[derive(Clone, Copy, Debug)]
pub struct Starter {
    players: u8,
    ticks: u32,
}

impl Starter {
    pub fn new(players: u8) -> Self {
        Self { players, ticks: 0 }
    }

    /// The buttons for this tick, or None once the game has begun (or, after
    /// ten seconds, given up).
    pub fn step(&mut self, playing: bool) -> Option<u8> {
        if playing || self.ticks > 600 {
            return None;
        }
        let t = self.ticks;
        self.ticks += 1;
        let coins = u32::from(self.players) * 30;
        Some(match t {
            _ if t < coins => if t % 30 < 8 { COIN } else { 0 },
            _ if t % 30 < 8 => if self.players > 1 { START2 } else { START1 },
            _ => 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_switches_are_the_cabinets_own() {
        assert_eq!(switches(0, 0), 0x80);
        assert_eq!(switches(3, 3), 0x8F);
    }

    #[test]
    fn registers_survive_the_trip() {
        let regs = std::array::from_fn(|i| if i == 13 { 0b10101 } else { 0x1234 + i as u16 * 0x101 });
        assert_eq!(pack(&unpack(&regs)), regs);
    }

    #[test]
    fn nonsense_scores_are_refused() {
        assert!(!good_table(&[0; SCORES]));
        assert!(!good_table(&[0x76; 10]));
    }
}
