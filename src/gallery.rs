//! Some of the models side by side in made-up colours, to check without a ROM
//! that a graphics card draws them.
use std::sync::Arc;

use crate::game::W;
use crate::scene::{Frame, Solid};
use crate::sculpt::{self, Ape, Arms, Legs};
use crate::voxel::Mesh;

/// Room for them, in arcade pixels.
const WIDE: f32 = 100.0;
const TALL: f32 = 90.0;

pub fn frame(size: (usize, usize)) -> Frame {
    let all = [
        (sculpt::kong(Ape::Grin, [0x8A3010, 0xE08040, 0xF0B890]), [32.0, 42.0]),
        (sculpt::pauline(true, [0xE08020, 0xF070B0, 0x3050E0, 0xF0C8A0]), [76.0, 42.0]),
        (sculpt::mario(Legs::Stand, Arms::Out, [0xE02020, 0x2040E0, 0xF0C090]), [20.0, 82.0]),
        (sculpt::barrel([0x3050E0, 0xE08030, 0xF0A050], false), [50.0, 74.0]),
        (sculpt::fire([0xE03010, 0xF0D020, 0xFFFFFF], false, false), [80.0, 82.0]),
    ];
    let (s, c) = 0.5f32.sin_cos();
    let axes = [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]];
    let solids = all.map(|(corners, [x, y])| Solid { mesh: Arc::new(Mesh::new(corners)), at: [x, y, 0.0], axes });
    // Window pixels to an arcade pixel.
    let k = (size.0 as f32 / WIDE).min(size.1 as f32 / TALL);
    let (x, y) = (2.0 * k / size.0 as f32, 2.0 * k / size.1 as f32);
    let camera = [[x, 0.0, 0.0, -WIDE / 2.0 * x], [0.0, -y, 0.0, TALL / 2.0 * y], [0.0, 0.0, -0.01, 0.0], [0.0, 0.0, 0.0, 1.0]];
    Frame {
        size, camera, solids: solids.into(), eye: [WIDE / 2.0, TALL / 2.0, 2000.0], sun: [-0.45, -0.5, 0.75], stars: vec![],
        shadows: vec![], lights: vec![], glows: vec![], bars: Arc::new(vec![0; W * 32]), bar_scale: 1, radar: None, margin: 0,
    }
}
