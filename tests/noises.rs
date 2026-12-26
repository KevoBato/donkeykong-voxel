//! Compares the loudspeaker with a model of the original's circuits, by ear
//! and by numbers.
#![cfg(feature = "check")]
use donkeykong_voxel::original::Original;
use donkeykong_voxel::native::sound::Speaker;
use donkeykong_voxel::native::tunes::Book;
use donkeykong_voxel::native::Cues;
use donkeykong_voxel::rom::Roms;
use std::path::Path;

#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn it_sounds_as_the_original_does() {
    let roms = Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/dkong.zip")).unwrap();
    let book = Book::new(&roms.0[0x4000..0x5000]);
    let folder = std::env::var("SOUND_FOLDER").ok();
    // What is asked for, from which tick for how many.
    let effect = |i: usize, t: u32, from: u32, long: u32| i < 8 && (from..from + long).contains(&t);
    for (name, which) in [("walk", 0), ("leap", 1), ("stomp", 2), ("spring", 3), ("fall", 4), ("prize", 5), ("death", 8), ("girders", 9), ("win", 10), ("start", 11), ("roar", 12)] {
        let mut original = Original::recompiled(&roms, 0, 0);
        let mut ours = Speaker::default();
        let mut out = Vec::new();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for t in 0..360u32 {
            let mut cues = Cues::default();
            if let Some(e) = cues.effects.get_mut(which) {
                *e = effect(which, t, 120, 3) || which < 3 && effect(which, t, 200, 3);
            }
            cues.death = which == 8 && (120..123).contains(&t);
            if t >= 120 {
                cues.tune = match which { 9 => 8, 10 => 4, 11 => 1, 12 => 5, _ => 0 };
            }
            original.ask_sound(&cues);
            original.tick(0);
            ours.play(&book, &cues, &mut out);
            if t >= 118 {
                a.extend_from_slice(&out);
                b.extend_from_slice(original.sound());
            }
        }
        let loud = |x: &[i16]| x.chunks(2400).map(|c| (c.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / c.len() as f64).sqrt() as i32).take(30).collect::<Vec<_>>();
        println!("{name}\n  ours   {:?}\n  theirs {:?}", loud(&a), loud(&b));
        if let Some(folder) = &folder {
            for (who, x) in [("ours", &a), ("theirs", &b)] {
                std::fs::write(Path::new(folder).join(format!("{name}-{who}.raw")), x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
            }
        }
    }
}
