//! The arcade machine as it was: its own programs, recompiled or interpreted,
//! on a model of its board in C (`core/`). Only in the build that checks the
//! game against it (`--features check`), and in nothing anyone plays.
use std::ffi::c_void;
use std::ptr::NonNull;

use crate::rom::{Roms, SIZE};

mod check;

use crate::game::{good_table, COIN, DOWN, H, JUMP, LEFT, RIGHT, SCORES, START1, START2, UP, W};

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

/// Runs one instruction in the interpreter; None outside the build that checks.
type Step = Option<extern "C" fn(*mut c_void, u16) -> i32>;

extern "C" {
    fn dk_new(roms: *const u8, switches: u8, step: Step, interpret: i32) -> *mut Dk;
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
}

const LIVES: [u8; 4] = [0, 1, 2, 3];
const BONUSES: [u8; 4] = [0, 4, 8, 12];

/// The cabinet's switches for places in `LIVES` and `BONUSES`: an upright
/// cabinet, one coin a game.
fn switches(lives: usize, bonus: usize) -> u8 {
    0x80 | LIVES[lives] | BONUSES[bonus]
}

pub struct Original {
    core: NonNull<Dk>,
    heard: Vec<i16>,
    /// The switches were changed since it was switched on, when it reads them.
    stale: bool,
}

// SAFETY: these are plain calls into the core. `core` is alive from
// `power_on` to `drop`, and the core keeps no state outside it.
impl Original {
    /// A machine just switched on.
    fn power_on(roms: &Roms, lives: usize, bonus: usize, step: Step, interpret: i32) -> Self {
        assert_eq!(roms.0.len(), SIZE);
        let x = unsafe { dk_new(roms.0.as_ptr(), switches(lives, bonus), step, interpret) };
        Self { core: NonNull::new(x).expect("enough memory for the game"), heard: Vec::new(), stale: false }
    }

    /// A machine at its title screen.
    pub fn new(roms: &Roms, lives: usize, bonus: usize) -> Self {
        let mut game = Self::power_on(roms, lives, bonus, None, 0);
        game.start_up(None);
        game
    }

    /// Whether this was built with the recompiled programs. Without them there
    /// is no game to play.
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

    /// How often a program went where the recompiled one has nothing, and where last.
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
}

impl Drop for Original {
    fn drop(&mut self) {
        unsafe { dk_free(self.core.as_ptr()) }
    }
}
