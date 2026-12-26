//! Checks the tunes against the original sound program, beat by beat.
#![cfg(feature = "check")]
use donkeykong_voxel::original::Original;
use donkeykong_voxel::native::tunes::{Book, Player, Sound};
use donkeykong_voxel::native::Cues;
use donkeykong_voxel::rom::Roms;
use std::path::Path;

#[test]
#[ignore = "needs roms/dkong.zip"]
fn the_tunes_are_the_originals() {
    let roms = Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/dkong.zip")).unwrap();
    let book = Book::new(&roms.0[0x4000..0x5000]);
    let mut kinds = [0u32; 3];
    for seed in 0..400u32 {
        let mut original = Original::interpreted(&roms, 0, 0);
        let mut ours = Player::default();
        let mut cues = Cues::default();
        let mut r = seed.wrapping_mul(0x9E37_79B9) | 1;
        let mut roll = || {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            r >> 4
        };
        let mut last = Vec::new();
        // The first 16 play one tune each to its end; the rest mix everything.
        for beat in 0..20_000 {
            if seed < 16 {
                cues.tune = seed as u8;
            } else if roll() % (4 << (seed % 9)) == 0 {
                match roll() % 8 {
                    0 => cues.death = !cues.death,
                    1..=4 => cues.effects[3 + (roll() % 3) as usize] ^= true,
                    _ => cues.tune = (roll() % 16) as u8,
                }
            } else if roll() % 4 == 0 {
                (cues.death, cues.effects) = (false, [false; 8]);
            }
            let (a, b) = (ours.next(&book, &cues), original.next_sound(&cues));
            last.push((cues, a));
            if a != b {
                let from = last.len().saturating_sub(12);
                panic!("seed {seed} beat {beat}: {a:?} for {b:?}\n{:#?}", last[from..].iter().map(|l| format!("{l:?}")).collect::<Vec<_>>());
            }
            kinds[match a {
                Sound::Notes { .. } => 0,
                Sound::Rest => 1,
                Sound::Grain(_) => 2,
            }] += 1;
        }
    }
    println!("the same: {kinds:?} beats, pauses and grains");
}
