//! The voxel view: reads what the arcade machine is showing and stands it up
//! in space. x and y are arcade pixels (y down), z is toward the viewer.
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use crate::game::{Game, H, W};
use crate::voxel::{self, Form, Mesh};

const SLOTS: usize = 64;
/// Rows of tiles shown flat on the window: the score above, ships and stage
/// badges below.
const BAR: usize = 16;
/// The tractor beam's tiles.
const BEAM: std::ops::RangeInclusive<u8> = 0x4E..=0x7F;
const BLANK: u8 = 0x24;

/// Something solid: its model, place, and its own right, down and front.
#[derive(Clone, Debug)]
pub struct Solid {
    pub mesh: Arc<Mesh>,
    pub at: [f32; 3],
    pub axes: [[f32; 3]; 3],
}

/// Light from a shot or an explosion.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub at: [f32; 3],
    pub radius: f32,
    pub rgb: [f32; 3],
}

/// Most lights at once.
pub const MAX_LIGHTS: usize = 12;

/// A square or soft round spot, in window pixels.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub half: f32,
    pub rgba: [f32; 4],
}

/// All that is needed to draw one picture.
pub struct Frame {
    pub size: (usize, usize),
    /// Rows that turn a place into OpenGL's clip space.
    pub camera: [[f32; 4]; 4],
    pub stars: Vec<Spot>,
    pub solids: Vec<Solid>,
    /// See-through and shining.
    pub beam: Arc<Mesh>,
    pub lights: Vec<Light>,
    pub glows: Vec<Spot>,
    /// `W` by two bars, 0 where empty: the score, then the ships.
    pub bars: Arc<Vec<u32>>,
    /// Window pixels to each of its pixels.
    pub bar_scale: usize,
}

/// One of the machine's 64 sprites, as it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sprite {
    code: u8,
    colour: u8,
    tall: bool,
    wide: bool,
    flip: (bool, bool),
    /// Its middle.
    at: (f32, f32),
    /// Clockwise from pointing up.
    turn: f32,
    /// How much it leans over sideways.
    lean: f32,
    /// Grows from 0 to 1 as it comes in past the edge of the picture.
    size: f32,
}

impl Sprite {
    fn read(game: &Game, slot: usize) -> Option<Self> {
        let at = |base: u16| game.peek(base + 2 * slot as u16);
        let (code, colour, flags) = (at(0x8B80) & 0x7F, at(0x8B81) & 0x3F, at(0x9B80));
        let x = f32::from(at(0x9380)) - 17.0;
        let y = f32::from(at(0x9381)) + 256.0 * f32::from(at(0x9B81) & 1) - 40.0;
        let (tall, wide) = (flags & 4 != 0, flags & 8 != 0);
        let (w, h) = (if wide { 32.0 } else { 16.0 }, if tall { 32.0 } else { 16.0 });
        let inside = |from: f32, long: f32, edge: usize| (from + long).min(edge as f32) - from.max(0.0);
        let shown = inside(x, w, W).min(inside(y, h, H));
        if shown <= 0.0 {
            return None;
        }
        let round = game.turned();
        let flip = ((flags & 2 != 0) != round, (flags & 1 != 0) != round);
        let (code, turn) = upright(code, flip);
        let flip = if turn.is_some() { (false, false) } else { flip };
        let at = (x + w / 2.0, y + h / 2.0);
        let size = (shown / 10.0).min(1.0);
        Some(Self { code, colour, tall, wide, flip, at, turn: turn.unwrap_or(0.0), lean: 0.0, size })
    }

    fn form(&self) -> Form {
        match self.code {
            0x20..=0x2F | 0x40..=0x4A => Form::Burst,
            0x30..=0x3F | 0x6F => Form::Flat,
            _ => Form::Rounded,
        }
    }

    fn is_shot(&self) -> bool {
        (0x30..=0x32).contains(&self.code)
    }

    /// Whether this can be the same thing a tick later than `before`.
    fn follows(&self, before: &Self) -> bool {
        let (dx, dy) = (self.at.0 - before.at.0, self.at.1 - before.at.1);
        self.form() == before.form() && dx.abs() < 12.0 && dy.abs() < 12.0
    }
}

/// Ships and enemies have a picture for every 15 degrees, from pointing left
/// (0) to up (6). Gives the one pointing up, and how far it is turned.
fn upright(code: u8, (flip_x, flip_y): (bool, bool)) -> (u8, Option<f32>) {
    let (kind, step) = (code & 0x78, code & 7);
    let turns = matches!(kind, 0x00 | 0x08 | 0x10 | 0x18 | 0x50 | 0x58 | 0x60 | 0x68 | 0x78);
    // The first four have a second picture pointing up, for beating wings.
    if !turns || (step == 7 && kind > 0x18) {
        return (code, None);
    }
    let mut turn = -f32::from(6 - step.min(6)) * PI / 12.0;
    if flip_x {
        turn = -turn;
    }
    if flip_y {
        turn = PI - turn;
    }
    (kind | step.max(6), Some(turn))
}

/// `to` less `from`, the short way round.
fn turned_by(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy)]
struct Star {
    at: [f32; 3],
    half: f32,
    rgb: [f32; 3],
    /// Which of the four sets that twinkle together.
    set: u8,
}

/// Stars fill this much space behind the field, coming round again.
const SPACE_X: f32 = 2400.0;
const SPACE_Y: f32 = 2000.0;
const STARS: usize = 1500;

fn make_stars() -> Vec<Star> {
    let mut seed = 0x1981_u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    (0..STARS)
        .map(|i| {
            let level = |v: f32| [0.28, 0.6, 0.87, 1.0][(v * 3.99) as usize];
            Star {
                at: [(next() - 0.5) * SPACE_X, next() * SPACE_Y, -60.0 - next() * 840.0],
                half: 0.5 + next() * 0.7,
                rgb: [level(next()), level(next()), level(next())],
                set: (i % 4) as u8,
            }
        })
        .collect()
}

/// A camera above the near end of the field, tilted to look up it.
#[derive(Clone, Copy, Debug)]
struct Camera {
    eye: [f32; 3],
    tilt: f32,
    /// Across and up: how far the picture is stretched and shifted.
    zoom: [f32; 2],
    shift: [f32; 2],
}

const NEAR: f32 = 20.0;
const FAR: f32 = 4000.0;
/// Tall windows are looked into more squarely, to fill them.
const TILTS: [f32; 7] = [0.82, 0.72, 0.62, 0.52, 0.42, 0.32, 0.22];
/// Half the height of the view, as a slope.
const SPREAD: f32 = 0.42;

impl Camera {
    fn at_distance(far: f32, tilt: f32, aspect: f32) -> Self {
        let (s, c) = tilt.sin_cos();
        let target = [W as f32 / 2.0, H as f32 / 2.0];
        Self {
            eye: [target[0], target[1] + far * s, far * c],
            tilt,
            zoom: [1.0 / (SPREAD * aspect), 1.0 / SPREAD],
            shift: [0.0; 2],
        }
    }

    /// The nearest camera that keeps the whole field between the bars.
    fn fit((w, h): (usize, usize), bar: usize) -> Self {
        let aspect = w as f32 / h as f32;
        let (top, bottom) = (BAR as f32, (H - BAR) as f32);
        let corners = [(0.0, top), (W as f32, top), (0.0, bottom), (W as f32, bottom)];
        // The room there is, from -1 to 1.
        let room = [0.96, 1.0 - 2.0 * bar as f32 / h as f32 - 0.02];
        let measure = |cam: &Self| {
            let (mut wide, mut low, mut high) = (0.0f32, f32::INFINITY, f32::NEG_INFINITY);
            for (x, y) in corners {
                let [px, py, _] = cam.project([x, y, 0.0]);
                wide = wide.max(px.abs());
                (low, high) = (low.min(py), high.max(py));
            }
            (wide, low, high)
        };
        let nearest = |tilt: f32| {
            let (mut near, mut far) = (200.0, 6000.0);
            for _ in 0..30 {
                let middle = (near + far) / 2.0;
                let (wide, low, high) = measure(&Self::at_distance(middle, tilt, aspect));
                if wide <= room[0] && (high - low) / 2.0 <= room[1] { far = middle } else { near = middle }
            }
            let mut cam = Self::at_distance(far, tilt, aspect);
            let (_, low, high) = measure(&cam);
            cam.shift[1] = -(low + high) / 2.0;
            (cam, (high - low) / 2.0)
        };
        let fills = |tilt: &f32| nearest(*tilt).1 > room[1] * 0.9;
        nearest(TILTS.into_iter().find(fills).unwrap_or(TILTS[TILTS.len() - 1])).0
    }

    fn rows(&self) -> [[f32; 4]; 4] {
        let (s, c) = self.tilt.sin_cos();
        let e = self.eye;
        let row = |v: [f32; 3]| [v[0], v[1], v[2], -(v[0] * e[0] + v[1] * e[1] + v[2] * e[2])];
        let (right, up, ahead) = (row([1.0, 0.0, 0.0]), row([0.0, -c, s]), row([0.0, -s, -c]));
        let mix = |a: [f32; 4], k: f32, b: f32| std::array::from_fn(|i| a[i] * k + ahead[i] * b);
        let mut depth: [f32; 4] = ahead.map(|v| v * (FAR + NEAR) / (FAR - NEAR));
        depth[3] -= 2.0 * FAR * NEAR / (FAR - NEAR);
        [mix(right, self.zoom[0], self.shift[0]), mix(up, self.zoom[1], self.shift[1]), depth, ahead]
    }

    /// Across and up from -1 to 1, and the distance.
    fn project(&self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, _, w] = self.rows().map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        [x / w, y / w, w]
    }
}

type Look = (u8, u8, bool, bool);

pub struct Scene {
    now: [Option<Sprite>; SLOTS],
    before: [Option<Sprite>; SLOTS],
    models: HashMap<Look, Arc<Mesh>>,
    /// The tiles as last read (code and colour), and what was made of them.
    tiles: Vec<(u8, u8)>,
    text: Arc<Mesh>,
    beam: Arc<Mesh>,
    bars: Arc<Vec<u32>>,
    stars: Vec<Star>,
    star_origin: Option<i32>,
    /// How far the stars have come, this tick and the last.
    scroll: (f32, f32),
    star_light: f32,
    ticks: u32,
    /// How far the camera has moved aside, this tick and the last.
    sway: (f32, f32),
    camera: Option<((usize, usize), Camera)>,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new()
    }
}

impl Scene {
    pub fn new() -> Self {
        let empty = || Arc::new(Mesh::new(Vec::new()));
        Self {
            now: [None; SLOTS],
            before: [None; SLOTS],
            models: HashMap::new(),
            tiles: Vec::new(),
            text: empty(),
            beam: empty(),
            bars: Arc::new(vec![0; W * BAR * 2]),
            stars: make_stars(),
            star_origin: None,
            scroll: (0.0, 0.0),
            star_light: 0.0,
            ticks: 0,
            sway: (0.0, 0.0),
            camera: None,
        }
    }

    /// Looks at the machine; call after each of its ticks.
    pub fn tick(&mut self, game: &Game) {
        self.ticks = self.ticks.wrapping_add(1);
        self.before = self.now;
        for slot in 0..SLOTS {
            let mut new = Sprite::read(game, slot);
            if let (Some(s), Some(old)) = (&mut new, self.before[slot]) {
                if s.follows(&old) && s.form() == Form::Rounded {
                    // Turns come in steps of 15 degrees; smooth them out.
                    let step = turned_by(old.turn, s.turn) * 0.3;
                    let aside = s.at.0 - old.at.0;
                    let lean = if s.code < 8 && step.abs() < 0.01 { aside * 0.22 } else { step * 4.0 };
                    s.turn = old.turn + step;
                    s.lean = old.lean + (lean.clamp(-0.7, 0.7) - old.lean) * 0.15;
                }
            }
            if let Some(s) = new {
                self.models.entry((s.code, s.colour, s.tall, s.wide)).or_insert_with(|| Arc::new(make_model(game, &s)));
            }
            self.now[slot] = new;
        }
        self.read_tiles(game);

        self.scroll.0 = self.scroll.1;
        let origin = game.stars();
        if let (Some(a), Some(b)) = (self.star_origin, origin) {
            let by = (b - a + 32_767).rem_euclid(65_535) - 32_767;
            if by.abs() < 16 {
                self.scroll.1 += by as f32;
            }
        }
        // Both together, so the count stays small and precise.
        if self.scroll.0.abs() > SPACE_Y {
            let turn = SPACE_Y.copysign(self.scroll.0);
            self.scroll = (self.scroll.0 - turn, self.scroll.1 - turn);
        }
        self.star_origin = origin;
        self.star_light += (f32::from(u8::from(origin.is_some())) - self.star_light) * 0.08;

        // The camera drifts a little with the ship.
        self.sway.0 = self.sway.1;
        let ship = self.now[49].filter(|s| s.code < 8 && game.playing()).map_or(0.0, |s| s.at.0 - W as f32 / 2.0);
        self.sway.1 += (ship * 0.22 - self.sway.1) * 0.05;
    }

    fn read_tiles(&mut self, game: &Game) {
        let tiles: Vec<(u8, u8)> = (0..36 * 28)
            .map(|i| {
                let (x, y) = if game.turned() { (27 - i % 28, 35 - i / 28) } else { (i % 28, i / 28) };
                let at = match y {
                    0..=1 => 0x3C0 + y * 0x20 + 29 - x,
                    34.. => (y - 34) * 0x20 + 29 - x,
                    _ => 0x40 + (27 - x) * 32 + y - 2,
                } as u16;
                (game.peek(0x8000 + at), game.peek(0x8400 + at) & 0x3F)
            })
            .collect();
        if tiles == self.tiles {
            return;
        }
        let (mut text, mut beam) = (Vec::new(), Vec::new());
        let mut bars = vec![0; W * BAR * 2];
        for (i, (code, colour)) in tiles.iter().copied().enumerate().filter(|t| t.1 .0 != BLANK) {
            let (x, y) = (i % 28 * 8, i / 28 * 8);
            let mut picture = game.tile_picture(code, colour);
            if game.turned() {
                picture.reverse();
            }
            if (BAR..H - BAR).contains(&y) {
                let to = if BEAM.contains(&code) { &mut beam } else { &mut text };
                voxel::add(to, &picture, (8, 8), [x as f32, y as f32, 0.0], Form::Flat);
            } else {
                let y = if y < BAR { y } else { y - (H - 2 * BAR) };
                for (row, line) in picture.chunks(8).enumerate() {
                    let start = (y + row) * W + x;
                    bars[start..start + 8].copy_from_slice(line);
                }
            }
        }
        (self.text, self.beam) = (Arc::new(Mesh::new(text)), Arc::new(Mesh::new(beam)));
        (self.bars, self.tiles) = (Arc::new(bars), tiles);
    }

    /// The scene `alpha` of the way from the last tick but one to the last.
    pub fn frame(&mut self, alpha: f32, size: (usize, usize)) -> Frame {
        let (w, h) = size;
        let bar_scale = (h / H).min(w / W).max(1);
        if self.camera.as_ref().is_none_or(|c| c.0 != size) {
            self.camera = Some((size, Camera::fit(size, BAR * bar_scale)));
        }
        let mut camera = self.camera.as_ref().expect("just set").1;
        let between = |a: f32, b: f32| a + (b - a) * alpha;
        // Moves aside but keeps looking at the middle of the field.
        let sway = between(self.sway.0, self.sway.1);
        camera.eye[0] += sway;
        let middle = camera.project([W as f32 / 2.0, H as f32 / 2.0, 0.0])[0];
        camera.shift[0] = -middle;

        let mut solids = vec![Solid { mesh: self.text.clone(), at: [0.0, 0.0, -1.0], axes: IDENTITY }];
        let (mut lights, mut glows) = (Vec::new(), Vec::new());
        let pixels = |p: [f32; 3]| {
            let [x, y, far] = camera.project(p);
            let scale = camera.zoom[1] * h as f32 / 2.0 / far;
            ((x + 1.0) * w as f32 / 2.0, (1.0 - y) * h as f32 / 2.0, scale, far)
        };
        let mut glow = |at: [f32; 3], radius: f32, rgb: [f32; 3], strength: f32| {
            let (x, y, scale, _) = pixels(at);
            glows.push(Spot { x, y, half: radius * scale, rgba: [rgb[0], rgb[1], rgb[2], strength] });
        };
        for (slot, s) in self.now.iter().enumerate() {
            let Some(s) = s else { continue };
            let old = self.before[slot].filter(|old| s.follows(old)).unwrap_or(*s);
            // A hair apart, so sides that touch don't flicker.
            let at = [between(old.at.0, s.at.0), between(old.at.1, s.at.1), slot as f32 * 0.013];
            let turn = old.turn + turned_by(old.turn, s.turn) * alpha;
            let axes = axes(turn, between(old.lean, s.lean), s.flip, between(old.size, s.size));
            solids.push(Solid { mesh: self.models[&(s.code, s.colour, s.tall, s.wide)].clone(), at, axes });
            let flicker = 1.0 + 0.12 * (self.ticks as f32 * 1.7 + slot as f32).sin();
            if s.is_shot() {
                let rgb = if s.colour == 0x09 { [0.35, 0.65, 1.0] } else { [1.0, 0.4, 0.3] };
                glow(at, 8.0, rgb, 0.55);
                lights.push(Light { at: [at[0], at[1], 5.0], radius: 26.0, rgb: rgb.map(|v| v * 0.7) });
            } else if s.form() == Form::Burst {
                let (reach, rgb) = match s.code {
                    0x20..=0x2F => (46.0, [0.6, 0.8, 1.0]),
                    0x41 => (14.0, [1.0, 0.8, 0.5]),
                    0x42 => (24.0, [1.0, 0.7, 0.3]),
                    0x43 => (34.0, [1.0, 0.55, 0.2]),
                    0x44 => (38.0, [0.8, 0.35, 0.15]),
                    _ => (30.0, [0.3, 0.15, 0.1]),
                };
                glow(at, reach, rgb, 0.5 * flicker);
                lights.push(Light { at: [at[0], at[1], 8.0], radius: reach * 2.2, rgb: rgb.map(|v| v * 1.3) });
            } else if s.code < 8 {
                // The engine.
                let tail = std::array::from_fn(|k| at[k] + axes[1][k] * 8.0);
                glow(tail, 6.0 * flicker, [0.4, 0.6, 1.0], 0.6 * s.size);
            }
        }
        lights.sort_by(|a, b| b.radius.total_cmp(&a.radius));
        lights.truncate(MAX_LIGHTS);

        let scroll = between(self.scroll.0, self.scroll.1);
        let mut stars = Vec::with_capacity(STARS);
        for star in &self.stars {
            let y = (star.at[1] + scroll).rem_euclid(SPACE_Y) - SPACE_Y * 0.62;
            let (x, y, scale, far) = pixels([star.at[0] + W as f32 / 2.0, y, star.at[2]]);
            let half = (star.half * scale).max(0.6);
            if far < NEAR || x < -half || y < -half || x > w as f32 + half || y > h as f32 + half {
                continue;
            }
            // Each set is dark for a quarter of the time, as in the arcade.
            let dark = (self.ticks / 32 + u32::from(star.set)) % 4 == 0;
            let light = self.star_light * if dark { 0.2 } else { 1.0 } * (1.1 + star.at[2] / 1300.0);
            stars.push(Spot { x, y, half, rgba: [star.rgb[0], star.rgb[1], star.rgb[2], light] });
        }
        let camera = camera.rows();
        Frame { size, camera, stars, solids, beam: self.beam.clone(), lights, glows, bars: self.bars.clone(), bar_scale }
    }
}

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Right, down and front of something turned clockwise, then leaning.
fn axes(turn: f32, lean: f32, flip: (bool, bool), size: f32) -> [[f32; 3]; 3] {
    let ((s, c), (ls, lc)) = (turn.sin_cos(), lean.sin_cos());
    let (fx, fy) = (if flip.0 { -size } else { size }, if flip.1 { -size } else { size });
    [[c * lc * fx, s * lc * fx, -ls * fx], [-s * fy, c * fy, 0.0], [c * ls * size, s * ls * size, lc * size]]
}

fn make_model(game: &Game, s: &Sprite) -> Mesh {
    let (w, h) = (if s.wide { 32 } else { 16 }, if s.tall { 32 } else { 16 });
    let mut picture = vec![0; w * h];
    for (px, py) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().filter(|p| p.0 * 16 < w && p.1 * 16 < h) {
        // Bit 0 of the code is the lower half, bit 1 the left half.
        let code = s.code + py as u8 + if s.wide && px == 0 { 2 } else { 0 };
        for (row, line) in game.sprite_picture(code, s.colour).chunks(16).enumerate() {
            let start = (py * 16 + row) * w + px * 16;
            picture[start..start + 16].copy_from_slice(line);
        }
    }
    Mesh::new(voxel::model(&picture, w, h, s.form()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turned_pictures_become_angles() {
        let near = |a: Option<f32>, b: f32| turned_by(a.unwrap(), b).abs() < 1e-4;
        assert!(near(upright(0x0E, (false, false)).1, 0.0));
        assert!(near(upright(0x08, (false, false)).1, -PI / 2.0));
        assert!(near(upright(0x08, (true, false)).1, PI / 2.0));
        assert!(near(upright(0x0E, (false, true)).1, PI));
        // Up and left, turned upside down, is down and left.
        assert!(near(upright(0x0B, (false, true)).1, -PI * 0.75));
        assert_eq!(upright(0x0B, (false, false)).0, 0x0E);
        assert_eq!(upright(0x0F, (false, false)).0, 0x0F);
        assert_eq!(upright(0x44, (true, true)), (0x44, None));
        // This one is a score.
        assert_eq!(upright(0x6F, (false, false)), (0x6F, None));
    }

    #[test]
    fn a_turned_ship_points_where_it_should() {
        // Its nose is up, which is minus "down".
        let nose = |turn: f32| axes(turn, 0.0, (false, false), 1.0)[1].map(|v| -v);
        assert!((nose(0.0)[1] + 1.0).abs() < 1e-5);
        assert!((nose(PI / 2.0)[0] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_whole_field_fits_in_any_window() {
        assert_eq!(Camera::fit((1280, 720), 32).tilt, TILTS[0]);
        assert!(Camera::fit((720, 1280), 48).tilt < TILTS[3]);
        for size in [(1280, 720), (3840, 2160), (720, 1280), (224, 288), (2560, 1080), (300, 2000)] {
            let bar = BAR * (size.1 / H).min(size.0 / W).max(1);
            let cam = Camera::fit(size, bar);
            let room = 1.0 - 2.0 * bar as f32 / size.1 as f32;
            let mut filled = false;
            for (x, y) in [(0.0, 16.0), (224.0, 16.0), (0.0, 272.0), (224.0, 272.0)] {
                let [px, py, far] = cam.project([x, y, 0.0]);
                assert!(px.abs() <= 0.97 && py.abs() <= room && far > NEAR && far < FAR, "{size:?}: {px} {py} {far}");
                filled |= px.abs() > 0.94 || py.abs() > room - 0.03;
            }
            assert!(filled, "{size:?} leaves room unused");
        }
    }

    #[test]
    fn stars_and_angles_go_the_short_way() {
        assert!((turned_by(3.0, -3.0) - (TAU - 6.0)).abs() < 1e-5);
        assert!((turned_by(-3.0, 3.0) + (TAU - 6.0)).abs() < 1e-5);
    }
}
