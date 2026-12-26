//! Plays the game beside the arcade's own program, and looks for any
//! difference. Needs `roms/galaga.zip`:
//! `cargo test --release --features check -- --include-ignored`
#![cfg(feature = "check")]
use galaga_voxel::native::compare::Machine;
use galaga_voxel::native::panel::Buttons;
use galaga_voxel::native::video::Pictures;
use galaga_voxel::native::{Mode, Options, World, BOMBS, ENEMIES, SHIP};
use galaga_voxel::rom::Roms;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn roms() -> Roms {
    Roms::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("roms/galaga.zip")).unwrap()
}

struct Luck(u32);

impl Luck {
    fn next(&mut self, below: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % below
    }
}

struct Pair {
    machine: Machine,
    world: World,
    pictures: Pictures,
    tick: u32,
}

impl Pair {
    fn new(seed: u32) -> Self {
        let roms = roms();
        let (ranks, many) = (seed as u8 % 4, seed.is_multiple_of(7));
        let mut machine = Machine::new(&roms, 0xF4 | ranks, if many { 0xD7 } else { 0x97 });
        let mut ticks = 0;
        while machine.peek(0x9201) != 1 {
            machine.frame(0xFF, 0xFF);
            ticks += 1;
            assert!(ticks < 3000);
        }
        machine.hold_still();
        let (spare, extra) = if many { (4, [3, 12]) } else { (2, [2, 7]) };
        let options = Options { spare, extra, rank: ranks };
        let mut world = World::new(&roms, options);
        // The first tick of both begins the title.
        world.begin_like(&mut machine);
        Self { machine, world, pictures: Pictures::new(&roms), tick: 0 }
    }

    fn step(&mut self, buttons: Buttons) {
        self.world.rolls.clear();
        let controls = self.world.panel.read(buttons);
        self.world.tick(controls);
        let bang = self.machine.tick(&self.world.rolls, controls);
        self.tick += 1;
        if self.world.player.ships == 255 {
            // To work out the results, the program scribbles over these.
            (0x99B0..).zip(self.world.trio).for_each(|(at, v)| self.machine.poke(at, v));
        }
        assert_eq!(self.world.bang != 0, bang, "the explosion, tick {}", self.tick);
        self.same_memory();
        for half in 0..2 {
            self.world.play_sounds();
            self.machine.play_sounds();
            assert_eq!(self.world.voices(), self.machine.voices(), "voices, tick {} half {half}", self.tick);
        }
        self.same_memory();
        if self.tick.is_multiple_of(11) {
            let mut out = vec![0; 224 * 288];
            self.pictures.draw(&self.world, &mut out);
            if out != self.machine.picture() {
                let n = out.iter().zip(self.machine.picture()).filter(|(a, b)| a != b).count();
                panic!("{n} pixels differ, tick {}, stars {} {}", self.tick, self.world.stars_at, self.machine.stars_at());
            }
        }
    }

    fn same_memory(&self) {
        // Before a second player's first stage, the program takes the
        // difficulty from past the end of its table. It isn't used.
        let jobs = &self.world.jobs;
        let any = |at: u16| match at {
            0x99C0..=0x99C9 => !jobs.dives && !jobs.waves,
            0x92C4..=0x92C8 => !jobs.dives,
            _ => false,
        };
        let differs = |(at, v): &(u16, u8)| self.machine.peek(*at) != *v && !any(*at);
        let wrong: Vec<_> = self.world.as_memory().into_iter().filter(differs).collect();
        if wrong.is_empty() {
            return;
        }
        println!("tick {} mode {:?} stage {} demo {}", self.tick, self.world.mode, self.world.player.stage, self.world.demo_step);
        for (at, v) in wrong.iter().take(40) {
            println!("  ${at:04X}: {v:02X}, not {:02X}", self.machine.peek(*at));
        }
        let w = &self.world;
        println!("ticks {:02X} alive {} restart {} nonstop {} jobs {:?}", w.ticks, w.alive, w.restart, w.nonstop, w.jobs);
        panic!("{} bytes differ", wrong.len());
    }
}

impl Pair {
    /// Under the nearest one that is not far off, but not under a bomb.
    fn aim(&self, held: &mut Buttons) {
        let w = &self.world;
        let ship = i32::from(w.sprites[SHIP].x);
        let near = |range: std::ops::Range<usize>, high: u16| {
            let shown = w.sprites[range].iter().filter(|s| s.x > 0 && s.y > high && s.y < 0x130);
            shown.map(|s| i32::from(s.x) - ship).min_by_key(|x| x.abs())
        };
        let away = near(BOMBS, 0xF0).filter(|x| x.abs() < 14).map(|x| -x);
        let to = away.or_else(|| near(ENEMIES, 0x30)).unwrap_or(0x7A - ship);
        (held.left, held.right) = (to < -3, to > 3 || away == Some(0));
    }

    /// Something that would take long to come about by itself.
    fn nudge(&mut self, luck: &mut Luck) {
        let player = &mut self.world.player;
        // With two, a stage's waves are planned again when a turn goes on.
        let settled = !self.world.two_players || !self.world.jobs.waves;
        match luck.next(6) {
            0 if settled => {
                player.stage = luck.next(60) as u8 + 1;
                self.machine.poke(0x9821, player.stage);
            }
            1 if settled => {
                player.stage = [2, 6, 10, 98, 240][luck.next(5) as usize];
                self.machine.poke(0x9821, player.stage);
            }
            2 | 3 => {
                player.ships = luck.next(9) as u8;
                self.machine.poke(0x9820, player.ships);
            }
            4 if self.world.jobs.waves => {
                self.world.group_hits = 40;
                self.machine.poke(0x9288, 40);
            }
            _ => {
                let score = luck.next(1_000_000);
                self.world.scores[usize::from(player.number)] = score;
                let at = if player.number == 0 { 0x83F8 } else { 0x83E3 };
                self.world.show_scores();
                for i in 0..7 {
                    let tile = self.world.screen.tiles[usize::from(at - 0x8000 + i)];
                    self.machine.poke(at + i, tile);
                }
                (0x83C3..0x83C7).for_each(|at| self.machine.poke(at, 0x24));
            }
        }
    }
}

/// A made-up player: goes about at random, and mostly fires.
fn play(seed: u32, ticks: u32, clever: bool) -> u32 {
    let mut luck = Luck(seed.wrapping_mul(0x9E37_79B9) | 1);
    let mut pair = Pair::new(seed);
    let mut held = Buttons::default();
    let mut games = 0;
    let quiet = if seed.is_multiple_of(5) { 9000 } else { 60 + luck.next(600) };
    let (hurry, steady) = (2 + luck.next(20), 10 + luck.next(60));
    for t in 0..ticks {
        let playing = pair.world.mode == Mode::Playing;
        held.fire = playing && t / 4 % hurry == 0 || playing && t % hurry < 2 && seed.is_multiple_of(2);
        if luck.next(steady) == 0 {
            let way = luck.next(3);
            (held.left, held.right) = (way == 0, way == 1);
        }
        if clever && playing {
            pair.aim(&mut held);
            held.fire = t % 8 < 4;
            // At times that the program reads them afresh.
            if pair.world.enemies_on && pair.world.restart == 0 && luck.next(1500) == 0 {
                pair.nudge(&mut luck);
            }
        }
        held.coin = t > quiet && !playing && t % 40 < 8;
        let start = t > quiet && !playing && t % 40 > 20 && t % 160 > 100;
        held.start = [start && !seed.is_multiple_of(3), start && seed.is_multiple_of(3)];
        pair.step(held);
        games += u32::from(playing && pair.world.mode != Mode::Playing);
    }
    println!("seed {seed}: {games} games, {:?} score {:?} stage {}", pair.world.mode, pair.world.scores, pair.world.player.stage);
    games
}

#[test]
#[ignore = "needs roms/galaga.zip"]
fn the_same_as_the_arcade() {
    let _alone = alone();
    let from = std::env::var("SEED").map_or(1, |s| s.parse().unwrap());
    let count = std::env::var("COUNT").map_or(12, |s| s.parse().unwrap());
    let ticks = std::env::var("TICKS").map_or(30_000, |s| s.parse().unwrap());
    let games: u32 = (from..from + count).map(|seed| play(seed, ticks, seed % 4 != 0)).sum();
    println!("{games} games");
}

/// The board's noise can't be the same from one time to the next, but it is
/// to be as loud, and to fade as fast.
#[test]
#[ignore = "needs roms/galaga.zip"]
fn sounds_like_the_arcade() {
    use galaga_voxel::game::{Game, Starter};
    let _alone = alone();
    let roms = roms();
    let mut machine = Machine::new(&roms, 0xF7, 0x97);
    while machine.peek(0x9201) != 1 {
        machine.frame(0xFF, 0xFF);
    }
    let mut game = Game::new(&roms, 1, 1);
    // Both start a game, and let the ship be hit.
    let mut heard = [Vec::new(), Vec::new()];
    let mut starts = [Starter::new(1), Starter::new(1)];
    for _ in 0..4000 {
        let held = starts[0].step(machine.peek(0x9201) == 3).unwrap_or(0);
        machine.frame(0xFF, !((held & 8) << 1 | (held & 16) >> 2));
        heard[0].extend_from_slice(machine.sound());
        let held = starts[1].step(game.playing()).unwrap_or(0);
        game.tick(held);
        heard[1].extend_from_slice(game.sound());
    }
    if let Ok(dir) = std::env::var("SOUND_DIR") {
        for (name, sound) in ["machine", "game"].into_iter().zip(&heard) {
            let bytes: Vec<u8> = sound.iter().flat_map(|s| s.to_le_bytes()).collect();
            std::fs::write(Path::new(&dir).join(name), bytes).unwrap();
        }
    }
    let loud = |sound: &[i16]| (sound.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / sound.len() as f64).sqrt();
    let near = |what: &str, by: f64, [a, b]: [f64; 2]| assert!((a / b - 1.0).abs() < by, "{what}: {a:.0} and {b:.0}");
    near("the start", 0.05, [0, 1].map(|i| loud(&heard[i][..375 * 792])));
    // The loudest sixth of a second is in an explosion.
    near("a bang", 0.25, [0, 1].map(|i| heard[i].chunks(7920).map(loud).fold(0.0, f64::max)));
}
