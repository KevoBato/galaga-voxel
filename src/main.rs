#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ask;

use std::path::Path;
use std::time::Instant;

use galaga_voxel::audio::Audio;
use galaga_voxel::display::{monitor_size, set_fullscreen, Scaler};
use galaga_voxel::frame_clock::{FrameCap, FrameClock};
use galaga_voxel::game::{self, Game, Starter, H, SCORES, W};
use galaga_voxel::gpu::Gpu;
use galaga_voxel::menu::{self, Action, Menu, Presses};
use galaga_voxel::pad::{self, PadState, Pads};
use galaga_voxel::rom::{self, Roms};
use galaga_voxel::scene::Scene;
use galaga_voxel::settings::{self, save, Settings, View};
use minifb::{Key, KeyRepeat, ScaleMode, Window, WindowOptions};

/// Ticks a changed score table must rest before it is saved.
const SCORES_REST: u32 = 120;

/// The menu keys held on the keyboard and controller.
fn menu_keys(window: &Window, pad: &PadState, dead_zone: f32) -> u32 {
    let key = |keys: &[Key]| keys.iter().any(|k| window.is_key_down(*k));
    let (x, y) = (pad.sideways(dead_zone), pad.upward(dead_zone));
    [
        (key(&[Key::Up, Key::W]) || y > 0, menu::UP),
        (key(&[Key::Down, Key::S]) || y < 0, menu::DOWN),
        (key(&[Key::Left, Key::A]) || x < 0, menu::LEFT),
        (key(&[Key::Right, Key::D]) || x > 0, menu::RIGHT),
        (key(&[Key::Enter, Key::Space]) || pad.held(pad::A), menu::CHOOSE),
        (key(&[Key::Backspace]) || pad.held(pad::B), menu::BACK),
        (key(&[Key::Escape]) || pad.held(pad::BACK), menu::TOGGLE),
    ]
    .into_iter()
    .filter(|k| k.0)
    .map(|k| k.1)
    .sum()
}

/// The cabinet's buttons held on the keyboard and controller.
fn game_buttons(window: &Window, pad: &PadState, dead_zone: f32) -> u8 {
    let key = |keys: &[Key]| keys.iter().any(|k| window.is_key_down(*k));
    let x = pad.sideways(dead_zone);
    [
        (key(&[Key::Left, Key::A]) || x < 0, game::LEFT),
        (key(&[Key::Right, Key::D]) || x > 0, game::RIGHT),
        (key(&[Key::Space, Key::Z, Key::LeftCtrl]) || pad.held(pad::A | pad::X | pad::RT), game::FIRE),
        (key(&[Key::Key5, Key::C]), game::COIN),
        (key(&[Key::Key1, Key::Enter]), game::START1),
        (key(&[Key::Key2]), game::START2),
    ]
    .into_iter()
    .filter(|k| k.0)
    .map(|k| k.1)
    .sum()
}

fn load_roms() -> Roms {
    rom::find().or_else(|why| ask::for_zip(why).ok_or(())).unwrap_or_else(|()| std::process::exit(1))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Input methods can swallow keys.
    #[cfg(target_os = "linux")]
    std::env::set_var("XMODIFIERS", "@im=none");
    // Before any window, so Windows doesn't rescale them.
    let monitor = monitor_size();
    let roms = load_roms();
    let home = rom::data();
    let (settings_file, scores_file) = (home.join(settings::FILE), home.join(settings::SCORES_FILE));
    let mut settings = Settings::load(&settings_file);
    settings.fullscreen |= args.iter().any(|a| a == "--fullscreen");
    for (flag, view) in [("--voxel", View::Voxel), ("--first", View::First), ("--third", View::Third)] {
        if args.iter().any(|a| a == flag) {
            settings.view = view;
        }
    }
    let mut game = Game::new(&roms, settings.lives, settings.difficulty);
    if let Ok(table) = std::fs::read(&scores_file) {
        game.set_scores(&table);
    }

    // The largest whole multiple that leaves room around it.
    let times = (monitor.1 * 9 / 10 / H).min(monitor.0 * 9 / 10 / W).max(1);
    let (w, h) = (W * times, H * times);
    let options = WindowOptions { resize: true, scale_mode: ScaleMode::Stretch, ..WindowOptions::default() };
    let mut window = Window::new("Galaga", w, h, options).expect("Could not open a window");
    window.set_position((monitor.0.saturating_sub(w) / 2) as isize, (monitor.1.saturating_sub(h) / 3) as isize);
    // FrameClock keeps the time.
    window.set_target_fps(0);
    let mut windowed = None;
    // Declared after the window, so it is closed first.
    let mut gpu = Gpu::new(&window).map_err(|e| eprintln!("galaga: only the classic view: {e}")).ok();
    if let Some(i) = args.iter().position(|a| a == "--shots") {
        let gpu = gpu.as_mut().expect("--shots needs the graphics card");
        return shots(&args[i + 1..], &mut game, gpu);
    }
    if let Some(i) = args.iter().position(|a| a == "--models") {
        let gpu = gpu.as_mut().expect("--models needs the graphics card");
        return save_models(Path::new(&args[i + 1]), &game, gpu);
    }
    if settings.fullscreen {
        set_fullscreen(window.get_window_handle().cast(), true, &mut windowed);
        window.set_cursor_visibility(false);
    }
    run(&mut window, gpu.as_mut(), &mut game, &mut settings, windowed, &settings_file, &scores_file, &args);
}

/// `--shots FOLDER WIDTH HEIGHT TICK... [first|third] [menu]` plays by itself from the start of a
/// game and saves the view at those ticks, for checking how it looks.
fn shots(args: &[String], game: &mut Game, gpu: &mut Gpu) {
    let number = |i: usize| args[i].parse::<usize>().expect("a number");
    let (w, h) = (number(1), number(2));
    let view = match args.iter().map(|a| a.as_str()).find(|a| ["first", "third"].contains(a)) {
        Some("first") => View::First,
        Some(_) => View::Third,
        None => View::Voxel,
    };
    let mut scene = Scene::new();
    let mut starter = Starter::new(1);
    while let Some(held) = starter.step(game.playing()) {
        game.tick(held);
        scene.tick(game, view);
    }
    let ticks: Vec<usize> = args[3..].iter().filter_map(|a| a.parse().ok()).collect();
    let last = ticks.iter().copied().max().unwrap_or(0);
    let mut slowest = std::time::Duration::ZERO;
    for t in 1..=last {
        let way = if t / 70 % 2 == 0 { game::LEFT } else { game::RIGHT };
        game.tick(way | if t % 8 < 4 { game::FIRE } else { 0 });
        scene.tick(game, view);
        let began = Instant::now();
        gpu.draw_scene(&scene.frame(0.5, (w, h), true));
        slowest = slowest.max(began.elapsed());
        if ticks.contains(&t) {
            // Once more with nothing left to wait for, to time all of it.
            gpu.read_back();
            let began = Instant::now();
            gpu.draw_scene(&scene.frame(0.5, (w, h), true));
            gpu.read_back();
            println!("tick {t}: drawn and copied back in {:?}", began.elapsed());
            if args.iter().any(|a| a == "menu") {
                let (mut menu, mut letters) = (Menu::default(), vec![0; w * h]);
                menu.open();
                menu.draw(&Settings::default(), None, game, &mut letters, w, h);
                gpu.draw_over(Some(&letters), 0.75);
            }
            let px = gpu.read_back().iter().map(|p| p | 0xFF00_0000).collect();
            let png = galaga_voxel::png::encode(&galaga_voxel::png::Image { w, h, px });
            save(&Path::new(&args[0]).join(format!("{view:?}-{t}.png").to_lowercase()), &png);
        }
    }
    println!("{}: slowest picture took {slowest:?} to ask for", gpu.name());
}

/// `--models FILE` saves a picture of every detailed model from several sides.
fn save_models(file: &Path, game: &Game, gpu: &mut Gpu) {
    use galaga_voxel::scene::{Frame, Solid};
    use galaga_voxel::{sculpt, voxel::Mesh};
    use std::sync::Arc;
    // Code and colour, as the arcade uses them.
    let rows = [
        (0x06, 9), (0x0E, 0), (0x0E, 1), (0x16, 2), (0x1E, 3), (0x56, 4), (0x5E, 5), (0x66, 6), (0x6E, 2), (0x70, 3), (0x7E, 7),
    ];
    // Wings, then how far it is turned: about its length, then tipped back.
    let views = [(0, 0.0f32, 0.0f32), (5, 0.0, 0.0), (0, 0.0, 0.8), (3, 0.7, 0.8), (0, 0.0, 1.4), (0, 1.5, 0.0)];
    let (cell, wide) = (190.0f32, views.len());
    let size = ((cell as usize) * wide, cell as usize * rows.len());
    let mut solids = Vec::new();
    for (row, (code, colour)) in rows.into_iter().enumerate() {
        let kind = sculpt::Kind::of(code).expect("a model");
        let (from, places) = kind.colours_at();
        let picture = game.sprite_picture(from, colour);
        let inks = places.map(|(x, y)| picture[y * 16 + x]);
        for (column, (pose, spin, tip)) in views.into_iter().enumerate() {
            let began = Instant::now();
            let corners = sculpt::model(kind, inks, pose);
            println!("{kind:?} {pose}: {} faces in {:?}", corners.len() / 60, began.elapsed());
            let ((s, c), (ts, tc)) = (spin.sin_cos(), tip.sin_cos());
            let axes = [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]].map(|[x, y, z]| [x, y * tc + z * ts, z * tc - y * ts]);
            let at = [column as f32 * 19.0 + 9.5, row as f32 * 19.0 + 9.5, 0.0];
            solids.push(Solid { mesh: Arc::new(Mesh::new(corners)), at, axes });
        }
    }
    let (w, h) = (wide as f32 * 19.0, rows.len() as f32 * 19.0);
    let camera = [[2.0 / w, 0.0, 0.0, -1.0], [0.0, -2.0 / h, 0.0, 1.0], [0.0, 0.0, -0.02, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let frame = Frame {
        size, camera, solids, eye: [w / 2.0, h / 2.0, 2000.0], sun: [-0.45, -0.5, 0.75], stars: vec![], beams: vec![],
        lights: vec![], glows: vec![], bars: Arc::new(vec![0; game::W * 32]), bar_scale: 1, radar: None,
    };
    gpu.draw_scene(&frame);
    let px = gpu.read_back().iter().map(|p| p | 0xFF00_0000).collect();
    save(file, &galaga_voxel::png::encode(&galaga_voxel::png::Image { w: size.0, h: size.1, px }));
}

#[allow(clippy::too_many_arguments)]
fn run(
    window: &mut Window, mut gpu: Option<&mut Gpu>, game: &mut Game, settings: &mut Settings,
    mut windowed: Option<galaga_voxel::display::Windowed>, settings_file: &Path, scores_file: &Path, args: &[String],
) {
    let audio = Audio::new();
    let pads = Pads::new();
    let mut clock = FrameClock::new(FrameCap::Fps(240.0), Instant::now());
    let (mut menu, mut presses) = (Menu::default(), Presses::default());
    let mut starter: Option<Starter> = None;
    let mut last_pad = PadState::default();
    let mut scaler = Scaler::default();
    let mut scene = Scene::new();
    // The menu's letters, for drawing over the voxel view.
    let mut letters: Vec<u32> = Vec::new();
    let mut saved = settings.clone();
    let mut table: [u8; SCORES] = game.scores();
    let mut table_rest = 0;
    // Keys that closed the menu must be let go before they reach the game.
    let mut wait_for_release = false;
    let mut last_frame = Instant::now();
    let mut last_size = (0, 0);
    // `--test-window N` closes by itself after N drawn pictures.
    let test = args.iter().position(|a| a == "--test-window").and_then(|i| args.get(i + 1)?.parse::<u32>().ok());
    let mut drawn = 0;

    #[cfg(target_os = "linux")]
    galaga_voxel::linux::quit_when_asked();
    while window.is_open() && test.is_none_or(|n| drawn < n) {
        #[cfg(target_os = "linux")]
        if galaga_voxel::linux::asked_to_quit() {
            break;
        }
        let dt = last_frame.elapsed().as_secs_f32();
        last_frame = Instant::now();
        // Controllers report to every program, so listen only when in front.
        let pad = if window.is_active() { pads.state() } else { PadState::default() };
        let dead_zone = settings.dead_zone as f32 / 100.0;
        let (was_open, playing, before) = (menu.is_open(), game.playing(), settings.clone());

        let mut pressed = presses.of(menu_keys(window, &pad, dead_zone), dt);
        if pad.held(pad::START) && !last_pad.held(pad::START) {
            if was_open || playing {
                pressed |= menu::TOGGLE;
            } else if starter.is_none() {
                starter = Some(Starter::new(1));
            }
        }
        // Pause if the controller is unplugged or its battery dies.
        if last_pad.kind.is_some() && pads.state().kind.is_none() && playing && !was_open {
            menu.open();
        }
        match menu.press(pressed, settings, playing) {
            Some(Action::NewGame(players)) => {
                game.restart();
                starter = Some(Starter::new(players));
            }
            Some(Action::Quit) => break,
            None => {}
        }
        if window.is_key_pressed(Key::F11, KeyRepeat::No) {
            settings.fullscreen = !settings.fullscreen;
        }
        for (key, view) in [(Key::F1, View::Classic), (Key::F3, View::Voxel), (Key::F4, View::First), (Key::F6, View::Third)] {
            if window.is_key_pressed(key, KeyRepeat::No) {
                settings.view = view;
            }
        }
        for (button, by) in [(pad::RB, 1), (pad::LB, -1)] {
            if pad.held(button) && !last_pad.held(button) {
                settings.view = settings.view.step(by);
            }
        }
        if window.is_key_pressed(Key::M, KeyRepeat::No) || (pad.held(pad::Y) && !last_pad.held(pad::Y)) {
            settings.radar = !settings.radar;
        }
        if gpu.is_none() {
            settings.view = View::Classic;
        }
        if settings.fullscreen != before.fullscreen {
            set_fullscreen(window.get_window_handle().cast(), settings.fullscreen, &mut windowed);
            window.set_cursor_visibility(!settings.fullscreen);
        }
        if (settings.lives, settings.difficulty) != (before.lives, before.difficulty) {
            game.set_switches(settings.lives, settings.difficulty);
        }
        if *settings != saved && !menu.is_open() {
            save(settings_file, settings.to_text().as_bytes());
            saved = settings.clone();
        }
        // The machine reads its switches only when switched on.
        if game.is_stale() && !menu.is_open() && !game.playing() {
            game.restart();
        }
        audio.set_volume(settings.volume, menu.is_open());
        wait_for_release |= was_open && !menu.is_open();

        let mut buttons = game_buttons(window, &pad, dead_zone);
        if wait_for_release {
            wait_for_release = buttons != 0;
            buttons = 0;
        }
        // The open menu pauses the game; its share of time is dropped.
        let due = clock.ticks_due(Instant::now());
        let ticks = if menu.is_open() { 0 } else { due };
        for _ in 0..ticks {
            let mut held = buttons;
            if let Some(start) = &mut starter {
                match start.step(game.playing()) {
                    Some(pressing) => held = pressing,
                    None => starter = None,
                }
            }
            game.tick(held);
            audio.push(game.sound());
            scene.tick(game, settings.view);
            let now = game.scores();
            table_rest = if now == table { 0 } else { table_rest + 1 };
            if table_rest > SCORES_REST {
                (table, table_rest) = (now, 0);
                save(scores_file, &table);
            }
        }

        let size = window.get_size();
        let voxel = settings.view != View::Classic;
        let changed = (voxel && !menu.is_open()) || *settings != before || ticks > 0 || pressed != 0 || was_open != menu.is_open() || size != last_size || pad.kind != last_pad.kind;
        last_pad = pad;
        // A minimized window has no size.
        if changed && size.0 > 0 && size.1 > 0 {
            last_size = size;
            let label = pad.kind.map(|k| k.label());
            match gpu.as_deref_mut() {
                Some(gpu) if voxel => {
                    let alpha = if menu.is_open() { 1.0 } else { clock.alpha() };
                    gpu.draw_scene(&scene.frame(alpha, size, settings.radar));
                    if menu.is_open() {
                        letters.clear();
                        letters.resize(size.0 * size.1, 0);
                        menu.draw(settings, label, game, &mut letters, size.0, size.1);
                        gpu.draw_over(Some(&letters), 0.75);
                    }
                    gpu.present();
                    window.update();
                }
                gpu => {
                    let out = scaler.fit(game.picture(), size.0, size.1);
                    menu.draw(settings, label, game, out, size.0, size.1);
                    if let Some(gpu) = gpu {
                        gpu.draw_picture(out, size);
                        gpu.present();
                        window.update();
                    } else {
                        window.update_with_buffer(out, size.0, size.1).expect("Could not draw in the window");
                    }
                }
            }
            drawn += 1;
        } else {
            window.update();
        }
        clock.wait_for_next_frame();
    }
    if test.is_none() {
        if *settings != saved {
            save(settings_file, settings.to_text().as_bytes());
        }
        let now = game.scores();
        if now != table {
            save(scores_file, &now);
        }
    }
}
