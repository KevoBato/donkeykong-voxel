use std::ffi::c_void;

use super::{Dk, Original};
use crate::native::{tunes::Sound, Cues};
use crate::rom::Roms;
use crate::z80::{self, Bus, Z80};

const REGS: usize = 14;

extern "C" {
    fn dk_cpu_get(cpu: *const c_void, regs: *mut u16);
    fn dk_cpu_set(cpu: *mut c_void, regs: *const u16, cycles: u32);
    fn dk_cpu_read(cpu: *mut c_void, addr: u16) -> u8;
    fn dk_cpu_write(cpu: *mut c_void, addr: u16, value: u8);
    fn dk_begin(x: *mut Dk, in0: u8, in2: u8);
    fn dk_run(x: *mut Dk, until: u64);
    fn dk_cycles(x: *const Dk) -> u64;
    fn dk_ready(x: *const Dk) -> i32;
    fn dk_cpu(x: *mut Dk) -> *mut c_void;
    fn dk_next_sound(x: *mut Dk, out: *mut u8) -> i32;
    fn dk_ask_sound(x: *mut Dk, tune: i32, effects: i32, death: i32);
    fn dk_sound_state(x: *const Dk, at: *mut *const u8) -> usize;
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

impl Original {
    /// A machine just switched on, both of whose programs run in interpreters.
    pub fn interpreted(roms: &Roms, lives: usize, bonus: usize) -> Self {
        Self::power_on(roms, lives, bonus, Some(step), 3)
    }

    /// The same, but recompiled. What that lacks is interpreted, and counted in `gaps`.
    pub fn recompiled(roms: &Roms, lives: usize, bonus: usize) -> Self {
        Self::power_on(roms, lives, bonus, Some(step), 0)
    }

    /// The same, but with only the sound program interpreted.
    pub fn sound_interpreted(roms: &Roms, lives: usize, bonus: usize) -> Self {
        Self::power_on(roms, lives, bonus, Some(step), 2)
    }

    /// Writes to the board as the game's program would, to ask for sounds.
    pub fn write_board(&mut self, at: u16, value: u8) {
        unsafe { dk_cpu_write(dk_cpu(self.core.as_ptr()), at, value) }
    }

    /// The sound processor: its registers and memory.
    pub fn sound_state(&self) -> &[u8] {
        let mut at = std::ptr::null();
        unsafe {
            let size = dk_sound_state(self.core.as_ptr(), &mut at);
            std::slice::from_raw_parts(at, size)
        }
    }

    /// Asks the original sound program for sounds.
    pub fn ask_sound(&mut self, cues: &Cues) {
        let effects = cues.effects.iter().enumerate().map(|(i, on)| i32::from(*on) << i).sum();
        unsafe { dk_ask_sound(self.core.as_ptr(), i32::from(cues.tune), effects, i32::from(cues.death)) }
    }

    /// What it plays next.
    pub fn next_sound(&mut self, cues: &Cues) -> Sound {
        self.ask_sound(cues);
        let mut b = [0u8; 8];
        assert!(unsafe { dk_next_sound(self.core.as_ptr(), b.as_mut_ptr()) } != 0, "the sound program is stuck");
        match b[0] {
            0 => Sound::Rest,
            1 => Sound::Notes { first: u16::from_le_bytes([b[1], b[2]]), second: u16::from_le_bytes([b[3], b[4]]), fading: b[5] != 0, bright: b[6] != 0 },
            _ => Sound::Grain(b[1]),
        }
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

    /// Changes a byte of the machine's memory.
    pub fn change(&mut self, at: u16, value: u8) {
        self.poke(at, value);
    }

    /// Whether the last tick's work is done, so that the next can start.
    pub fn is_ready(&self) -> bool {
        unsafe { dk_ready(self.core.as_ptr()) != 0 }
    }

    pub fn processor(&mut self) -> Z80 {
        let mut regs = [0; REGS];
        unsafe { dk_cpu_get(dk_cpu(self.core.as_ptr()), regs.as_mut_ptr()) };
        unpack(&regs)
    }
}

#[test]
fn registers_survive_the_trip() {
    let regs = std::array::from_fn(|i| if i == 13 { 0b10101 } else { 0x1234 + i as u16 * 0x101 });
    assert_eq!(pack(&unpack(&regs)), regs);
}
