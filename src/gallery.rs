//! Every detailed model side by side, for checking how they look and that a
//! graphics card draws them.
use std::sync::Arc;

use crate::game::W;
use crate::scene::{Frame, Solid};
use crate::sculpt::{self, Kind};
use crate::voxel::Mesh;

/// Code and colour of each, as the arcade uses them.
pub const ALL: [(u8, u8); 11] = [
    (0x06, 9), (0x0E, 0), (0x0E, 1), (0x16, 2), (0x1E, 3), (0x56, 4), (0x5E, 5), (0x66, 6), (0x6E, 2), (0x70, 3), (0x7E, 7),
];

/// The wings' pose, then how far it is turned about its length and tipped back.
pub type Side = (u8, f32, f32);

/// Room for each, in arcade pixels.
const CELL: f32 = 19.0;

/// Models in rows of `columns`, each from every side, filling `size` as well
/// as they can. `inks` gives the three colours for a kind and colour code.
pub fn frame(size: (usize, usize), columns: usize, sides: &[Side], inks: impl Fn(Kind, u8) -> [u32; 3]) -> Frame {
    let mut solids = Vec::new();
    let shown = ALL.iter().flat_map(|a| sides.iter().map(move |s| (*a, *s)));
    for (i, ((code, colour), (pose, spin, tip))) in shown.enumerate() {
        let kind = Kind::of(code).expect("all have models");
        let ((s, c), (ts, tc)) = (spin.sin_cos(), tip.sin_cos());
        let axes = [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]].map(|[x, y, z]| [x, y * tc + z * ts, z * tc - y * ts]);
        let at = [((i % columns) as f32 + 0.5) * CELL, ((i / columns) as f32 + 0.5) * CELL, 0.0];
        solids.push(Solid { mesh: Arc::new(Mesh::new(sculpt::model(kind, inks(kind, colour), pose))), at, axes });
    }
    let (wide, tall) = (columns as f32 * CELL, solids.len().div_ceil(columns) as f32 * CELL);
    // Window pixels to an arcade pixel.
    let k = (size.0 as f32 / wide).min(size.1 as f32 / tall);
    let (x, y) = (2.0 * k / size.0 as f32, 2.0 * k / size.1 as f32);
    let camera = [[x, 0.0, 0.0, -wide / 2.0 * x], [0.0, -y, 0.0, tall / 2.0 * y], [0.0, 0.0, -0.02, 0.0], [0.0, 0.0, 0.0, 1.0]];
    Frame {
        size, camera, solids, eye: [wide / 2.0, tall / 2.0, 2000.0], sun: [-0.45, -0.5, 0.75], stars: vec![], beams: vec![],
        lights: vec![], glows: vec![], bars: Arc::new(vec![0; W * 32]), bar_scale: 1, radar: None, margin: 0, room: [0; 2],
    }
}
