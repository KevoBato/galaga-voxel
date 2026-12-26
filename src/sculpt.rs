//! The detailed ships and enemies, built from rounded solids. They have
//! `FINE` cubes to an arcade pixel and take their colours from the game.
//!
//! Places are in arcade pixels: x from the middle column of the arcade's
//! picture, y from its top, z toward the viewer.
use crate::voxel::FLOATS;

/// Cubes along an arcade pixel.
const FINE: i32 = 3;
/// The first and last cube each way.
const LOW: [i32; 3] = [-10 * FINE, -2 * FINE, -6 * FINE];
const HIGH: [i32; 3] = [10 * FINE, 18 * FINE, 8 * FINE];
const SIZE: [i32; 3] = [HIGH[0] - LOW[0] + 1, HIGH[1] - LOW[1] + 1, HIGH[2] - LOW[2] + 1];

/// Steps from wings spread to wings raised.
pub const POSES: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Fighter,
    /// The fighter from inside: without the fin, which would be in the way.
    Cockpit,
    Boss,
    Butterfly,
    Bee,
    Bird,
    Scorpion,
    Raider,
    Dragonfly,
    /// Its blades are in one of three places.
    Satellite(u8),
    Saucer,
}

impl Kind {
    /// What a sprite code shows, if there is a model of it.
    pub fn of(code: u8) -> Option<Self> {
        if code & 7 == 7 && code > 0x1F {
            return None;
        }
        Some(match code & 0x78 {
            0x00 => Self::Fighter,
            0x08 => Self::Boss,
            0x10 => Self::Butterfly,
            0x18 => Self::Bee,
            0x50 => Self::Bird,
            0x58 => Self::Scorpion,
            0x60 => Self::Raider,
            0x68 => Self::Dragonfly,
            0x70 => Self::Satellite((code & 7) % 3),
            0x78 => Self::Saucer,
            _ => return None,
        })
    }

    pub fn has_wings(self) -> bool {
        matches!(self, Self::Boss | Self::Butterfly | Self::Bee | Self::Bird | Self::Dragonfly)
    }

    /// The sprite whose colours are used, and where in it (column, row) each
    /// of the model's three colours is.
    pub fn colours_at(self) -> (u8, [(usize, usize); 3]) {
        match self {
            Self::Fighter | Self::Cockpit => (0x06, [(7, 0), (6, 9), (4, 8)]),
            Self::Boss => (0x0E, [(7, 4), (6, 2), (7, 7)]),
            Self::Butterfly => (0x16, [(3, 5), (7, 9), (7, 7)]),
            Self::Bee => (0x1E, [(3, 11), (7, 6), (7, 8)]),
            Self::Bird => (0x56, [(7, 3), (2, 5), (7, 13)]),
            Self::Scorpion => (0x5E, [(3, 5), (6, 3), (7, 8)]),
            Self::Raider => (0x66, [(7, 2), (4, 5), (7, 6)]),
            Self::Dragonfly => (0x6E, [(5, 2), (7, 9), (4, 7)]),
            Self::Satellite(_) => (0x70, [(4, 1), (11, 2), (12, 2)]),
            Self::Saucer => (0x7E, [(6, 0), (7, 0), (7, 3)]),
        }
    }
}

/// A colour (0xRRGGBB), and how much it shines by itself.
#[derive(Clone, Copy)]
struct Ink(u32, f32);

impl Ink {
    /// Toward black (0) or white (2).
    fn shade(self, k: f32) -> Self {
        let part = |s: u32| {
            let v = ((self.0 >> s) & 0xFF) as f32;
            (if k <= 1.0 { v * k } else { v + (255.0 - v) * (k - 1.0) }) as u32
        };
        Self(part(16) << 16 | part(8) << 8 | part(0), self.1)
    }

    fn shining(self, by: f32) -> Self {
        Self(self.0, by)
    }
}

const DARK: Ink = Ink(0x20_24_30, 0.0);
const GLINT: Ink = Ink(0xFF_FF_FF, 0.7);
const FIRE: Ink = Ink(0xFF_C0_60, 0.9);

type P = [f32; 3];

struct Block {
    /// 0 where empty, else one more than the place in `inks`.
    cells: Vec<u8>,
    inks: Vec<Ink>,
    /// What is added on the right is added on the left too.
    paired: bool,
    /// Only colours what is there already.
    painting: bool,
}

impl Block {
    fn new() -> Self {
        Self { cells: vec![0; (SIZE[0] * SIZE[1] * SIZE[2]) as usize], inks: Vec::new(), paired: true, painting: false }
    }

    fn index(c: [i32; 3]) -> Option<usize> {
        let k: [i32; 3] = std::array::from_fn(|i| c[i] - LOW[i]);
        (0..3).all(|i| (0..SIZE[i]).contains(&k[i])).then(|| ((k[2] * SIZE[1] + k[1]) * SIZE[0] + k[0]) as usize)
    }

    fn at(&self, c: [i32; 3]) -> u8 {
        Self::index(c).map_or(0, |i| self.cells[i])
    }

    /// Fills where `inside` says so, between `low` and `high`.
    fn fill(&mut self, low: P, high: P, ink: Ink, inside: impl Fn(P) -> bool) {
        self.inks.push(ink);
        let number = self.inks.len() as u8;
        let from: [i32; 3] = std::array::from_fn(|i| ((low[i] * FINE as f32).floor() as i32).max(LOW[i]));
        let to: [i32; 3] = std::array::from_fn(|i| ((high[i] * FINE as f32).ceil() as i32).min(HIGH[i]));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    if !inside([x, y, z].map(|v| v as f32 / FINE as f32)) {
                        continue;
                    }
                    for side in [x, -x].into_iter().take(1 + usize::from(self.paired)) {
                        if let Some(i) = Self::index([side, y, z]) {
                            if !self.painting || self.cells[i] != 0 {
                                self.cells[i] = number;
                            }
                        }
                    }
                }
            }
        }
    }

    fn ball(&mut self, c: P, r: P, ink: Ink) {
        let (low, high) = (std::array::from_fn(|i| c[i] - r[i]), std::array::from_fn(|i| c[i] + r[i]));
        self.fill(low, high, ink, |p| (0..3).map(|i| ((p[i] - c[i]) / r[i]).powi(2)).sum::<f32>() <= 1.0);
    }

    /// A round rod from `a` to `b`, of a thickness at each end.
    fn limb(&mut self, a: P, b: P, (ra, rb): (f32, f32), ink: Ink) {
        let r = ra.max(rb);
        let (low, high) = (std::array::from_fn(|i| a[i].min(b[i]) - r), std::array::from_fn(|i| a[i].max(b[i]) + r));
        let along: P = std::array::from_fn(|i| b[i] - a[i]);
        let long = along.iter().map(|v| v * v).sum::<f32>().max(1e-6);
        self.fill(low, high, ink, |p| {
            let t = ((0..3).map(|i| (p[i] - a[i]) * along[i]).sum::<f32>() / long).clamp(0.0, 1.0);
            let away = (0..3).map(|i| (p[i] - a[i] - along[i] * t).powi(2)).sum::<f32>();
            away <= (ra + (rb - ra) * t).powi(2)
        });
    }

    /// Rods end to end through (place, thickness).
    fn chain(&mut self, points: &[(P, f32)], ink: Ink) {
        for w in points.windows(2) {
            self.limb(w[0].0, w[1].0, (w[0].1, w[1].1), ink);
        }
    }

    fn slab(&mut self, low: P, high: P, ink: Ink) {
        self.fill(low, high, ink, |p| (0..3).all(|i| p[i] >= low[i] - 0.01 && p[i] <= high[i] + 0.01));
    }

    fn wing(&mut self, w: &Wing, outline: &[[f32; 2]], ink: Ink) {
        let (s, c) = w.raise.sin_cos();
        let inside = |p: P| {
            let (x, z) = (p[0] - w.hinge[0], p[2] - w.hinge[1]);
            let (out, off) = (x * c + z * s, z * c - x * s);
            // Arched, and thinner toward the tip.
            let off = off - w.arch * (1.0 - ((out - 3.0) / 3.0).powi(2));
            off.abs() <= (w.thick * (1.0 - out / 11.0)).max(0.26) && within(outline, [out + w.hinge[0], p[1]])
        };
        self.fill([w.hinge[0] - 1.5, -2.0, -6.0], [10.0, 18.0, 8.0], ink, inside);
    }

    /// Recolours what `add` covers instead of adding to it.
    fn paint(&mut self, add: impl FnOnce(&mut Self)) {
        self.painting = true;
        add(self);
        self.painting = false;
    }

    /// Triangles, as `voxel::model` gives them.
    fn mesh(&self) -> Vec<f32> {
        const SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
        let mut out = Vec::new();
        for z in LOW[2]..=HIGH[2] {
            for y in LOW[1]..=HIGH[1] {
                for x in LOW[0]..=HIGH[0] {
                    let cell = self.at([x, y, z]);
                    let open = |n: &[i32; 3]| self.at([x + n[0], y + n[1], z + n[2]]) == 0;
                    if cell == 0 || !SIDES.iter().any(open) {
                        continue;
                    }
                    let (round, crowd) = self.surroundings([x, y, z]);
                    let Ink(rgb, shine) = self.inks[cell as usize - 1];
                    let dim = if shine > 0.5 { 1.0 } else { (1.42 - crowd * 0.75).clamp(0.55, 1.06) };
                    let colour = [16, 8, 0].map(|s| (((rgb >> s) & 0xFF) as f32 / 255.0 * dim).min(1.0));
                    for (side, n) in SIDES.iter().enumerate().filter(|s| open(s.1)) {
                        // Between the cube's own side and the shape's.
                        let normal: P = std::array::from_fn(|k| n[k] as f32 * 0.55 + round[k] * 0.75);
                        let (a, b) = ((side / 2 + 1) % 3, (side / 2 + 2) % 3);
                        for (da, db) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                            let mut c = [x, y, z];
                            c[side / 2] += i32::from(side % 2 == 0);
                            c[a] += da;
                            c[b] += db;
                            // The picture's middle is half a pixel right of its middle column.
                            let from = [-0.5, -8.0, 0.0];
                            out.extend((0..3).map(|k| (c[k] as f32 - 0.5) / FINE as f32 + from[k]));
                            out.extend(normal);
                            out.extend(colour);
                            out.push(shine);
                        }
                    }
                }
            }
        }
        debug_assert_eq!(out.len() % (FLOATS * 6), 0);
        out
    }

    /// Which way the shape faces here, and how much of the space near is full.
    fn surroundings(&self, c: [i32; 3]) -> (P, f32) {
        let (mut away, mut full) = ([0.0; 3], 0.0);
        for dz in -2..=2i32 {
            for dy in -2..=2i32 {
                for dx in -2..=2i32 {
                    if self.at([c[0] + dx, c[1] + dy, c[2] + dz]) != 0 {
                        full += 1.0 / 125.0;
                        for (a, d) in away.iter_mut().zip([dx, dy, dz]) {
                            *a -= d as f32;
                        }
                    }
                }
            }
        }
        let long = away.iter().map(|v| v * v).sum::<f32>().sqrt();
        (if long > 1.0 { away.map(|v| v / long) } else { [0.0; 3] }, full)
    }
}

/// How a wing sits: where it joins (x and z), how far it is raised toward the
/// viewer, its thickness from the middle, and how much it bulges.
struct Wing {
    hinge: [f32; 2],
    raise: f32,
    thick: f32,
    arch: f32,
}

/// Whether a point is inside an outline.
fn within(outline: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut inside = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Builds a model in the colours `kind.colours_at` names; `pose` goes from 0,
/// wings spread, to `POSES` less one, wings raised.
pub fn model(kind: Kind, colours: [u32; 3], pose: u8) -> Vec<f32> {
    let inks = colours.map(|c| Ink(c & 0xFF_FFFF, 0.0));
    let t = f32::from(pose.min(POSES - 1)) / f32::from(POSES - 1);
    let mut b = Block::new();
    match kind {
        Kind::Fighter => fighter(&mut b, inks, true),
        Kind::Cockpit => fighter(&mut b, inks, false),
        Kind::Boss => boss(&mut b, inks, t),
        Kind::Butterfly => butterfly(&mut b, inks, t),
        Kind::Bee => bee(&mut b, inks, t),
        Kind::Bird => bird(&mut b, inks, t),
        Kind::Scorpion => scorpion(&mut b, inks),
        Kind::Raider => raider(&mut b, inks),
        Kind::Dragonfly => dragonfly(&mut b, inks, t),
        Kind::Satellite(turn) => satellite(&mut b, inks, turn),
        Kind::Saucer => saucer(&mut b, inks),
    }
    b.mesh()
}

fn fighter(b: &mut Block, [white, red, blue]: [Ink; 3], fin: bool) {
    // Wings, swept back and drooping a little.
    let w = Wing { hinge: [1.0, 0.1], raise: -0.10, thick: 0.95, arch: 0.1 };
    b.wing(&w, &[[0.0, 6.5], [1.8, 7.5], [7.2, 11.3], [7.2, 13.6], [5.2, 13.2], [3.8, 12.6], [0.0, 13.6]], white);
    b.paint(|b| b.wing(&w, &[[3.0, 9.0], [7.2, 11.9], [7.2, 12.5], [3.0, 9.8]], white.shade(0.72)));
    // The body, from its needle to the engines.
    b.chain(
        &[([0.0, 0.2, 0.2], 0.4), ([0.0, 3.0, 0.3], 0.65), ([0.0, 3.6, 0.4], 1.2), ([0.0, 8.5, 0.6], 2.0), ([0.0, 13.6, 0.4], 1.6)],
        white,
    );
    b.paint(|b| {
        for y in [5.1, 11.4] {
            b.slab([0.0, y, -3.0], [2.2, y + 0.3, 4.0], white.shade(0.72));
        }
        // The red arrow on its back.
        b.wing(&Wing { thick: 4.0, raise: 0.0, arch: 0.0, ..w }, &[[-1.0, 9.1], [0.0, 9.1], [1.9, 10.6], [1.9, 11.7], [0.0, 10.2], [-1.0, 10.2]], red);
    });
    b.ball([0.0, 6.9, 2.0], [0.95, 1.9, 1.0], blue.shade(0.75).shining(0.2));
    b.paint(|b| b.ball([0.0, 6.1, 2.8], [0.4, 0.75, 0.6], blue.shade(1.75).shining(0.5)));
    if fin {
        b.fill([0.0, 10.5, 1.5], [0.4, 15.4, 5.0], white, |p| p[1] - 10.8 > (p[2] - 1.5) * 1.15 && p[1] < 13.8 + p[2] * 0.3);
        b.paint(|b| b.slab([0.0, 10.5, 3.6], [0.5, 16.0, 5.0], red));
    }
    // Guns by the body and at the wing tips.
    b.limb([4.0, 5.6, 0.2], [4.0, 11.6, 0.2], (0.6, 0.85), white);
    b.paint(|b| b.slab([3.0, 4.5, -1.5], [5.0, 7.0, 2.0], red));
    b.slab([3.0, 8.0, -0.4], [3.4, 9.8, 0.9], blue);
    b.limb([7.0, 8.4, -0.5], [7.0, 14.8, -0.5], (0.55, 0.8), white);
    b.paint(|b| b.slab([6.0, 7.5, -2.0], [8.0, 10.2, 1.0], red));
    // Engines.
    b.limb([2.5, 11.4, 0.3], [2.5, 13.0, 0.3], (0.7, 1.1), white.shade(0.85));
    b.limb([2.5, 13.2, 0.3], [2.5, 14.0, 0.3], (1.15, 1.2), red);
    b.limb([2.5, 14.6, 0.3], [2.5, 15.1, 0.3], (0.9, 0.9), DARK);
    b.ball([2.5, 15.5, 0.3], [0.6, 0.5, 0.6], FIRE);
}

/// An eye with a glint, looking up and out.
fn eye(b: &mut Block, at: P, r: f32, ink: Ink) {
    b.ball(at, [r; 3], ink.shining(0.18));
    b.paint(|b| b.ball([at[0] + r * 0.3, at[1] - r * 0.45, at[2] + r * 0.8], [r * 0.42; 3], GLINT));
}

fn boss(b: &mut Block, [shell, mark, body]: [Ink; 3], t: f32) {
    // Its great arms, open or closed round it.
    let point = |open: P, shut: P| -> P { std::array::from_fn(|i| mix(open[i], shut[i], t)) };
    let arm = [
        (point([1.8, 6.6, 0.6], [1.8, 6.6, 0.6]), 1.5),
        (point([4.6, 6.4, 1.6], [4.2, 6.4, 1.8]), 1.6),
        (point([6.4, 8.2, 1.8], [5.4, 8.4, 2.4]), 1.55),
        (point([6.3, 12.2, 1.2], [4.7, 11.8, 2.4]), 1.6),
        (point([5.4, 14.8, 0.6], [2.4, 14.4, 2.2]), 0.8),
        (point([4.9, 15.9, 0.4], [0.9, 15.7, 2.0]), 0.4),
    ];
    b.chain(&arm, shell);
    let ridge = |(p, r): (P, f32), out: f32| ([p[0] + out, p[1], p[2] + r * 0.72], 0.75);
    b.chain(&[ridge(arm[1], 0.2), ridge(arm[2], 0.3)], shell.shade(1.35));
    b.chain(&[ridge(arm[2], -0.3), ridge(arm[3], -0.1)], mark);
    // A spike on each shoulder.
    b.limb(point([6.4, 6.9, 1.8], [5.6, 6.9, 2.2]), point([8.0, 6.6, 2.4], [7.0, 6.2, 2.8]), (0.8, 0.3), shell.shade(1.2));
    // Body, banded, with a ridge along it.
    b.ball([0.0, 7.4, 0.7], [2.9, 3.0, 3.0], body);
    b.paint(|b| {
        for y in [6.2, 7.7, 9.2] {
            b.slab([0.0, y, -4.0], [3.2, y + 0.3, 5.0], body.shade(0.66));
        }
    });
    b.limb([0.0, 5.6, 3.3], [0.0, 9.0, 2.9], (0.5, 0.35), body.shade(1.45));
    // Sting.
    b.limb([1.0, 9.4, 0.6], [1.0, 11.9, 0.0], (0.6, 0.35), mark);
    // Head, tufts, eyes and feelers.
    b.ball([0.0, 3.6, 1.3], [2.5, 1.7, 2.0], shell);
    b.chain(&[([1.7, 3.2, 1.2], 0.9), ([3.3, 2.3, 1.3], 0.6), ([4.0, 1.8, 1.6], 0.35)], shell);
    b.limb([0.0, 2.6, 2.7], [0.0, 4.6, 3.3], (0.4, 0.45), shell.shade(1.35));
    eye(b, [1.5, 2.9, 2.5], 1.15, mark);
    b.chain(&[([0.9, 2.2, 1.6], 0.4), ([1.0, 0.9, 2.4], 0.3), ([1.3, -0.2, 3.3], 0.3)], shell);
    b.ball([1.3, -0.4, 3.5], [0.55; 3], mark.shining(0.25));
}

fn butterfly(b: &mut Block, [wing, body, face]: [Ink; 3], t: f32) {
    let raise = mix(0.10, 0.85, t);
    let hind = Wing { hinge: [1.0, 0.2], raise: raise * 0.85 - 0.05, thick: 0.55, arch: 0.25 };
    let lower = [[0.6, 8.4], [3.6, 8.7], [5.6, 9.7], [6.1, 11.0], [5.0, 12.5], [3.5, 12.6], [2.4, 11.2], [0.6, 10.0]];
    b.wing(&hind, &lower, wing.shade(0.8));
    b.paint(|b| b.wing(&hind, &[[3.2, 10.1], [4.6, 10.2], [5.0, 11.2], [4.2, 11.8], [3.3, 11.2]], face));
    let fore = Wing { hinge: [1.0, 0.9], raise, thick: 0.65, arch: 0.4 };
    let upper = [[0.6, 6.0], [2.6, 5.4], [3.7, 3.3], [4.8, 2.7], [6.3, 3.6], [6.6, 5.8], [6.0, 7.8], [4.6, 9.0], [0.6, 8.8]];
    b.wing(&fore, &upper, wing);
    b.paint(|b| {
        // A dark edge, veins and a spot.
        b.wing(&fore, &[[5.7, 2.9], [6.8, 2.9], [6.8, 8.0], [4.7, 9.2], [4.4, 8.5], [5.4, 7.4], [6.0, 5.6]], wing.shade(0.62));
        b.wing(&fore, &[[1.2, 7.0], [5.2, 4.6], [5.2, 5.0], [1.2, 7.4]], wing.shade(0.62));
        b.wing(&fore, &[[1.2, 7.7], [5.0, 7.0], [5.0, 7.4], [1.2, 8.1]], wing.shade(0.62));
        b.wing(&fore, &[[3.7, 5.7], [4.5, 5.5], [4.7, 6.3], [3.9, 6.5]], face);
    });
    // Body, banded and narrowing.
    b.chain(&[([0.0, 8.4, 0.8], 1.65), ([0.0, 10.4, 0.5], 1.45), ([0.0, 12.4, 0.1], 0.7)], body);
    b.paint(|b| {
        b.slab([0.0, 9.9, -2.0], [2.0, 10.8, 3.0], face);
        b.slab([0.0, 8.9, -2.0], [2.0, 9.2, 3.0], body.shade(0.6));
        b.slab([0.0, 11.7, -2.0], [2.0, 12.0, 3.0], body.shade(0.6));
    });
    b.ball([0.0, 7.3, 1.2], [1.8, 1.5, 1.9], face);
    b.ball([0.0, 5.5, 1.5], [2.1, 1.4, 1.7], face);
    eye(b, [1.35, 5.1, 2.4], 0.95, wing);
    b.chain(&[([0.8, 4.6, 1.9], 0.35), ([1.0, 3.2, 2.7], 0.3), ([1.7, 2.3, 3.4], 0.3)], body);
    b.ball([1.8, 2.2, 3.5], [0.5; 3], body.shade(1.4));
    // Legs, held in below.
    for (y, out) in [(7.0, 2.8), (8.2, 3.0)] {
        b.chain(&[([1.0, y, 0.0], 0.35), ([out, y - 0.4, -1.2], 0.3), ([out - 0.6, y + 0.8, -2.3], 0.28)], body.shade(0.7));
    }
}

fn bee(b: &mut Block, [wing, body, stripe]: [Ink; 3], t: f32) {
    let raise = mix(0.12, 0.95, t);
    let hind = Wing { hinge: [1.2, 0.8], raise: raise * 0.7, thick: 0.42, arch: 0.1 };
    b.wing(&hind, &[[0.6, 8.2], [2.4, 8.6], [4.2, 11.0], [4.3, 13.2], [3.2, 13.6], [2.2, 12.2], [0.6, 9.4]], wing.shade(0.7));
    let fore = Wing { hinge: [1.2, 1.5], raise, thick: 0.5, arch: 0.3 };
    b.wing(&fore, &[[0.6, 6.4], [2.6, 6.6], [4.8, 8.4], [6.2, 10.4], [6.3, 12.2], [5.2, 13.1], [3.8, 12.6], [2.4, 10.2], [0.6, 8.4]], wing);
    b.paint(|b| {
        b.wing(&fore, &[[0.8, 6.4], [2.6, 6.4], [4.8, 8.2], [6.4, 10.4], [6.4, 11.4], [5.6, 10.9], [4.3, 9.0], [2.3, 7.2]], wing.shade(1.4));
        b.wing(&fore, &[[1.4, 7.6], [4.9, 11.6], [4.7, 12.0], [1.2, 8.0]], wing.shade(0.62));
    });
    // Striped tail with a sting.
    b.chain(&[([0.0, 13.2, -0.1], 0.5), ([0.0, 14.3, -0.6], 0.25)], DARK);
    b.ball([0.0, 10.3, 0.4], [2.05, 3.3, 2.2], stripe);
    b.paint(|b| {
        b.slab([0.0, 9.9, -3.0], [2.6, 11.0, 4.0], body);
        b.slab([0.0, 12.2, -3.0], [2.6, 12.8, 4.0], body);
    });
    // Furry shoulders, and the head.
    b.ball([0.0, 7.0, 1.2], [2.15, 1.7, 2.2], body);
    b.limb([0.0, 6.4, 3.1], [0.0, 7.8, 3.0], (0.55, 0.45), body.shade(1.5));
    b.ball([0.0, 4.8, 1.4], [1.8, 1.4, 1.7], body);
    eye(b, [1.3, 4.5, 2.2], 0.95, stripe);
    b.chain(&[([0.5, 3.8, 2.0], 0.32), ([0.6, 2.7, 2.9], 0.28)], body.shade(0.8));
    b.ball([0.6, 2.5, 3.1], [0.42; 3], stripe);
    // Front legs reaching ahead, the others below.
    b.chain(&[([1.3, 6.2, 0.8], 0.45), ([2.7, 5.2, 1.4], 0.38), ([4.1, 3.2, 1.2], 0.32)], wing);
    for y in [7.6, 9.0] {
        b.chain(&[([1.2, y, -0.4], 0.35), ([2.9, y, -1.5], 0.3), ([2.3, y + 1.3, -2.8], 0.28)], wing.shade(0.75));
    }
}

fn bird(b: &mut Block, [crest, wing, body]: [Ink; 3], t: f32) {
    let w = Wing { hinge: [1.0, 0.6], raise: mix(0.05, 0.55, t), thick: 0.7, arch: 0.5 };
    b.wing(&w, &[[0.6, 5.6], [3.0, 6.4], [4.6, 7.0], [5.2, 9.4], [3.4, 10.2], [0.6, 9.0]], body);
    b.paint(|b| b.wing(&w, &[[1.0, 7.6], [4.8, 8.0], [4.8, 8.4], [1.0, 8.0]], body.shade(0.65)));
    b.wing(&w, &[[4.4, 3.4], [5.6, 3.8], [5.7, 8.2], [4.4, 9.8], [2.9, 11.9], [2.3, 11.8], [2.4, 10.4], [4.2, 8.0]], wing);
    b.chain(&[([0.0, 7.2, 0.9], 1.7), ([0.0, 9.5, 0.6], 1.0), ([0.0, 13.6, 0.0], 0.45)], body);
    b.wing(&Wing { hinge: [0.0, -0.1], raise: 0.0, thick: 0.4, arch: 0.0 }, &[[-1.0, 11.6], [0.2, 11.6], [1.5, 14.0], [-1.0, 13.6]], body.shade(0.8));
    b.ball([0.0, 5.3, 1.6], [2.4, 1.5, 1.8], crest);
    b.limb([0.0, 4.4, 2.4], [0.0, 2.9, 1.6], (0.9, 0.3), crest.shade(1.25));
    b.limb([0.0, 4.6, 3.0], [0.0, 7.2, 2.7], (0.5, 0.35), crest.shade(0.75));
    eye(b, [1.4, 4.9, 2.7], 0.75, wing);
}

fn scorpion(b: &mut Block, [claw, feeler, body]: [Ink; 3]) {
    b.chain(&[([0.0, 6.2, 0.6], 1.2), ([0.0, 8.0, 0.8], 1.7), ([0.0, 10.4, 0.6], 1.3)], body);
    b.paint(|b| {
        for y in [7.0, 8.3, 9.6] {
            b.slab([0.0, y, -2.0], [2.0, y + 0.3, 4.0], body.shade(0.62));
        }
    });
    // Arms and pincers.
    b.chain(&[([1.0, 8.3, 0.4], 0.6), ([2.9, 7.8, 0.9], 0.7), ([3.6, 6.0, 1.3], 0.75)], claw.shade(0.8));
    b.ball([3.8, 5.4, 1.4], [1.35, 1.3, 1.1], claw);
    b.limb([4.7, 5.0, 1.4], [5.2, 3.4, 1.6], (0.75, 0.3), claw);
    b.limb([3.0, 5.0, 1.4], [2.9, 3.6, 1.6], (0.65, 0.3), claw);
    for y in [7.6, 9.0, 10.2] {
        b.chain(&[([1.0, y, 0.2], 0.35), ([2.8, y + 0.4, 0.3], 0.3), ([3.5, y + 1.6, -1.4], 0.28)], body.shade(0.7));
    }
    b.limb([0.9, 5.4, 1.2], [1.1, 3.2, 1.9], (0.4, 0.3), feeler);
    eye(b, [0.75, 5.6, 1.7], 0.6, feeler);
    // The tail curls up over its back.
    b.paired = false;
    let tail = [
        ([0.0, 11.0, 0.7], 0.95), ([-0.4, 12.6, 1.6], 0.85), ([-1.4, 13.6, 3.0], 0.75), ([-2.6, 13.2, 4.6], 0.65),
        ([-3.3, 11.8, 5.6], 0.55),
    ];
    b.chain(&tail, body);
    for (p, r) in &tail[1..4] {
        b.ball(*p, [r + 0.2; 3], body.shade(1.25));
    }
    b.limb([-3.4, 11.5, 5.7], [-3.5, 9.9, 5.4], (0.65, 0.2), claw);
    b.paired = true;
}

fn raider(b: &mut Block, [hull, edge, core]: [Ink; 3]) {
    let w = Wing { hinge: [1.0, 0.3], raise: -0.12, thick: 1.0, arch: 0.2 };
    b.wing(&w, &[[0.0, 4.5], [2.5, 5.0], [4.4, 7.6], [5.6, 9.4], [5.6, 12.9], [4.8, 12.9], [4.2, 10.9], [2.2, 10.2], [0.0, 11.4]], hull);
    b.chain(&[([1.2, 4.6, 0.6], 0.8), ([2.6, 5.6, 0.5], 0.8), ([3.7, 7.2, 0.3], 0.65)], edge);
    b.limb([5.2, 8.6, 0.0], [5.2, 13.0, -0.2], (0.7, 0.35), hull.shade(1.2));
    b.chain(&[([0.0, 2.0, 0.5], 0.35), ([0.0, 4.2, 0.7], 0.9), ([0.0, 8.0, 1.0], 1.9), ([0.0, 11.6, 0.6], 1.1), ([0.0, 13.6, 0.3], 0.5)], hull);
    b.paint(|b| b.slab([0.0, 9.9, -2.0], [2.2, 10.2, 4.0], hull.shade(0.62)));
    b.ball([0.0, 7.0, 2.6], [0.8, 1.6, 1.0], core.shining(0.25));
    b.slab([0.0, 8.7, 1.8], [1.7, 9.4, 2.9], core);
    b.paint(|b| b.ball([0.0, 6.2, 3.4], [0.4, 0.5, 0.5], GLINT));
    b.ball([1.6, 11.0, 0.3], [0.6, 0.6, 0.6], FIRE);
}

fn dragonfly(b: &mut Block, [head, body, hind]: [Ink; 3], t: f32) {
    let back = Wing { hinge: [0.6, 0.9], raise: mix(0.45, -0.05, t), thick: 0.42, arch: 0.1 };
    b.wing(&back, &[[0.4, 6.8], [6.4, 6.8], [6.0, 7.9], [4.2, 8.9], [2.0, 8.6], [0.4, 7.8]], hind);
    b.paint(|b| b.wing(&back, &[[0.4, 7.3], [6.0, 7.2], [6.0, 7.6], [0.4, 7.7]], hind.shade(0.65)));
    let front = Wing { hinge: [0.6, 1.4], raise: mix(0.0, 0.5, t), thick: 0.45, arch: 0.2 };
    b.wing(&front, &[[0.4, 5.6], [4.0, 4.8], [7.4, 4.9], [7.6, 5.8], [6.2, 6.8], [0.4, 7.0]], body);
    b.paint(|b| {
        b.wing(&front, &[[0.4, 6.0], [7.0, 5.5], [7.0, 5.8], [0.4, 6.4]], body.shade(0.6));
        b.wing(&front, &[[5.8, 4.7], [6.6, 4.7], [6.6, 5.4], [5.8, 5.4]], head);
    });
    b.ball([0.0, 6.2, 1.1], [1.3, 1.9, 1.5], body);
    b.chain(&[([0.0, 7.6, 0.9], 0.85), ([0.0, 11.0, 0.5], 0.6), ([0.0, 14.0, -0.3], 0.5)], body);
    b.paint(|b| {
        for y in [8.8, 10.1, 11.4, 12.7] {
            b.slab([0.0, y, -2.0], [1.5, y + 0.3, 3.0], body.shade(1.55));
        }
    });
    for y in [5.6, 7.0] {
        b.chain(&[([0.7, y, 0.2], 0.32), ([1.9, y - 0.5, -0.8], 0.28), ([1.5, y + 0.5, -2.0], 0.28)], body.shade(0.7));
    }
    b.ball([0.0, 3.7, 1.4], [1.2, 1.1, 1.2], body.shade(0.8));
    eye(b, [1.1, 3.2, 1.9], 1.0, head);
    b.chain(&[([0.6, 2.8, 1.8], 0.3), ([1.6, 1.9, 2.6], 0.28)], head);
}

fn satellite(b: &mut Block, [blade, feeler, body]: [Ink; 3], turn: u8) {
    // It lies across the picture, nose up and to the right.
    b.paired = false;
    let (cx, cy) = (0.9, 7.2);
    // Six blades turning about the body.
    for i in 0..6 {
        let angle = (f32::from(turn) / 3.0 + i as f32) * std::f32::consts::PI / 3.0 + 0.25;
        let (s, c) = angle.sin_cos();
        let to = |r: f32, side: f32, z: f32| [cx + c * r - s * side, cy + s * r + c * side, z];
        for side in [-0.55, 0.0, 0.55] {
            b.limb(to(1.6, side * 0.6, 0.6 + side * 0.5), to(6.6 - side.abs(), side, 0.6 + side), (0.5, 0.55), blade);
        }
        b.limb(to(2.0, 0.0, 1.1), to(6.2, 0.0, 1.1), (0.3, 0.3), blade.shade(0.65));
    }
    b.chain(&[([5.2, 1.9, 1.2], 0.35), ([3.4, 4.2, 1.4], 1.3), ([0.6, 7.6, 1.6], 1.9), ([-1.2, 9.8, 1.2], 1.0)], body);
    b.chain(&[([4.2, 2.6, 2.2], 0.3), ([2.4, 4.6, 2.9], 0.6), ([0.2, 7.2, 3.4], 0.7), ([-1.2, 9.2, 2.2], 0.5)], feeler);
    b.ball([1.7, 5.9, 3.4], [0.8; 3], feeler.shade(1.5).shining(0.3));
    b.limb([-1.4, 10.0, 1.0], [-7.0, 15.6, 0.4], (0.42, 0.3), feeler);
    for (x, y) in [(-3.2, 11.8), (-5.2, 13.8)] {
        b.limb([x - 1.1, y - 1.1, 0.7], [x + 1.1, y + 1.1, 0.7], (0.35, 0.35), feeler.shade(1.3));
    }
    b.paired = true;
}

fn saucer(b: &mut Block, [hull, light, trim]: [Ink; 3]) {
    // The dish.
    b.ball([0.0, 4.4, 1.6], [4.6, 4.7, 1.25], hull);
    b.ball([0.0, 4.4, 2.4], [3.2, 3.3, 0.9], hull.shade(1.2));
    b.paint(|b| {
        b.fill([0.0, -1.0, 0.0], [5.0, 10.0, 4.0], hull.shade(0.62), |p| {
            let r = (p[0].powi(2) + (p[1] - 4.4).powi(2)).sqrt();
            (3.75..4.1).contains(&r)
        });
        b.slab([0.0, -0.5, 0.0], [0.4, 2.6, 4.0], light);
    });
    b.ball([0.0, 4.4, 3.0], [1.9, 1.9, 1.1], trim);
    b.ball([0.0, 4.4, 4.0], [0.85, 0.85, 0.7], light.shining(0.4));
    // Neck and body.
    b.limb([0.0, 7.6, 0.8], [0.0, 10.6, -0.2], (0.9, 1.0), trim);
    b.chain(&[([0.0, 9.6, -0.4], 1.0), ([0.0, 12.0, -0.5], 1.5), ([0.0, 15.2, -0.5], 1.1)], hull);
    b.ball([0.0, 9.0, -0.5], [0.7, 0.6, 0.7], light.shining(0.4));
    b.limb([0.7, 14.4, 0.2], [0.7, 15.8, 0.2], (0.5, 0.4), light);
    // Struts and engines.
    b.limb([0.8, 12.6, -0.2], [5.4, 9.6, 1.4], (0.75, 0.55), trim);
    b.limb([6.0, 7.4, 1.6], [6.0, 13.4, 1.6], (0.95, 0.8), hull);
    b.paint(|b| b.slab([5.0, 9.0, 0.0], [7.0, 9.3, 3.0], hull.shade(0.62)));
    b.ball([6.0, 6.7, 1.6], [0.7, 0.7, 0.7], light.shining(0.5));
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; 13] = [
        Kind::Fighter, Kind::Cockpit, Kind::Boss, Kind::Butterfly, Kind::Bee, Kind::Bird, Kind::Scorpion, Kind::Raider, Kind::Dragonfly,
        Kind::Satellite(0), Kind::Satellite(1), Kind::Satellite(2), Kind::Saucer,
    ];

    #[test]
    fn every_model_is_deep_and_fits_its_place() {
        for kind in ALL {
            for pose in 0..POSES {
                let m = model(kind, [0xFF0000, 0x00FF00, 0x0000FF], pose);
                let reach = |k: usize| {
                    let all = || m.chunks(FLOATS).map(move |c| c[k]);
                    (all().fold(f32::INFINITY, f32::min), all().fold(f32::NEG_INFINITY, f32::max))
                };
                let [x, y, z] = [0, 1, 2].map(reach);
                assert!(x.0 > -9.5 && x.1 < 9.5 && y.0 > -9.6 && y.1 < 9.0, "{kind:?} {pose}: {x:?} {y:?}");
                assert!(z.1 - z.0 > 4.0, "{kind:?} {pose} is flat: {z:?}");
                assert!(m.len() / FLOATS / 6 < 16_000, "{kind:?} {pose} has {} faces", m.len() / FLOATS / 6);
            }
        }
    }

    #[test]
    fn wings_move() {
        for kind in ALL.into_iter().filter(|k| k.has_wings()) {
            assert_ne!(model(kind, [1, 2, 3], 0), model(kind, [1, 2, 3], POSES - 1), "{kind:?}");
        }
    }

    #[test]
    fn scores_and_explosions_are_left_alone() {
        for code in [0x20, 0x35, 0x44, 0x57, 0x6F] {
            assert_eq!(Kind::of(code), None);
        }
        assert_eq!((Kind::of(0x0F), Kind::of(0x73)), (Some(Kind::Boss), Some(Kind::Satellite(0))));
    }
}
