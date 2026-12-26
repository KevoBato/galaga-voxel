//! The voxel view: reads what the arcade machine is showing and stands it up
//! in space. x and y are arcade pixels (y down), z is toward the viewer.
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use crate::native::{self, BOSSES, ENEMIES};
use crate::game::{Game, H, W};
use crate::sculpt::{self, Kind};
use crate::settings::View;
use crate::tall::{self, Tall};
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
    /// The tractor beam: see-through and shining.
    pub beams: Vec<Solid>,
    /// Where it is seen from.
    pub eye: [f32; 3],
    /// Where the main light comes from.
    pub sun: [f32; 3],
    pub lights: Vec<Light>,
    pub glows: Vec<Spot>,
    /// `W` by two bars, 0 where empty: the score, then the ships.
    pub bars: Arc<Vec<u32>>,
    /// Window pixels to each of its pixels.
    pub bar_scale: usize,
    /// The arcade picture for the radar, and its window pixels to a pixel.
    pub radar: Option<(Arc<Vec<u32>>, f32)>,
    /// Pixels at the right to keep it out of, for a phone's camera.
    pub margin: usize,
    /// Pixels above the score, and below the ships.
    pub room: [usize; 2],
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
    /// How far its wings are raised, from 0 to 1.
    wings: f32,
    /// Grows from 0 to 1 as it comes in past the edge of the picture.
    size: f32,
}

impl Sprite {
    fn read(game: &Game, slot: usize) -> Option<Self> {
        let native::Sprite { code, colour, x, y, flags } = game.sprites()[slot];
        let (code, colour) = (code & 0x7F, colour & 0x3F);
        let (x, y) = (f32::from(x) - 17.0, f32::from(y) - 40.0);
        let (tall, wide) = (flags & 4 != 0, flags & 8 != 0);
        let (w, h) = (if wide { 32.0 } else { 16.0 }, if tall { 32.0 } else { 16.0 });
        let inside = |from: f32, long: f32, edge: usize| (from + long).min(edge as f32) - from.max(0.0);
        let shown = inside(x, w, W).min(inside(y, h, H));
        if shown <= 0.0 {
            return None;
        }
        let flip = (flags & 2 != 0, flags & 1 != 0);
        let (code, turn) = upright(code, flip);
        let flip = if turn.is_some() { (false, false) } else { flip };
        let at = (x + w / 2.0, y + h / 2.0);
        let size = (shown / 10.0).min(1.0);
        Some(Self { code, colour, tall, wide, flip, at, turn: turn.unwrap_or(0.0), lean: 0.0, wings: 0.0, size })
    }

    fn form(&self) -> Form {
        match self.code {
            0x20..=0x2F | 0x40..=0x4A => Form::Burst,
            0x30..=0x3F | 0x6F => Form::Flat,
            _ => Form::Rounded,
        }
    }

    /// Its detailed model, if there is one.
    fn kind(&self) -> Option<Kind> {
        Kind::of(self.code).filter(|_| !self.tall && !self.wide)
    }

    fn look(&self) -> Look {
        let pose = match self.kind() {
            Some(kind) if kind.has_wings() => (self.wings * f32::from(sculpt::POSES - 1)).round() as u8,
            _ => 0,
        };
        // The wings have a pose of their own, so both pictures share a model.
        let code = if self.kind().is_some_and(Kind::has_wings) { self.code & !1 } else { self.code };
        (code, self.colour, self.tall, self.wide, pose)
    }

    /// Moves the wings: with the arcade's two pictures while it waits in
    /// line, by itself while it flies.
    fn beat(&mut self, before: Option<&Self>, ticks: u32, slot: usize) {
        if !self.kind().is_some_and(Kind::has_wings) {
            return;
        }
        let resting = self.turn.abs() < 0.1 && self.code < 0x20;
        let speed = if self.kind() == Some(Kind::Boss) { 0.16 } else { 0.42 };
        let to = if resting {
            f32::from(self.code & 1)
        } else {
            0.5 - 0.5 * (ticks as f32 * speed + slot as f32).cos()
        };
        let from = before.map_or(to, |b| b.wings);
        self.wings = from + (to - from) * if resting { 0.16 } else { 0.5 };
    }

    /// The player's own ship, in its place and pointing ahead.
    fn is_flying(&self) -> bool {
        self.code < 8 && self.colour == 0x09 && self.at.1 > SHIP_Y - 6.0 && self.turn.abs() < 0.2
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
    /// Nothing nearer is drawn.
    near: f32,
}

/// Where the ship flies, and its front end.
const SHIP_Y: f32 = 257.0;
const NOSE_Y: f32 = 249.0;
/// In first person the ship is shown this far from its place, and smaller,
/// so its nose shows without hiding much.
const HOOD: [f32; 3] = [0.0, -19.0, 1.0];
const HOOD_SIZE: f32 = 0.5;
/// In the ship's views the field curves up ahead, so far rows show over near
/// ones: a distance's square times this. First person, then third.
const CURVE: [f32; 2] = [0.0034, 0.0019];
/// The row of the bosses. Where there is more to see above, the field curves
/// up more, to bring them as near the top.
const FAR_ROW: f32 = 40.0;
/// And enemies are this much bigger, as their rows are farther apart.
const GROW: [f32; 2] = [0.6, 0.6];
/// And enemies stand up from the field this much, to be seen from the front.
const STAND: [f32; 2] = [1.2, 0.9];

/// The slopes seen in third person and in first.
const BEHIND: (f32, f32) = (-0.78, 0.36);
const INSIDE: (f32, f32) = (-0.36, 0.98);
/// And at least this far to each side, in first person and in third.
const SIDES: [f32; 2] = [0.84, 0.58];

/// The curve that shows the bosses as far up a view that sees `more` times as
/// much, from slope `low` up, as this one does in a wide window.
fn curve_for(curve: f32, eye: [f32; 3], low: f32, more: f32) -> f32 {
    let (far, rise) = (eye[1] - FAR_ROW, (NOSE_Y - FAR_ROW).powi(2));
    let slope = (curve * rise - eye[2]) / far;
    ((low + (slope - low) * more) * far + eye[2]) / rise
}

/// Enemies first seen above this row have come in at the top.
const ENTRY: f32 = 32.0;
/// Ticks they take to come down to where the game has them.
const ARRIVAL: f32 = 44.0;
/// Shots leave the window from this row to the last they reach.
const LEAVING: (f32, f32) = (70.0, 10.0);

const NEAR: f32 = 20.0;
const FAR: f32 = 4000.0;
/// Tall windows are looked into more squarely, to fill them.
const TILTS: [f32; 7] = [0.82, 0.72, 0.62, 0.52, 0.42, 0.32, 0.22];
/// The remaster's: any more would narrow the top.
const TALL_TILT: f32 = 0.18;
/// Half the height of the view, as a slope.
const SPREAD: f32 = 0.42;

impl Camera {
    /// Looking at this row.
    fn at_distance(far: f32, tilt: f32, aspect: f32, row: f32) -> Self {
        let (s, c) = tilt.sin_cos();
        let target = [W as f32 / 2.0, row];
        Self {
            eye: [target[0], target[1] + far * s, far * c],
            tilt,
            zoom: [1.0 / (SPREAD * aspect), 1.0 / SPREAD],
            shift: [0.0; 2],
            near: NEAR,
        }
    }

    /// The nearest camera that keeps the whole field between the bars.
    fn fit(size: (usize, usize), bar: usize) -> Self {
        let near = |tilt: f32| Self::nearest(size, [bar; 2], tilt, Tall::default());
        let fills = |tilt: &f32| near(*tilt).1 > 0.9;
        near(TILTS.into_iter().find(fills).unwrap_or(TILTS[TILTS.len() - 1])).0
    }

    /// The tallest field that is still as wide as the window, and its camera.
    /// `edges` are the pixels taken at the top and bottom.
    fn fit_tall(size: (usize, usize), edges: [usize; 2]) -> (Self, Tall) {
        let near = |extra: f32| Self::nearest(size, edges, TALL_TILT, Tall(extra));
        if near(0.0).1 > 0.97 {
            return (Self::fit(size, edges[0].max(edges[1])), Tall::default());
        }
        let (mut fits, mut over) = (0.0, tall::MOST);
        for _ in 0..20 {
            let middle = (fits + over) / 2.0;
            if near(middle).1 < 0.995 { fits = middle } else { over = middle }
        }
        (near(fits).0, Tall(fits))
    }

    /// The nearest camera that keeps this field between the edges, and how
    /// much of the height it fills.
    fn nearest((w, h): (usize, usize), edges: [usize; 2], tilt: f32, tall: Tall) -> (Self, f32) {
        let aspect = w as f32 / h as f32;
        let (top, bottom) = (tall.row(BAR as f32), (H - BAR) as f32);
        let corners = [(0.0, top), (W as f32, top), (0.0, bottom), (W as f32, bottom)];
        // The room there is, from -1 to 1.
        let [above, below] = edges.map(|e| 2.0 * e as f32 / h as f32);
        let room = [0.96, (1.0 - (above + below) / 2.0 - 0.02).max(0.05)];
        let measure = |cam: &Self| {
            let (mut wide, mut low, mut high) = (0.0f32, f32::INFINITY, f32::NEG_INFINITY);
            for (x, y) in corners {
                let [px, py, _] = cam.project([x, y, 0.0]);
                wide = wide.max(px.abs());
                (low, high) = (low.min(py), high.max(py));
            }
            (wide, low, high)
        };
        let row = (top + bottom) / 2.0;
        let (mut near, mut far) = (200.0, 6000.0);
        for _ in 0..30 {
            let middle = (near + far) / 2.0;
            let (wide, low, high) = measure(&Self::at_distance(middle, tilt, aspect, row));
            if wide <= room[0] && (high - low) / 2.0 <= room[1] { far = middle } else { near = middle }
        }
        let mut cam = Self::at_distance(far, tilt, aspect, row);
        let (_, low, high) = measure(&cam);
        cam.shift[1] = (below - above) / 2.0 - (low + high) / 2.0;
        (cam, (high - low) / 2.0 / room[1])
    }

    /// A camera level with the field at `eye`, seeing slopes from `low` to
    /// `high` above its own height, and `sides` to each side at least. `edges` are the parts of the height taken
    /// at the top and bottom. Also gives how many times more it sees upward,
    /// in a tall window.
    fn level(eye: [f32; 3], (low, high): (f32, f32), sides: f32, aspect: f32, edges: [f32; 2]) -> (Self, f32) {
        let room = 2.0 * (1.0 - edges[0] - edges[1]).max(0.1);
        // Tall windows see more above, not less to the sides.
        let zoom = (room / (high - low)).min(aspect / sides);
        let shift = 2.0 * edges[1] - 1.0 - low * zoom;
        let cam = Self { eye, tilt: PI / 2.0, zoom: [zoom / aspect, zoom], shift: [0.0, shift], near: 3.0 };
        (cam, room / zoom / (high - low))
    }

    /// Part of the way from this camera to another.
    fn toward(&self, to: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let pair = |a: [f32; 2], b: [f32; 2]| [mix(a[0], b[0]), mix(a[1], b[1])];
        Self {
            eye: std::array::from_fn(|k| mix(self.eye[k], to.eye[k])),
            tilt: mix(self.tilt, to.tilt),
            zoom: pair(self.zoom, to.zoom),
            shift: pair(self.shift, to.shift),
            near: if t > 0.0 { to.near } else { self.near },
        }
    }

    /// How far `at` must go along `way`, which leads up the window, to be out
    /// of it.
    fn way_out(&self, at: [f32; 3], way: [f32; 3]) -> f32 {
        let (mut seen, mut out) = (0.0, 1200.0);
        for _ in 0..16 {
            let middle = (seen + out) / 2.0;
            let [_, y, far] = self.project(std::array::from_fn(|k| at[k] + way[k] * middle));
            if y < 1.08 && far > 0.0 { seen = middle } else { out = middle }
        }
        out
    }

    fn rows(&self) -> [[f32; 4]; 4] {
        let (s, c) = self.tilt.sin_cos();
        let e = self.eye;
        let row = |v: [f32; 3]| [v[0], v[1], v[2], -(v[0] * e[0] + v[1] * e[1] + v[2] * e[2])];
        let (right, up, ahead) = (row([1.0, 0.0, 0.0]), row([0.0, -c, s]), row([0.0, -s, -c]));
        let mix = |a: [f32; 4], k: f32, b: f32| std::array::from_fn(|i| a[i] * k + ahead[i] * b);
        let mut depth: [f32; 4] = ahead.map(|v| v * (FAR + self.near) / (FAR - self.near));
        depth[3] -= 2.0 * FAR * self.near / (FAR - self.near);
        [mix(right, self.zoom[0], self.shift[0]), mix(up, self.zoom[1], self.shift[1]), depth, ahead]
    }

    /// Across and up from -1 to 1, and the distance.
    fn project(&self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, _, w] = self.rows().map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        [x / w, y / w, w]
    }
}

/// What a camera was fitted to: the window, the room left at its top and
/// bottom, and whether with a taller field.
type Fit = ((usize, usize), [usize; 2], bool);

/// Code, colour, tall, wide and how the wings are.
type Look = (u8, u8, bool, bool, u8);

pub struct Scene {
    now: [Option<Sprite>; SLOTS],
    before: [Option<Sprite>; SLOTS],
    models: HashMap<Look, Arc<Mesh>>,
    /// The player's ship as seen from inside it.
    cockpit: Option<Arc<Mesh>>,
    /// The tiles as last read (code and colour), and what was made of them.
    tiles: Vec<(u8, u8)>,
    text: Arc<Mesh>,
    beam: Arc<Mesh>,
    /// The rows the beam is on.
    beam_rows: (f32, f32),
    /// Whether the view uses the whole window, and the field as last fitted.
    whole: bool,
    tall: Tall,
    /// For each enemy, how much of its way in from above the window is left,
    /// from 1 to 0; this tick and the last.
    arrivals: [(f32, f32); ENEMIES.end],
    /// How tightly each captured ship keeps to its boss, from 0 to 1.
    ties: [f32; 4],
    /// The field the writing was placed on.
    written: Tall,
    /// Pixels to leave free at the top and bottom of such a view.
    pub room: [usize; 2],
    bars: Arc<Vec<u32>>,
    stars: Vec<Star>,
    star_origin: Option<i32>,
    /// How far the stars have come, this tick and the last.
    scroll: (f32, f32),
    star_light: f32,
    ticks: u32,
    /// How far the camera has moved aside, this tick and the last.
    sway: (f32, f32),
    camera: Option<(Fit, Camera)>,
    /// How far the camera is along from above the field to the ship, and
    /// from third person to first; this tick and the last.
    ride: (f32, f32),
    first: (f32, f32),
    /// Where the ship's camera is across the field.
    follow: (f32, f32),
    /// What is left of a jump, such as to a new ship, being smoothed out.
    jump: f32,
    picture: Arc<Vec<u32>>,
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
            cockpit: None,
            tiles: Vec::new(),
            text: empty(),
            beam: empty(),
            beam_rows: (0.0, 0.0),
            whole: false,
            tall: Tall::default(),
            written: Tall::default(),
            arrivals: [(0.0, 0.0); ENEMIES.end],
            ties: [0.0; 4],
            room: [0; 2],
            bars: Arc::new(vec![0; W * BAR * 2]),
            stars: make_stars(),
            star_origin: None,
            scroll: (0.0, 0.0),
            star_light: 0.0,
            ticks: 0,
            sway: (0.0, 0.0),
            camera: None,
            ride: (0.0, 0.0),
            first: (0.0, 0.0),
            follow: (W as f32 / 2.0, W as f32 / 2.0),
            jump: 0.0,
            picture: Arc::new(vec![0; W * H]),
        }
    }

    /// Looks at the machine; call after each of its ticks.
    pub fn tick(&mut self, game: &mut Game, view: View) {
        self.whole = view.is_whole();
        if view.rides() {
            self.picture = Arc::new(game.picture().to_vec());
        }
        let game = &*game;
        self.move_camera(view, game.playing());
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
            if let Some(s) = &mut new {
                let before = self.before[slot].filter(|old| s.follows(old));
                s.beat(before.as_ref(), self.ticks, slot);
                if s.is_flying() && self.cockpit.is_none() {
                    self.cockpit = Some(Arc::new(sculpted(game, Kind::Cockpit, s)));
                }
                self.models.entry(s.look()).or_insert_with(|| Arc::new(make_model(game, s)));
            }
            self.now[slot] = new;
        }
        self.follow_ship();
        self.let_in();
        self.tie_ships();
        self.read_tiles(game);

        self.scroll.0 = self.scroll.1;
        let origin = game.stars();
        if let Some(before) = self.star_origin {
            let by = (origin - before + 32_767).rem_euclid(65_535) - 32_767;
            if by.abs() < 16 {
                // Faster when flying through them.
                self.scroll.1 += by as f32 * (1.0 + 2.0 * self.ride.1);
            }
        }
        // Both together, so the count stays small and precise.
        if self.scroll.0.abs() > SPACE_Y {
            let turn = SPACE_Y.copysign(self.scroll.0);
            self.scroll = (self.scroll.0 - turn, self.scroll.1 - turn);
        }
        self.star_origin = Some(origin);
        self.star_light += (1.0 - self.star_light) * 0.08;

        // The camera drifts a little with the ship.
        self.sway.0 = self.sway.1;
        let ship = self.now[49].filter(|s| s.code < 8 && game.playing()).map_or(0.0, |s| s.at.0 - W as f32 / 2.0);
        self.sway.1 += (ship * 0.22 - self.sway.1) * 0.05;
    }

    fn move_camera(&mut self, view: View, playing: bool) {
        let ease = |(_, now): (f32, f32), to: f32| {
            let next = now + (to - now) * 0.07;
            (now, if (to - next).abs() < 0.002 { to } else { next })
        };
        // Between games there is no ship to go along with.
        self.ride = ease(self.ride, f32::from(u8::from(view.rides() && playing)));
        if view.rides() {
            self.first = ease(self.first, f32::from(u8::from(view == View::First)));
        }
    }

    /// Follows the ship, or the middle of a double one, exactly: in first
    /// person what is dead ahead is what a shot will hit.
    fn follow_ship(&mut self) {
        let ships: Vec<f32> = [48, 49].into_iter().filter_map(|i| self.now[i]).filter(Sprite::is_flying).map(|s| s.at.0).collect();
        self.follow.0 = self.follow.1;
        if !ships.is_empty() {
            let to = ships.iter().sum::<f32>() / ships.len() as f32;
            let by = to - (self.follow.1 - self.jump);
            if by.abs() > 4.0 {
                self.jump -= by;
            }
            self.follow.1 = to + self.jump;
        }
        let less = self.jump * 0.1;
        self.jump -= less;
        self.follow.1 -= less;
    }

    /// Enemies that come in at the top of the field begin above the window.
    fn let_in(&mut self) {
        for (i, left) in self.arrivals.iter_mut().enumerate() {
            left.0 = left.1;
            left.1 = (left.1 - 1.0 / ARRIVAL).max(0.0);
            match (self.now[i], self.before[i]) {
                (Some(s), None) if s.at.1 < ENTRY => *left = (1.0, 1.0),
                (None, _) => *left = (0.0, 0.0),
                _ => {}
            }
        }
    }

    /// A captured ship close behind its boss stays that close.
    fn tie_ships(&mut self) {
        for (i, tie) in self.ties.iter_mut().enumerate() {
            let close = match (self.now[i], self.now[BOSSES.start + i]) {
                (Some(ship), Some(boss)) => (ship.at.0 - boss.at.0).abs() < 6.0 && (ship.at.1 - boss.at.1).abs() < 20.0,
                _ => false,
            };
            *tie += (f32::from(u8::from(close)) - *tie) * 0.12;
        }
    }

    fn read_tiles(&mut self, game: &Game) {
        let tiles: Vec<(u8, u8)> = (0..36 * 28).map(|i| game.cell(i % 28, i / 28)).collect();
        // Between games all views are from above.
        let tall = if self.ride.1 < 0.5 { self.tall } else { Tall::default() };
        if tiles == self.tiles && tall == self.written {
            return;
        }
        self.written = tall;
        let (mut text, mut beam) = (Vec::new(), Vec::new());
        let mut bars = vec![0; W * BAR * 2];
        let (mut first, mut last) = (H, 0);
        for (i, (code, colour)) in tiles.iter().copied().enumerate().filter(|t| t.1 .0 != BLANK) {
            let (x, y) = (i % 28 * 8, i / 28 * 8);
            let picture = game.tile_picture(code, colour);
            if (BAR..H - BAR).contains(&y) {
                if BEAM.contains(&code) {
                    (first, last) = (first.min(y), last.max(y + 8));
                    voxel::add(&mut beam, &picture, (8, 8), [x as f32, y as f32, 0.0], Form::Flat);
                } else {
                    let row = (tall.row(y as f32 + 4.0) - 4.0).round();
                    voxel::add(&mut text, &picture, (8, 8), [x as f32, row, 0.0], Form::Flat);
                }
            } else {
                let y = if y < BAR { y } else { y - (H - 2 * BAR) };
                for (row, line) in picture.chunks(8).enumerate() {
                    let start = (y + row) * W + x;
                    bars[start..start + 8].copy_from_slice(line);
                }
            }
        }
        self.beam_rows = (first as f32, last as f32);
        (self.text, self.beam) = (Arc::new(Mesh::new(text)), Arc::new(Mesh::new(beam)));
        (self.bars, self.tiles) = (Arc::new(bars), tiles);
    }

    /// The scene `alpha` of the way from the last tick but one to the last.
    pub fn frame(&mut self, alpha: f32, size: (usize, usize), radar: bool) -> Frame {
        let (w, h) = size;
        let bar_scale = (h / H).min(w / W).max(1);
        let room = if self.whole { self.room } else { [0; 2] };
        let fit = (size, room, self.whole);
        if self.camera.as_ref().is_none_or(|c| c.0 != fit) {
            let bar = BAR * bar_scale;
            let (camera, tall) = if self.whole {
                Camera::fit_tall(size, room.map(|r| r + bar))
            } else {
                (Camera::fit(size, bar), Tall::default())
            };
            self.camera = Some((fit, camera));
            self.tall = tall;
        }
        let mut camera = self.camera.as_ref().expect("just set").1;
        let between = |a: f32, b: f32| a + (b - a) * alpha;
        // Moves aside but keeps looking at the middle of the field.
        let sway = between(self.sway.0, self.sway.1);
        camera.eye[0] += sway;
        let middle = camera.project([W as f32 / 2.0, (self.tall.row(BAR as f32) + (H - BAR) as f32) / 2.0, 0.0])[0];
        camera.shift[0] = -middle;

        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let ride = smooth(between(self.ride.0, self.ride.1));
        let first = smooth(between(self.first.0, self.first.1));
        let either = |pair: [f32; 2]| pair[1] + (pair[0] - pair[1]) * first;
        let follow = between(self.follow.0, self.follow.1);
        // The ship's views have the arcade's field.
        let tall = Tall(self.tall.0 * (1.0 - ride));
        let mut curves = CURVE;
        let mut grown = [1.0; 2];
        if ride > 0.0 {
            let aspect = w as f32 / h as f32;
            let behind = W as f32 / 2.0 + (follow - W as f32 / 2.0) * 0.9;
            let edges = room.map(|r| r as f32 / h as f32);
            let (third, more_behind) = Camera::level([behind, SHIP_Y + 88.0, 52.0], BEHIND, SIDES[1], aspect, edges);
            let (inside, more_inside) = Camera::level([follow, SHIP_Y + 2.0, 6.0], INSIDE, SIDES[0], aspect, edges);
            grown = [1.0 + GROW[0] * (more_inside - 1.0).min(1.0), 1.0 + GROW[1] * (more_behind - 1.0).min(1.0)];
            curves = [curve_for(CURVE[0], inside.eye, INSIDE.0, more_inside), curve_for(CURVE[1], third.eye, BEHIND.0, more_behind)];
            camera = camera.toward(&third.toward(&inside, first), ride);
        }
        let curve = either(curves) * ride;
        let grown = 1.0 + (either(grown) - 1.0) * ride;
        // How high the field is, and how steep.
        let lift = |y: f32| curve * (NOSE_Y - y).max(0.0).powi(2);
        let steep = |y: f32| (2.0 * curve * (NOSE_Y - y).max(0.0)).atan();

        // Messages stand up ahead of the ship.
        let sign = stood(IDENTITY, ride * PI / 2.0);
        let (middle, place) = ([W as f32 / 2.0, 150.0], [follow, 90.0, either([62.0, 34.0])]);
        let at = std::array::from_fn(|k| {
            let from = if k < 2 { middle[k] } else { -1.0 };
            from + (place[k] - from) * ride - sign[0][k] * middle[0] - sign[1][k] * middle[1]
        });
        let mut solids = vec![Solid { mesh: self.text.clone(), at, axes: sign }];
        let (mut lights, mut glows) = (Vec::new(), Vec::new());
        let pixels = |p: [f32; 3]| {
            let [x, y, far] = camera.project(p);
            let scale = camera.zoom[1] * h as f32 / 2.0 / far;
            ((x + 1.0) * w as f32 / 2.0, (1.0 - y) * h as f32 / 2.0, scale, far)
        };
        let mut glow = |at: [f32; 3], radius: f32, rgb: [f32; 3], strength: f32| {
            let (x, y, scale, far) = pixels(at);
            if far < 6.0 {
                return;
            }
            glows.push(Spot { x, y, half: radius * scale, rgba: [rgb[0], rgb[1], rgb[2], strength] });
        };
        for (slot, s) in self.now.iter().enumerate() {
            let Some(s) = s else { continue };
            let old = self.before[slot].filter(|old| s.follows(old)).unwrap_or(*s);
            // A hair apart, so sides that touch don't flicker.
            let mut at = [between(old.at.0, s.at.0), between(old.at.1, s.at.1), slot as f32 * 0.013];
            let turn = tall.turn(old.turn + turned_by(old.turn, s.turn) * alpha, at[1]);
            let y = at[1];
            at[1] = tall.row(y);
            if let (Some(tie), Some(boss)) = (self.ties.get(slot), self.now.get(BOSSES.start + slot).copied().flatten()) {
                let from = self.before[BOSSES.start + slot].filter(|old| boss.follows(old)).unwrap_or(boss);
                let boss = between(from.at.1, boss.at.1);
                at[1] += (tall.row(boss) + y - boss - at[1]) * tie;
            }
            at[2] += lift(at[1]);
            let away = if s.is_shot() && s.colour == 0x09 {
                ((LEAVING.0 - y) / (LEAVING.0 - LEAVING.1)).clamp(0.0, 1.0)
            } else {
                self.arrivals.get(slot).map_or(0.0, |a| between(a.0, a.1))
            };
            if away > 0.0 {
                // Up the field from above, up into the sky from the ship.
                let way = [0.0, ride - 1.0, ride];
                let far = camera.way_out(at, way) * away * away;
                at = std::array::from_fn(|k| at[k] + way[k] * far);
            }
            let hood = if s.is_flying() { ride * first } else { 0.0 };
            let lean = between(old.lean, s.lean) * (1.0 - 0.6 * hood);
            let mut size = between(old.size, s.size) * (1.0 - (1.0 - HOOD_SIZE) * hood);
            if ENEMIES.contains(&slot) {
                size *= grown;
            }
            let mut axes = axes(turn, lean, s.flip, size);
            if s.is_flying() {
                at = std::array::from_fn(|k| at[k] + HOOD[k] * hood);
            } else if s.is_shot() {
                axes = stood(axes, steep(at[1]));
            } else {
                axes = stood(axes, either(STAND) * ride);
            }
            let mesh = self.cockpit.as_ref().filter(|_| hood > 0.5).unwrap_or_else(|| &self.models[&s.look()]);
            solids.push(Solid { mesh: mesh.clone(), at, axes });
            let flicker = 1.0 + 0.12 * (self.ticks as f32 * 1.7 + slot as f32).sin();
            if s.is_shot() {
                let rgb = if s.colour == 0x09 { [0.35, 0.65, 1.0] } else { [1.0, 0.4, 0.3] };
                glow(at, 8.0, rgb, 0.55);
                lights.push(Light { at: [at[0], at[1], at[2] + 5.0], radius: 26.0, rgb: rgb.map(|v| v * 0.7) });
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
                lights.push(Light { at: [at[0], at[1], at[2] + 8.0], radius: reach * 2.2, rgb: rgb.map(|v| v * 1.3) });
            } else if s.code < 8 && !(s.is_flying() && ride * first > 0.5) {
                // The engine.
                let tail = std::array::from_fn(|k| at[k] + axes[1][k] * 8.0);
                glow(tail, 6.0 * flicker, [0.4, 0.6, 1.0], 0.6 * s.size);
            }
        }
        if ride * first > 0.0 {
            // Where shots will go.
            for step in 0..24 {
                let y = NOSE_Y - 22.0 - step as f32 * 9.0;
                glow([follow, y, lift(y)], 1.6, [0.3, 0.8, 1.0], 0.5 * ride * first);
            }
        }
        lights.sort_by(|a, b| b.radius.total_cmp(&a.radius));
        lights.truncate(MAX_LIGHTS);

        let scroll = between(self.scroll.0, self.scroll.1);
        let mut stars = Vec::with_capacity(STARS);
        for star in &self.stars {
            let y = (star.at[1] + scroll).rem_euclid(SPACE_Y) - SPACE_Y * 0.62;
            // Around the ship they are above as well as below.
            let around = (star.at[2] + 480.0) * 1.5;
            let z = star.at[2] + (around + 40.0f32.copysign(around) - star.at[2]) * ride;
            let (x, y, scale, far) = pixels([star.at[0] + W as f32 / 2.0, y, z]);
            let half = (star.half * scale).max(0.6);
            if far < 12.0 || x < -half || y < -half || x > w as f32 + half || y > h as f32 + half {
                continue;
            }
            // Each set is dark for a quarter of the time, as in the arcade.
            let dark = (self.ticks / 32 + u32::from(star.set)).is_multiple_of(4);
            let fade = 1.1 + star.at[2] / 1300.0;
            let fade = fade + ((1.1 - far / 1500.0).max(0.15) - fade) * ride;
            let light = self.star_light * if dark { 0.2 } else { 1.0 } * fade;
            stars.push(Spot { x, y, half, rgba: [star.rgb[0], star.rgb[1], star.rgb[2], light] });
        }
        // Seen from the side the beam needs some height.
        let layers = if ride > 0.0 { [-6.0, 0.0, 6.0].map(|z| z * (1.0 - 0.6 * first)).to_vec() } else { vec![-4.0] };
        let (top, bottom) = self.beam_rows;
        let longer = if bottom > top { (tall.row(bottom) - tall.row(top)) / (bottom - top) } else { 1.0 };
        // It leans as the field curves, from the boss to the ship. In first
        // person it comes in below the eye, not over it.
        let low = 14.0 * ride * first * ((bottom - top) / 80.0).clamp(0.0, 1.0);
        let rise = if bottom > top { (lift(bottom) - low - lift(top)) / (bottom - top) } else { 0.0 };
        let (down, up) = (tall.row(top) - top * longer, lift(top) - top * rise);
        let long = [IDENTITY[0], [0.0, longer, rise], IDENTITY[2]];
        let beams = layers.into_iter().map(|z| Solid { mesh: self.beam.clone(), at: [0.0, down, up + z], axes: long }).collect();
        // From behind the enemies, or from behind the camera.
        let sun = [-0.45, -0.5 + 1.1 * ride, 0.75];
        let radar_scale = (h as f32 * 0.36 / H as f32).min(w as f32 * 0.25 / W as f32);
        let radar = (radar && ride > 0.5).then(|| (self.picture.clone(), radar_scale));
        let (eye, camera, bars) = (camera.eye, camera.rows(), self.bars.clone());
        Frame { size, camera, eye, stars, solids, beams, sun, lights, glows, bars, bar_scale, radar, margin: 0, room }
    }
}

const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Right, down and front of something turned clockwise, then leaning.
fn axes(turn: f32, lean: f32, flip: (bool, bool), size: f32) -> [[f32; 3]; 3] {
    let ((s, c), (ls, lc)) = (turn.sin_cos(), lean.sin_cos());
    let (fx, fy) = (if flip.0 { -size } else { size }, if flip.1 { -size } else { size });
    [[c * lc * fx, s * lc * fx, -ls * fx], [-s * fy, c * fy, 0.0], [c * ls * size, s * ls * size, lc * size]]
}

/// Tips something lying on the field up toward the near end of it.
fn stood(axes: [[f32; 3]; 3], by: f32) -> [[f32; 3]; 3] {
    let (s, c) = by.sin_cos();
    axes.map(|[x, y, z]| [x, y * c + z * s, z * c - y * s])
}

/// A detailed model in the colours the arcade gives this sprite.
fn sculpted(game: &Game, kind: Kind, s: &Sprite) -> Mesh {
    let (code, places) = kind.colours_at();
    let picture = game.sprite_picture(code, s.colour);
    Mesh::new(sculpt::model(kind, places.map(|(x, y)| picture[y * 16 + x]), s.look().4))
}

fn make_model(game: &Game, s: &Sprite) -> Mesh {
    if let Some(kind) = s.kind() {
        return sculpted(game, kind, s);
    }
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
    fn standing_enemies_face_the_ship() {
        let up = stood(IDENTITY, PI / 2.0);
        // The front looks down the field, and the top is up.
        assert!((up[2][1] - 1.0).abs() < 1e-5 && (up[1][2] + 1.0).abs() < 1e-5);
    }

    #[test]
    fn dead_ahead_is_the_middle_of_first_person() {
        let cam = Camera::level([60.0, SHIP_Y, 6.0], INSIDE, SIDES[0], 16.0 / 9.0, [0.0; 2]).0;
        let [near, far] = [240.0, 30.0].map(|y| cam.project([60.0, y, 0.0]));
        assert!(near[0].abs() < 1e-5 && far[0].abs() < 1e-5);
        assert!(cam.project([80.0, 100.0, 0.0])[0] > 0.0, "right is right");
        // What is far shows higher than what is near.
        assert!(near[1] < far[1]);
    }

    #[test]
    fn arriving_enemies_start_above_the_window() {
        for ride in [0.0, 0.5, 1.0] {
            let above = Camera::fit((1080, 1920), 64);
            let (behind, _) = Camera::level([112.0, SHIP_Y + 88.0, 52.0], BEHIND, SIDES[1], 0.5625, [0.0; 2]);
            let cam = above.toward(&behind, ride);
            let (at, way) = ([112.0, 16.0, 40.0 * ride], [0.0, ride - 1.0, ride]);
            assert!(cam.project(at)[1] < 1.0);
            let far = cam.way_out(at, way);
            let y = cam.project([112.0, 16.0 + way[1] * far, at[2] + way[2] * far])[1];
            assert!((1.07..1.1).contains(&y), "{ride}: {y}");
        }
    }

    #[test]
    fn upright_ship_views_fill_the_height() {
        // An iPhone 11, with its camera and the controls.
        for (curve, eye, seen, sides) in [(CURVE[0], [112.0, SHIP_Y + 2.0, 6.0], INSIDE, SIDES[0]), (CURVE[1], [112.0, SHIP_Y + 88.0, 52.0], BEHIND, SIDES[1])] {
            let wide = Camera::level(eye, seen, sides, 16.0 / 9.0, [0.0; 2]);
            assert!((wide.1 - 1.0).abs() < 1e-5 && (curve_for(curve, eye, seen.0, wide.1) - curve).abs() < 1e-6);
            let (cam, more) = Camera::level(eye, seen, sides, 828.0 / 1792.0, [0.054, 0.132]);
            let z = curve_for(curve, eye, seen.0, more) * (NOSE_Y - FAR_ROW).powi(2);
            let up = cam.project([112.0, FAR_ROW, z])[1];
            assert!((0.3..0.75).contains(&up), "bosses at {up}");
        }
    }

    #[test]
    fn the_ships_camera_smooths_jumps_but_not_steering() {
        let mut scene = Scene::new();
        let ship = |x: f32| Sprite {
            code: 6, colour: 9, tall: false, wide: false, flip: (false, false), at: (x, SHIP_Y), turn: 0.0, lean: 0.0, wings: 0.0, size: 1.0,
        };
        scene.now[49] = Some(ship(112.0));
        for step in 0..40 {
            let x = 112.0 + step as f32 * 1.5;
            scene.now[49] = Some(ship(x));
            scene.follow_ship();
            assert!((scene.follow.1 - x).abs() < 0.01);
        }
        scene.now[49] = Some(ship(30.0));
        for _ in 0..90 {
            scene.follow_ship();
            assert!((scene.follow.1 - scene.follow.0).abs() < 16.0);
        }
        assert!((scene.follow.1 - 30.0).abs() < 0.1);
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
    fn the_remaster_fills_tall_windows_only() {
        let (_, tall) = Camera::fit_tall((1920, 1080), [48, 48]);
        assert_eq!(tall, Tall::default());
        // An iPhone 11, with room for its camera and the controls.
        let (size, edges) = ((828, 1792), [96 + 48, 240 + 48]);
        let (cam, tall) = Camera::fit_tall(size, edges);
        assert!((60.0..180.0).contains(&tall.0), "{tall:?}");
        let pixel = |y: f32| (1.0 - cam.project([112.0, tall.row(y), 0.0])[1]) * size.1 as f32 / 2.0;
        assert!((pixel(16.0) - edges[0] as f32).abs() < 30.0, "{}", pixel(16.0));
        assert!((pixel(272.0) - (size.1 - edges[1]) as f32).abs() < 30.0, "{}", pixel(272.0));
        let wide = cam.project([224.0, 272.0, 0.0])[0];
        assert!((0.94..0.97).contains(&wide), "{wide}");
    }

    #[test]
    fn stars_and_angles_go_the_short_way() {
        assert!((turned_by(3.0, -3.0) - (TAU - 6.0)).abs() < 1e-5);
        assert!((turned_by(-3.0, 3.0) + (TAU - 6.0)).abs() < 1e-5);
    }
}
