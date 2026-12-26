//! Plays the real game. Needs `roms/dkong.zip`:
//! `cargo test --release -- --include-ignored`
use donkeykong_voxel::game::*;
use donkeykong_voxel::png;
use donkeykong_voxel::rom::Roms;
use std::path::Path;

fn roms() -> Roms {
    Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/dkong.zip")).unwrap()
}

fn save(name: &str, w: usize, h: usize, px: &[u32]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    let px = px.iter().map(|p| p | 0xFF00_0000).collect();
    std::fs::write(dir.join(name), png::encode(&png::Image { w, h, px })).unwrap();
}

fn shot(game: &mut Game, name: &str) {
    save(name, W, H, &game.picture().to_vec());
}

fn start(game: &mut Game, players: u8) {
    let mut starter = Starter::new(players);
    while let Some(held) = starter.step(game.playing()) {
        game.tick(held);
    }
    assert!(game.playing(), "the game did not start");
}

#[cfg(feature = "check")]
/// A made-up player, a different one for each `seed`, who puts in a coin
/// whenever the game is over.
struct Player {
    seed: u32,
    held: u8,
    left: u32,
}

#[cfg(feature = "check")]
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
#[cfg(feature = "check")]
#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn the_recompiled_program_matches_the_interpreter() {
    assert!(Game::is_recompiled(), "run tools/recompile.py first");
    let roms = roms();
    let (mut blocks, mut gaps) = (0u64, 0);
    for seed in 0..6u32 {
        let mut ours = Game::recompiled(&roms, seed as usize % 4, 0);
        let mut theirs = Game::interpreted(&roms, seed as usize % 4, 0);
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
#[cfg(feature = "check")]
#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn the_recompiled_sound_matches_the_interpreter() {
    assert!(Game::is_recompiled(), "run tools/recompile.py first");
    let roms = roms();
    let (mut samples, mut instructions) = (0u64, std::collections::HashSet::new());
    for seed in 0..12u32 {
        let mut ours = Game::recompiled(&roms, 0, 0);
        let mut theirs = Game::sound_interpreted(&roms, 0, 0);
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

#[test]
#[ignore = "needs roms/dkong.zip"]
fn a_game_starts_and_plays() {
    let began = std::time::Instant::now();
    let mut game = Game::new(&roms(), 0, 0);
    println!("title after {:?}", began.elapsed());
    for _ in 0..200 {
        game.tick(0);
    }
    shot(&mut game, "title.png");
    start(&mut game, 1);
    let (mut heard, mut samples, mut sound) = (0, 0, Vec::new());
    let began = std::time::Instant::now();
    for t in 0..2400 {
        game.tick(if t > 1000 && t % 90 < 20 { RIGHT | JUMP } else if t > 1000 { RIGHT } else { 0 });
        samples += game.sound().len();
        heard += usize::from(game.sound().iter().any(|s| s.abs() > 500));
        sound.extend(game.sound().iter().flat_map(|s| s.to_le_bytes()));
        for at in [100, 500, 900, 1100, 1300, 1700] {
            if t == at {
                shot(&mut game, &format!("play-{at}.png"));
            }
        }
    }
    println!("2400 ticks in {:?}, sound in {heard}, {samples} samples", began.elapsed());
    assert!((samples as i64 - 2400 * SAMPLES as i64).abs() < 20, "{samples} samples");
    assert!(heard > 500, "sound in only {heard} ticks");
    if let Ok(file) = std::env::var("SOUND_FILE") {
        std::fs::write(file, sound).unwrap();
    }
}

#[test]
#[ignore = "needs roms/dkong.zip"]
fn all_four_levels_are_drawn() {
    let mut all = vec![0; W * 4 * H];
    for kind in 1..=4usize {
        let mut game = Game::new(&roms(), 0, 0);
        start(&mut game, 1);
        for _ in 0..1500 {
            if game.peek(0x600A) == 8 {
                game.set_level_kind(kind as u8);
            }
            game.tick(0);
            if game.peek(0x600A) == 12 && game.peek(0x6227) == kind as u8 {
                break;
            }
        }
        (0..90).for_each(|_| game.tick(0));
        assert_eq!(usize::from(game.peek(0x6227)), kind);
        for (y, line) in game.picture().chunks(W).enumerate() {
            all[(y * 4 + kind - 1) * W..][..W].copy_from_slice(line);
        }
    }
    save("levels.png", W * 4, H, &all);
}

#[test]
#[ignore = "needs roms/dkong.zip"]
fn lives_two_players_restart_and_scores_work() {
    let mut game = Game::new(&roms(), 0, 0);
    for (place, (lives, _)) in LIVES.iter().enumerate() {
        game.set_switches(place, 0);
        assert!(game.is_stale());
        game.restart();
        start(&mut game, 1);
        (0..60).for_each(|_| game.tick(0));
        assert_eq!(game.peek(0x6228), *lives);
    }
    let mut table = game.scores();
    println!("{table:02X?}");
    // The top score becomes 987,650, written out and as a number.
    table[7..13].copy_from_slice(&[9, 8, 7, 6, 5, 0]);
    table[0x1D..0x20].copy_from_slice(&[0x50, 0x76, 0x98]);
    game.set_scores(&table);
    game.restart();
    assert_eq!(game.scores(), table);
    (0..200).for_each(|_| game.tick(0));
    shot(&mut game, "scores.png");
    start(&mut game, 2);
    (0..60).for_each(|_| game.tick(0));
    shot(&mut game, "two-players.png");
}

#[test]
#[ignore = "needs roms/dkong.zip"]
fn the_menu_draws_over_the_game() {
    use donkeykong_voxel::{display::Scaler, menu::Menu, settings::Settings};
    let mut game = Game::new(&roms(), 0, 0);
    start(&mut game, 1);
    (0..1200).for_each(|_| game.tick(0));
    let (mut scaler, mut menu) = (Scaler::default(), Menu::default());
    menu.open();
    let (w, h) = (1280, 720);
    let out = scaler.fit(game.picture(), w, h);
    menu.draw(&Settings::default(), Some("XBOX"), &game, out, w, h);
    assert!(out.iter().filter(|p| **p == 0xFFDE00).count() > 100);
    save("menu.png", w, h, out);
}

/// Plays with touches, as the iPhone app passes them on.
#[test]
#[ignore = "needs roms/dkong.zip and core/gen"]
fn a_phone_plays_with_touches() {
    use donkeykong_voxel::{mobile::{Input, Phone}, pad::{self, PadState}, settings::View};
    let folder = std::env::temp_dir().join(format!("donkeykong-phone-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut phone = Phone::new(&roms(), &folder);
    let touch = |phone: &mut Phone, buttons: u32, stick: (f32, f32), tap: Option<(i32, i32)>, frames: u32| {
        for i in 0..frames {
            let pad = PadState { buttons, left: stick, ..PadState::default() };
            phone.update(&Input { pad, tap: tap.filter(|_| i == 0), margin: 0 }, 1.0 / 60.0, (828, 1064));
        }
    };
    touch(&mut phone, 0, (0.0, 0.0), None, 60);
    touch(&mut phone, pad::A, (0.0, 0.0), None, 3);
    touch(&mut phone, 0, (0.0, 0.0), None, 60);
    assert!(phone.playing(), "the jump button starts a game");
    // Past Kong's climb and "how high can you get".
    for _ in 0..2000 {
        if phone.game().peek(0x600A) == 12 {
            break;
        }
        touch(&mut phone, 0, (0.0, 0.0), None, 1);
    }
    touch(&mut phone, 0, (0.0, 0.0), None, 30);
    let from = phone.game().peek(0x6203);
    touch(&mut phone, 0, (1.0, 0.0), None, 20);
    assert!(phone.game().peek(0x6203) > from + 10, "the stick walks");
    touch(&mut phone, pad::A, (0.0, 0.0), None, 4);
    assert_eq!(phone.game().peek(0x6216), 1, "the button jumps");
    touch(&mut phone, 0, (0.0, 0.0), None, 60);
    // The menu stops the game; a tap beside it goes on.
    touch(&mut phone, pad::BACK, (0.0, 0.0), None, 1);
    assert!(phone.menu_open());
    touch(&mut phone, 0, (0.0, 0.0), Some((1, 1)), 1);
    assert!(!phone.menu_open());
    // Leaving the app pauses, and the view chosen is remembered.
    touch(&mut phone, pad::RB, (0.0, 0.0), None, 1);
    phone.pause();
    assert!(phone.menu_open());
    let kept = donkeykong_voxel::settings::Settings::load(&folder.join(donkeykong_voxel::settings::FILE));
    assert_eq!(kept.view, View::First);
    std::fs::remove_dir_all(&folder).unwrap();
}
