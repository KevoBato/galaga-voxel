//! Plays the real game. Needs `roms/galaga.zip`:
//! `cargo test --release -- --include-ignored`
use galaga_voxel::game::*;
use galaga_voxel::rom::Roms;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

/// The core can only run one game at a time.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn roms() -> Roms {
    Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/galaga.zip")).unwrap()
}

fn shot(game: &mut Game, name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    let px = game.picture().iter().map(|p| p | 0xFF00_0000).collect();
    std::fs::write(dir.join(name), galaga_voxel::png::encode(&galaga_voxel::png::Image { w: W, h: H, px })).unwrap();
}

fn start(game: &mut Game, players: u8) {
    let mut starter = Starter::new(players);
    while let Some(held) = starter.step(game.playing()) {
        game.tick(held);
    }
    assert!(game.playing(), "the game did not start");
}

/// Buttons for a tick of a made-up player who sweeps and fires. The C check
/// in `core/fingerprint.c` has the same one.
fn script(t: u32) -> u8 {
    let coin = if (1500..1508).contains(&t) { COIN } else { 0 };
    let begin = if (1600..1608).contains(&t) { START1 } else { 0 };
    if t < 1700 {
        return coin | begin;
    }
    let way = if t / 70 % 2 == 0 { LEFT } else { RIGHT };
    way | if t % 8 < 4 { FIRE } else { 0 }
}

/// Memory, picture and sound of every tick, in one number each.
#[test]
#[ignore = "needs roms/galaga.zip"]
fn fingerprint() {
    let _alone = alone();
    let mut game = Game::power_on(&roms(), 1, 0);
    let (mut memory, mut picture, mut sound) = (0xcbf29ce484222325u64, 0xcbf29ce484222325u64, 0xcbf29ce484222325u64);
    let mix = |h: &mut u64, v: u64| *h = (*h ^ v).wrapping_mul(0x100000001b3);
    let mut heard = Vec::new();
    let began = std::time::Instant::now();
    for t in 0..12_000 {
        game.tick(script(t));
        (0x8000..0xA000).for_each(|at| mix(&mut memory, u64::from(game.peek(at))));
        heard.extend(game.sound().iter().flat_map(|s| s.to_le_bytes()));
        game.sound().iter().for_each(|s| mix(&mut sound, u64::from(*s as u16)));
        game.picture().iter().for_each(|p| mix(&mut picture, u64::from(*p)));
    }
    assert_eq!(game.lost_at(), None);
    if let Ok(file) = std::env::var("SOUND_FILE") {
        std::fs::write(file, heard).unwrap();
    }
    // Changed once, with the 06xx's read line (core/README.md): the same up to
    // the first game over, which used to leave false credits.
    assert_eq!((memory, picture, sound), (0x380078e61f04ccbf, 0x044dcaca38a7201b, 0xdb03dd3542202307));
    println!("memory {memory:016x} picture {picture:016x} sound {sound:016x} in {:?}", began.elapsed());
}

#[test]
#[ignore = "needs roms/galaga.zip"]
fn a_game_starts_and_plays() {
    let _alone = alone();
    let began = std::time::Instant::now();
    let mut game = Game::new(&roms(), 1, 0);
    println!("title after {:?}", began.elapsed());
    assert!(!game.playing());
    for _ in 0..300 {
        game.tick(0);
    }
    shot(&mut game, "title.png");
    start(&mut game, 1);
    let mut heard = 0;
    for t in 0..1500 {
        game.tick(script(1700 + t));
        heard += usize::from(game.sound().iter().any(|s| s.abs() > 500));
        if t == 700 {
            shot(&mut game, "playing.png");
        }
    }
    shot(&mut game, "later.png");
    assert!(heard > 500, "sound in only {heard} ticks");
    assert_eq!(game.lost_at(), None);
}

#[test]
#[ignore = "needs roms/galaga.zip"]
fn lives_two_players_restart_and_scores_work() {
    let _alone = alone();
    let mut game = Game::new(&roms(), 1, 0);
    for (place, (lives, _)) in LIVES.iter().enumerate() {
        game.set_switches(place, 0);
        assert!(game.is_stale());
        game.restart();
        start(&mut game, 1);
        (0..400).for_each(|_| game.tick(0));
        let spare = game.peek(0x9820);
        assert_eq!(spare + 1, *lives);
    }
    let mut table = game.scores();
    table[..6].copy_from_slice(&[0, 9, 8, 7, 6, 5]);
    game.set_scores(&table);
    game.restart();
    assert_eq!(game.scores(), table);
    start(&mut game, 2);
}


#[test]
#[ignore = "needs roms/galaga.zip"]
fn the_menu_draws_over_the_game() {
    use galaga_voxel::{display::Scaler, menu::Menu, png, settings::Settings};
    let _alone = alone();
    let mut game = Game::new(&roms(), 1, 0);
    start(&mut game, 1);
    (0..700).for_each(|t| game.tick(script(1700 + t)));
    let (mut scaler, mut menu) = (Scaler::default(), Menu::default());
    menu.open();
    let (w, h) = (1280, 720);
    let out = scaler.fit(game.picture(), w, h);
    let bright = |px: &[u32]| px.iter().filter(|p| **p == 0xFFDE00).count();
    let before = bright(out);
    menu.draw(&Settings::default(), Some("XBOX"), &game, out, w, h);
    assert!(bright(out) > before + 100);
    let px = out.iter().map(|p| p | 0xFF00_0000).collect();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("screenshots");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("menu.png"), png::encode(&png::Image { w, h, px })).unwrap();
    let began = std::time::Instant::now();
    for _ in 0..50 {
        scaler.fit(game.picture(), 3840, 2160);
    }
    println!("4K scaling takes {:?} a picture", began.elapsed() / 50);
}

/// Buttons used to be read as credits after some game overs, by chance of timing.
#[test]
#[ignore = "needs roms/galaga.zip"]
fn no_credits_appear_when_a_game_ends() {
    let _alone = alone();
    let mut game = Game::new(&roms(), 0, 0);
    for round in 0..40 {
        start(&mut game, 1);
        let mut t = 0;
        while game.playing() {
            game.tick(if t % (7 + round) < 4 { FIRE } else { 0 });
            t += 1;
            assert!(t < 20_000, "round {round} never ended");
        }
        for _ in 0..30 {
            game.tick(0);
            assert_eq!((game.peek(0x99B5), game.peek(0x99B8)), (0, 0), "credits after round {round}");
        }
    }
}

#[test]
#[ignore = "needs roms/galaga.zip"]
fn firing_on_after_a_game_does_not_start_another() {
    use galaga_voxel::{mobile::{Input, Phone}, pad};
    let _alone = alone();
    let folder = std::env::temp_dir().join("galaga-voxel-test");
    std::fs::create_dir_all(&folder).unwrap();
    let mut phone = Phone::new(&roms(), &folder);
    let mut step = |fire: bool| {
        let mut input = Input::default();
        input.pad.buttons = if fire { pad::A } else { 0 };
        phone.update(&input, 1.0 / 60.0, (828, 1792));
        (phone.playing(), phone.game().peek(0x99B8))
    };
    for _ in 0..3 {
        step(true);
        assert!((0..600).any(|_| step(false).0), "fire did not start a game");
        let mut t = 0;
        while step(t % 9 < 4).0 {
            t += 1;
            assert!(t < 20_000);
        }
        // Still firing for a second, then letting go.
        for t in 0..60 {
            assert_eq!(step(t % 9 < 4), (false, 0));
        }
        for _ in 0..120 {
            assert_eq!(step(false), (false, 0));
        }
    }
}
