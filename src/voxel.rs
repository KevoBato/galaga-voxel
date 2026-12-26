//! Turns the arcade's flat pictures into voxel models.
use std::sync::atomic::{AtomicU64, Ordering};

/// Floats per corner: place, outward direction, colour, and how much it
/// shines by itself.
pub const FLOATS: usize = 10;

/// Triangles for the graphics card.
#[derive(Debug)]
pub struct Mesh {
    /// Different for every mesh ever made.
    pub id: u64,
    pub corners: Vec<f32>,
}

impl Mesh {
    pub fn new(corners: Vec<f32>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self { id: NEXT.fetch_add(1, Ordering::Relaxed), corners }
    }
}

/// How a picture becomes solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// Thicker away from its edges, the same front and back.
    Rounded,
    /// One cube thick, and shining.
    Flat,
    /// Shining cubes thrown out in all directions.
    Burst,
}

/// Which way each side of a cube looks: right, left, down, up, front, back.
const SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// Most cubes in front of the middle layer.
const DEEPEST: i32 = 2;
/// How far a burst reaches forward and back.
const THROWN: i32 = 8;

/// Models a `w` by `h` picture (0 where empty). Its middle is the middle of
/// the model; x goes right, y down and z toward the viewer.
pub fn model(picture: &[u32], w: usize, h: usize, form: Form) -> Vec<f32> {
    let mut out = Vec::new();
    add(&mut out, picture, (w, h), [-(w as f32) / 2.0, -(h as f32) / 2.0, 0.0], form);
    out
}

/// Adds a model with the picture's top left corner at `at`.
pub fn add(out: &mut Vec<f32>, picture: &[u32], (w, h): (usize, usize), at: [f32; 3], form: Form) {
    let depths = depths(picture, w, h);
    let thrown = |x: i32, y: i32| (x * 7919 + y * 104_729 + x * y * 31).rem_euclid(2 * THROWN + 1) - THROWN;
    let cube = |x: i32, y: i32, z: i32| {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return 0;
        }
        let i = y as usize * w + x as usize;
        let solid = match form {
            Form::Rounded => z.abs() < depths[i],
            Form::Flat => z == 0,
            Form::Burst => z == thrown(x, y),
        };
        if solid { picture[i] } else { 0 }
    };
    let reach = match form {
        Form::Rounded => DEEPEST,
        Form::Flat => 0,
        Form::Burst => THROWN,
    };
    let shine = if form == Form::Rounded { 0.0 } else { 1.0 };
    for i in (0..w * h).filter(|i| picture[*i] != 0) {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        for z in -reach..=reach {
            let rgb = cube(x, y, z);
            if rgb == 0 {
                continue;
            }
            for (side, n) in SIDES.iter().enumerate() {
                let front = [x + n[0], y + n[1], z + n[2]];
                if cube(front[0], front[1], front[2]) != 0 {
                    continue;
                }
                let (a, b) = ((side / 2 + 1) % 3, (side / 2 + 2) % 3);
                // Darker in corners, so steps read clearly.
                let around = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(da, db)| {
                    let mut c = front;
                    c[a] += da;
                    c[b] += db;
                    cube(c[0], c[1], c[2]) != 0
                });
                let dim = if shine > 0.0 { 1.0 } else { 1.0 - 0.09 * around.count() as f32 };
                let colour = [16, 8, 0].map(|s| ((rgb >> s) & 0xFF) as f32 / 255.0 * dim);
                for (da, db) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                    let mut c = [x, y, z];
                    c[side / 2] += i32::from(side % 2 == 0);
                    c[a] += da;
                    c[b] += db;
                    out.extend((0..3).map(|k| c[k] as f32 + at[k] - if k == 2 { 0.5 } else { 0.0 }));
                    out.extend(n.map(|v| v as f32));
                    out.extend(colour);
                    out.push(shine);
                }
            }
        }
    }
}

/// How many cubes deep each pixel is from the middle: 1 at an edge, more
/// further in.
fn depths(picture: &[u32], w: usize, h: usize) -> Vec<i32> {
    let mut depth: Vec<i32> = picture.iter().map(|p| i32::from(*p != 0)).collect();
    for level in 1..=DEEPEST {
        let before = depth.clone();
        let at = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0 } else { before[y as usize * w + x as usize] }
        };
        for (i, d) in depth.iter_mut().enumerate() {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            if [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| at(x + dx, y + dy) >= level) {
                *d = level + 1;
            }
        }
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces(m: &[f32]) -> usize {
        m.len() / FLOATS / 6
    }

    #[test]
    fn a_lone_pixel_is_one_cube_in_the_middle() {
        let m = model(&[0xFFFF_FFFF], 1, 1, Form::Rounded);
        assert_eq!(faces(&m), 6);
        assert!(m.chunks(FLOATS).all(|c| c[..3].iter().all(|v| v.abs() == 0.5)));
    }

    #[test]
    fn thicker_inside_and_no_hidden_faces() {
        let m = model(&[0xFFFF_FFFF; 25], 5, 5, Form::Rounded);
        let front = m.chunks(FLOATS).map(|c| c[2]).fold(0.0, f32::max);
        assert_eq!(front, 2.5);
        // Seen from the front or back every pixel shows once.
        let looking = |z: f32| m.chunks(FLOATS).filter(|c| c[5] == z).count() / 6;
        assert_eq!((looking(1.0), looking(-1.0)), (25, 25));
    }

    #[test]
    fn a_burst_keeps_every_pixel() {
        assert!(faces(&model(&[0xFFFF_FFFF; 256], 16, 16, Form::Burst)) >= 512);
    }
}
