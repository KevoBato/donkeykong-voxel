//! Checks the original's recompiled programs, which the game is checked
//! against, with interpreters. Needs `roms/dkong.zip` and `core/gen`.
#![cfg(feature = "check")]
use donkeykong_voxel::game::*;
use donkeykong_voxel::original::Original;
use donkeykong_voxel::rom::Roms;
use std::path::Path;

fn roms() -> Roms {
    Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/dkong.zip")).unwrap()
}

/// A made-up player, a different one for each `seed`, who puts in a coin
/// whenever the game is over.
struct Player {
    seed: u32,
    held: u8,
    left: u32,
}

impl Player {
    fn new(seed: u32) -> Self {
        Self { seed: seed.wrapping_mul(0x9E37_79B9) | 1, held: 0, left: 0 }
    }

    fn buttons(&mut self, t: u32, playing: bool) -> u8 {
        if !playing {
            return match t % 200 {
                0..=7 => COIN,
                100..=107 => START1,
                _ => 0,
            };
        }
        if self.left == 0 {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            self.left = 4 + self.seed % 60;
            self.held = [RIGHT, LEFT, UP, DOWN, RIGHT | JUMP, LEFT | JUMP, JUMP, UP][(self.seed >> 8) as usize % 8];
        }
        self.left -= 1;
        self.held
    }
}

/// The recompiled program and the interpreter, side by side: the same
/// registers and time after every block, and the same memory after every tick.
#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn the_recompiled_program_matches_the_interpreter() {
    assert!(Original::is_recompiled(), "run tools/recompile.py first");
    let roms = roms();
    let (mut blocks, mut gaps) = (0u64, 0);
    for seed in 0..6u32 {
        let mut ours = Original::recompiled(&roms, seed as usize % 4, 0);
        let mut theirs = Original::interpreted(&roms, seed as usize % 4, 0);
        let mut player = Player::new(seed + 1);
        for t in 0..20_000u32 {
            let held = player.buttons(t, ours.playing());
            // The four kinds of level, which this player would never reach.
            if seed >= 2 && ours.peek(0x6005) == 3 && ours.peek(0x600A) == 8 {
                for g in [&mut ours, &mut theirs] {
                    g.set_level_kind((seed - 1).min(4) as u8);
                }
            }
            ours.begin(held);
            theirs.begin(held);
            let end = u64::from(t + 1) * 50_688;
            while ours.cycles() < end {
                let from = ours.processor().pc;
                let to = ours.cycles() + 1;
                ours.run_to(to);
                theirs.run_to(ours.cycles());
                blocks += 1;
                let (mut a, mut b) = (ours.processor(), theirs.processor());
                (a.r, b.r) = (0, 0);
                assert_eq!((ours.cycles(), a), (theirs.cycles(), b), "seed {seed} tick {t}, from {from:04X}");
            }
            for at in (0x6000..0x6C00).chain(0x7000..0x7800) {
                assert_eq!(ours.peek(at), theirs.peek(at), "seed {seed} tick {t}, memory {at:04X}");
            }
        }
        gaps += ours.gaps().0;
        println!("seed {seed}: level kind {}, last gap {:04X}", ours.peek(0x6227), ours.gaps().1);
    }
    println!("{blocks} blocks the same");
    assert_eq!(gaps, 0, "instructions the recompiled program lacks");
}

/// The two sound programs side by side, while games are played and while every
/// sound the board can be asked for is, alone and cut short by others.
#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn the_recompiled_sound_matches_the_interpreter() {
    assert!(Original::is_recompiled(), "run tools/recompile.py first");
    let roms = roms();
    let (mut samples, mut instructions) = (0u64, std::collections::HashSet::new());
    for seed in 0..12u32 {
        let mut ours = Original::recompiled(&roms, 0, 0);
        let mut theirs = Original::sound_interpreted(&roms, 0, 0);
        let (mut player, mut asks) = (Player::new(seed + 1), Player::new(seed + 100));
        for t in 0..20_000u32 {
            let held = player.buttons(t, ours.playing());
            if (2..6).contains(&seed) && ours.peek(0x6005) == 3 && ours.peek(0x600A) == 8 {
                for g in [&mut ours, &mut theirs] {
                    g.set_level_kind((seed - 1) as u8);
                }
            }
            // From the seventh on, the board is asked for sounds at random as well.
            if seed >= 6 && t % (8 << (seed - 6)) == 0 {
                asks.buttons(t, true);
                asks.left = 0;
                let r = asks.seed;
                let (at, value) = [(0x7C00, r as u8 & 15), (0x7D00 + (r >> 4 & 7) as u16, (r >> 7) as u8 & 1), (0x7D80, (r >> 7) as u8 & 1)]
                    [(r >> 9) as usize % 3];
                ours.write_board(at, value);
                theirs.write_board(at, value);
            }
            ours.tick(held);
            theirs.tick(held);
            assert!(ours.sound() == theirs.sound(), "seed {seed} tick {t}");
            assert!(ours.sound_state() == theirs.sound_state(), "seed {seed} tick {t}: the sound processor differs");
            samples += ours.sound().len() as u64;
            // Its place in the program comes after its 64 bytes of memory.
            instructions.insert(u16::from_ne_bytes([ours.sound_state()[64], ours.sound_state()[65]]));
        }
        assert_eq!(ours.gaps().0, 0);
    }
    println!("{samples} samples the same, stopping at {} different places", instructions.len());
}
