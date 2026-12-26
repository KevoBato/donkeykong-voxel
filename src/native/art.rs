//! The pictures and colours, from the owner's ROM set, and the screen drawn
//! with them. All of it is upright: x to the right, y down.
use super::{Sprite, World};
use crate::game::{H, W};

/// How bright red and green are for each value stored, and blue.
const BRIGHT: [u32; 8] = [225, 197, 167, 139, 102, 71, 36, 0];
const BLUE: [u32; 4] = [255, 218, 138, 0];
const BLACK: u32 = 0xFF00_0000;

pub struct Art {
    /// Which of its set's colours each pixel has; 0 is empty.
    tiles: Vec<[u8; 64]>,
    sprites: Vec<[u8; 256]>,
    /// Four palettes of 16 sets of four colours.
    colours: Vec<[u32; 4]>,
    /// The set for each four rows of each column of the screen.
    tile_sets: Vec<u8>,
}

impl Art {
    /// From the tiles, sprites and colours, one after another.
    pub fn new(rom: &[u8]) -> Self {
        let (tiles, rest) = rom.split_at(0x1000);
        let (sprites, colours) = rest.split_at(0x2000);
        // Two bits a pixel, kept apart; and the pictures lie on their sides.
        let pen = |part: &[u8], apart: usize, line: usize, bit: usize| {
            let of = |at: usize| part[at] >> (7 - bit) & 1;
            of(line) | of(line + apart) << 1
        };
        Self {
            tiles: (0..256).map(|t| std::array::from_fn(|i| pen(tiles, 0x800, t * 8 + 7 - i % 8, i / 8))).collect(),
            sprites: (0..128)
                .map(|s| std::array::from_fn(|i| {
                    let (x, y) = (i % 16, i / 16);
                    pen(sprites, 0x1000, s * 16 + 15 - x + if y < 8 { 0 } else { 0x800 }, y % 8)
                }))
                .collect(),
            colours: (0..64)
                .map(|set| std::array::from_fn(|i| {
                    let at = set * 4 + i;
                    let (low, high) = (usize::from(colours[at]), usize::from(colours[at + 256]));
                    if i == 0 {
                        return BLACK;
                    }
                    BLACK | BRIGHT[high >> 1 & 7] << 16 | BRIGHT[high << 2 & 4 | low >> 2 & 3] << 8 | BLUE[low & 3]
                }))
                .collect(),
            tile_sets: colours[0x200..0x300].iter().map(|c| c & 15).collect(),
        }
    }

    pub fn tile_pens(&self, code: u8) -> &[u8; 64] {
        &self.tiles[usize::from(code)]
    }

    fn sprite_pens(&self, code: u8) -> &[u8; 256] {
        &self.sprites[usize::from(code & 0x7F)]
    }

    pub fn set(&self, palette: u8, set: u8) -> &[u32; 4] {
        &self.colours[usize::from(palette & 3) * 16 + usize::from(set & 15)]
    }

    /// The colours of a tile at this place in `World::tiles`.
    fn tile_set(&self, palette: u8, place: usize) -> &[u32; 4] {
        self.set(palette, self.tile_sets[place % 32 + place / 128 * 32])
    }

    /// 0 where empty.
    pub fn tile(&self, palette: u8, code: u8, place: usize) -> [u32; 64] {
        paint(self.tile_pens(code), self.tile_set(palette, place))
    }

    pub fn sprite(&self, palette: u8, code: u8, set: u8) -> [u32; 256] {
        paint(self.sprite_pens(code), self.set(palette, set))
    }

    /// Draws the whole screen.
    pub fn draw(&self, world: &World, out: &mut Vec<u32>) {
        out.resize(W * H, BLACK);
        for row in 0..H / 8 {
            for column in 0..W / 8 {
                let place = super::at(column, row);
                let (pens, set) = (self.tile_pens(world.tiles[place]), self.tile_set(world.palette, place));
                for (line, pens) in pens.chunks(8).enumerate() {
                    let from = (row * 8 + line) * W + column * 8;
                    for (out, pen) in out[from..from + 8].iter_mut().zip(pens) {
                        *out = set[usize::from(*pen)];
                    }
                }
            }
        }
        for s in &world.shown {
            self.draw_sprite(world.palette, s, out);
        }
    }

    fn draw_sprite(&self, palette: u8, s: &Sprite, out: &mut [u32]) {
        let (pens, set) = (self.sprite_pens(s.look), self.set(palette, s.colour));
        for (i, pen) in pens.iter().enumerate().filter(|p| *p.1 != 0) {
            let (x, y) = (i % 16, i / 16);
            let x = if s.look & 0x80 != 0 { 15 - x } else { x };
            let y = if s.colour & 0x80 != 0 { 15 - y } else { y };
            // Past one edge it comes in at the other.
            let x = (usize::from(s.x) + 256 - 23 + x) % 256;
            let y = (usize::from(s.y) + 256 - 8 + y) % 256;
            if x < W {
                out[y * W + x] = set[usize::from(*pen)];
            }
        }
    }
}

fn paint<const N: usize>(pens: &[u8; N], set: &[u32; 4]) -> [u32; N] {
    std::array::from_fn(|i| if pens[i] == 0 { 0 } else { set[usize::from(pens[i])] })
}
