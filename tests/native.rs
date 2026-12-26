//! Checks the game against the original program, tick by tick. Needs
//! `roms/dkong.zip` and the recompiled original in `core/gen`:
//! `cargo test --release --features check -- --include-ignored`
#![cfg(feature = "check")]
use donkeykong_voxel::game::{self, Game, LIVES};
use donkeykong_voxel::native::{Input, World};
use donkeykong_voxel::rom::Roms;
use std::path::Path;

/// A made-up player, a different one for each `seed`.
struct Player {
    seed: u32,
    held: u8,
    left: u32,
}

impl Player {
    fn new(seed: u32) -> Self {
        Self { seed: seed.wrapping_mul(0x9E37_79B9) | 1, held: 0, left: 0 }
    }

    fn roll(&mut self) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed
    }

    fn buttons(&mut self, t: u32, playing: bool, two: bool) -> u8 {
        if !playing {
            return match t % 200 {
                0..=7 => game::COIN,
                30..=37 if two => game::COIN,
                100..=107 => if two { game::START2 } else { game::START1 },
                _ => 0,
            };
        }
        if self.left == 0 {
            let r = self.roll();
            self.left = 4 + r % 60;
            use game::{DOWN, JUMP, LEFT, RIGHT, UP};
            self.held = [RIGHT, LEFT, UP, DOWN, RIGHT | JUMP, LEFT | JUMP, JUMP, UP][(r >> 8) as usize % 8];
        }
        self.left -= 1;
        self.held
    }
}

/// Where "1UP" and "2UP" are.
const HEADER: [u16; 6] = [0x7740, 0x7720, 0x7700, 0x74E0, 0x74C0, 0x74A0];

fn input(held: u8) -> Input {
    let on = |b: u8| held & b != 0;
    Input { stick: held & 28 | u8::from(on(game::RIGHT)) | u8::from(on(game::LEFT)) << 1, start1: on(game::START1), start2: on(game::START2), coin: on(game::COIN) }
}

#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn it_plays_as_the_original_does() {
    let roms = Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/dkong.zip")).unwrap();
    let number = |name: &str, usual: u32| std::env::var(name).map_or(usual, |v| v.parse().unwrap());
    let (from, seeds, ticks) = (number("SEED", 0), number("SEEDS", 10), number("TICKS", 40_000));
    let mut compared = 0u64;
    for seed in from..from + seeds {
        let mut original = Game::recompiled(&roms, seed as usize % 4, 0);
        let mut ours = World::new(&roms.0[..0x4000], LIVES[seed as usize % 4].0, 7000);
        let mut player = Player::new(seed + 1);
        let (mut late, mut kinds, mut due, mut blink_missed, mut skipped) = (0, [0u32; 5], None, false, false);
        for t in 0..ticks {
            let playing = original.peek(0x6005) == 3;
            // The first plays no game at all, and sees the title and demo.
            let held = if seed == 0 { 0 } else { player.buttons(t, playing, seed % 3 == 2) };
            let kind = seed % 5;
            if kind != 0 && playing && original.peek(0x600A) == 8 {
                original.set_level_kind(kind as u8);
                ours.set_level_kind(kind as u8);
            }
            // It takes no notice of a tick that starts while it is still busy.
            if original.is_ready() {
                ours.spin = original.peek(0x6019);
                due = Some(held);
            }
            original.tick(held);
            if !original.is_ready() {
                late += 1;
                continue;
            }
            if let Some(held) = due.take() {
                ours.act(input(held));
                // This counts each time it had time for the rest.
                if ours.as_memory().iter().any(|(at, v)| *at == 0x6384 && *v != original.peek(*at)) {
                    ours.tidy();
                } else {
                    skipped = true;
                }
            }
            // Short of time, it can also miss a blink of "1UP".
            if original.peek(0x601A) & 15 == 0 {
                blink_missed = original.peek(0x60B0) != original.peek(0x60B1) || original.peek(0x6383) != original.peek(0x601A);
            }
            blink_missed |= std::mem::take(&mut skipped);
            // Or finish a blink that the next tick broke into.
            blink_missed |= original.peek(0x601A) & 15 == 15;
            let done = original.peek(0x6005) != 0 && original.peek(0x60B0) == original.peek(0x60B1) && original.peek(0x6383) == original.peek(0x601A);
            if !done {
                late += 1;
                continue;
            }
            compared += 1;
            if original.peek(0x600A) == 12 {
                kinds[usize::from(original.peek(0x6227))] += 1;
            }
            let mut wrong: Vec<_> = ours.as_memory().into_iter().filter(|(at, v)| original.peek(*at) != *v && !(blink_missed && HEADER.contains(at))).collect();
            if !wrong.is_empty() {
                // The screen last: it only shows what else went wrong.
                wrong.sort_by_key(|(at, _)| *at >= 0x7000);
                let list: Vec<_> = wrong.iter().take(24).map(|(at, v)| format!("{at:04X}: {v:02X} for {:02X}", original.peek(*at))).collect();
                panic!(
                    "seed {seed} tick {t} mode {} step {} level {}, late {late}: {} wrong\n{}",
                    original.peek(0x6005), original.peek(0x600A), original.peek(0x6227), wrong.len(), list.join("\n"),
                );
            }
        }
        println!("seed {seed}: ticks played on each kind of level {:?}, {late} not compared", &kinds[1..]);
    }
    println!("{compared} ticks the same");
}
