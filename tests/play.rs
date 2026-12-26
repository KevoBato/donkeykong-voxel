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
            game.set_level_kind(kind as u8);
            game.tick(0);
            if game.in_play() && game.world().level_kind() == kind as u8 {
                break;
            }
        }
        (0..90).for_each(|_| game.tick(0));
        assert_eq!(usize::from(game.world().level_kind()), kind);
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
    for (place, lives) in LIVES.iter().enumerate() {
        game.restart();
        game.set_rules(place, 0);
        start(&mut game, 1);
        (0..60).for_each(|_| game.tick(0));
        assert_eq!(game.world().lives(), *lives);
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
#[ignore = "needs roms/dkong.zip"]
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
        if phone.game().in_play() {
            break;
        }
        touch(&mut phone, 0, (0.0, 0.0), None, 1);
    }
    touch(&mut phone, 0, (0.0, 0.0), None, 30);
    let from = phone.game().world().mario().0;
    touch(&mut phone, 0, (1.0, 0.0), None, 20);
    assert!(phone.game().world().mario().0 > from + 10, "the stick walks");
    touch(&mut phone, pad::A, (0.0, 0.0), None, 4);
    assert!(phone.game().world().jumping(), "the button jumps");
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
