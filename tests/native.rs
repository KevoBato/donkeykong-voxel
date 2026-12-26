//! Checks the game against the original program, tick by tick. Needs
//! `roms/dkong.zip` and the recompiled original in `core/gen`:
//! `cargo test --release --features check -- --include-ignored`
#![cfg(feature = "check")]
use donkeykong_voxel::game::{self, H, LIVES, W};
use donkeykong_voxel::native::{art::Art, Input, Nudge, World};
use donkeykong_voxel::original::Original;
use donkeykong_voxel::rom::{self, Roms};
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
    let (mut compared, mut nudges, mut seen) = (0u64, 0, std::collections::BTreeSet::new());
    let art = Art::new(&roms.0[rom::ART]);
    let (mut picture, mut pictures) = (Vec::new(), 0);
    for seed in from..from + seeds {
        let mut original = Original::recompiled(&roms, seed as usize % 4, 0);
        let mut ours = World::new(&roms.0[rom::PROGRAM], LIVES[seed as usize % 4], 7000);
        let mut player = Player::new(seed + 1);
        let (mut late, mut kinds, mut due, mut blink_missed, mut skipped) = (0, [0u32; 5], None, false, false);
        for t in 0..ticks {
            let playing = original.peek(0x6005) == 3;
            // The first plays no game at all, and sees the title and demo.
            let held = if seed == 0 { 0 } else { player.buttons(t, playing, seed % 3 == 2) };
            let kind = if (100..200).contains(&seed) { 0 } else { seed % 5 };
            if kind != 0 && playing && original.peek(0x600A) == 8 {
                original.set_level_kind(kind as u8);
                ours.choose_level(kind as u8);
            }
            // From the hundredth on, something is changed now and then.
            let (step, level) = (original.peek(0x600A), original.peek(0x6227));
            if seed >= 100 && playing && due.is_none() && original.is_ready() {
                let r = player.roll();
                let [a, b, c, _] = r.to_le_bytes();
                let nudge = match step {
                    12 if c < 2 => Some(match r >> 28 {
                        0..=5 => Nudge::Mario(0x14 + a % 0xD8, 0x30 + b % 0xC0),
                        6 | 7 => Nudge::Mario(0x60 + a % 64, if level == 2 { 0x48 } else { 0x30 }),
                        8..=11 if level != 3 && original.peek(0x6680) == 1 => Nudge::Hammer,
                        12 => Nudge::BonusLeft(1 + a % 4),
                        13 if level == 4 => Nudge::RivetsLeft(1),
                        14 => Nudge::Thousands(a % 100),
                        _ => Nudge::Mario([0x4B, 0xB3][usize::from(a & 1)], [0x54, 0x7C, 0xA4, 0xCC][usize::from(b & 3)]),
                    }),
                    8 if a < 30 => Some(Nudge::Level(1 + b % 30)),
                    _ => None,
                };
                if let Some(n) = nudge {
                    ours.nudge(n);
                    for (at, v) in ours.nudged_memory(n) {
                        original.change(at, v);
                    }
                }
                nudges += u32::from(nudge.is_some());
            }
            seen.insert((original.peek(0x6005), step, level, original.peek(0x6388)));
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
            let done = original.peek(0x6005) != 0 && original.peek(0x60B0) == original.peek(0x60B1) && original.peek(0x6383) == original.peek(0x601A)
                // Not halfway through a task.
                && (0x02BD..0x037F).contains(&original.processor().pc);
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
            if t % 11 == 0 && !blink_missed {
                art.draw(&ours, &mut picture);
                // The original draws no more than 16 sprites in a column.
                let crowded = |x: usize| ours.shown.iter().filter(|s| (x + 256 + 23 - usize::from(s.x)) % 256 < 16).count() > 16;
                let theirs = original.picture().to_vec();
                let wrong = (0..W * H).filter(|i| picture[*i] != theirs[*i] && !crowded(i % W)).count();
                assert_eq!(wrong, 0, "seed {seed} tick {t}: pixels of the picture");
                pictures += 1;
            }
        }
        println!("seed {seed}: ticks played on each kind of level {:?}, {late} not compared", &kinds[1..]);
    }
    println!("{compared} ticks and {pictures} pictures the same with {nudges} changes; {} different scenes seen: {seen:?}", seen.len());
}
