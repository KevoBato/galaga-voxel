//! Draws the picture: stars, then sprites, then letters.
use super::screen::Screen;
use super::stars::{self, Star};
use super::*;
use crate::game::{H, W};

/// The pictures in the ROM set, and their colours.
pub struct Pictures {
    tiles: Vec<[u8; 64]>,
    sprites: Vec<[u8; 256]>,
    /// By colouring and pen; 0 is see-through.
    tile_colours: Vec<[u32; 4]>,
    sprite_colours: Vec<[u32; 4]>,
    stars: Vec<Star>,
}

const TILES: usize = 0x6000;
const SPRITES: usize = 0x7000;
const PALETTE: usize = 0x9000;
const CLEAR: u8 = 15;

fn colour(v: u8) -> u32 {
    let bit = |b: u32| u32::from(v >> b & 1);
    let r = 33 * bit(0) + 71 * bit(1) + 151 * bit(2);
    let g = 33 * bit(3) + 71 * bit(4) + 151 * bit(5);
    let b = 81 * bit(6) + 174 * bit(7);
    0xFF00_0000 | r << 16 | g << 8 | b
}

/// The two bits of a pixel: four pixels to a byte, by columns from the right.
fn pen(byte: u8, y: usize) -> u8 {
    let bit = 3 - (y & 3);
    byte >> bit & 1 | (byte >> (bit + 4) & 1) << 1
}

impl Pictures {
    pub fn new(roms: &Roms) -> Self {
        let roms = &roms.0;
        let palette: [u32; 32] = std::array::from_fn(|i| colour(roms[PALETTE + i]));
        let colours = |lookup: usize, first: usize| {
            let one = |v: u8| if v & 15 == CLEAR { 0 } else { palette[first + usize::from(v & 15)] };
            (0..64).map(|c| std::array::from_fn(|p| one(roms[lookup + c * 4 + p]))).collect()
        };
        let tile = |c: usize| {
            std::array::from_fn(|i| {
                let (x, y) = (i % 8, i / 8);
                pen(roms[TILES + c * 16 + 7 - x + if y < 4 { 8 } else { 0 }], y)
            })
        };
        let sprite = |c: usize| {
            std::array::from_fn(|i| {
                let (x, y) = (15 - i % 16, i / 16);
                pen(roms[SPRITES + c * 64 + if x < 8 { x } else { 24 + x } + 8 * (y >> 2)], y)
            })
        };
        Self {
            tiles: (0..256).map(tile).collect(),
            sprites: (0..128).map(sprite).collect(),
            tile_colours: colours(PALETTE + 0x20, 16),
            sprite_colours: colours(PALETTE + 0x120, 0),
            stars: stars::all(),
        }
    }

    /// 0xFFRRGGBB, or 0 where nothing is drawn.
    pub fn sprite(&self, code: u8, colour: u8) -> [u32; 256] {
        let colours = &self.sprite_colours[usize::from(colour & 0x3F)];
        self.sprites[usize::from(code & 0x7F)].map(|p| colours[usize::from(p)])
    }

    pub fn tile(&self, code: u8, colour: u8) -> [u32; 64] {
        let colours = &self.tile_colours[usize::from(colour & 0x3F)];
        self.tiles[usize::from(code)].map(|p| colours[usize::from(p)])
    }

    pub fn letter(&self, code: u8) -> [[bool; 8]; 8] {
        let pens = &self.tiles[usize::from(code)];
        std::array::from_fn(|y| std::array::from_fn(|x| pens[y * 8 + x] != 0))
    }

    /// The whole picture, 0xRRGGBB.
    pub fn draw(&self, world: &World, out: &mut [u32]) {
        out.fill(0);
        self.draw_stars(world, out);
        world.shown.iter().for_each(|s| self.draw_sprite(s, out));
        self.draw_tiles(&world.screen, out);
    }

    fn draw_stars(&self, world: &World, out: &mut [u32]) {
        for star in self.stars.iter().filter(|s| (world.star_bits >> s.bit & 1 != 0) == s.on) {
            let n = ((star.step + world.stars_at) % stars::PERIOD) as usize;
            if n < W * 256 {
                out[(16 + n % 256) * W + W - 1 - n / 256] = star.rgb;
            }
        }
    }

    fn draw_sprite(&self, sprite: &Sprite, out: &mut [u32]) {
        let bit = |b: u8| usize::from(sprite.flags >> b & 1);
        let (down, across, tall, wide) = (bit(0), bit(1), bit(2), bit(3));
        let (left, top) = (i32::from(sprite.x) - 17, i32::from(sprite.y) - 40);
        for qy in 0..=tall {
            for qx in 0..=wide {
                let lower = tall & (qy ^ down);
                let leftmost = wide & (qx ^ across ^ 1);
                let code = sprite.code.wrapping_add((lower + 2 * leftmost) as u8);
                for (i, rgb) in self.sprite(code, sprite.colour).into_iter().enumerate().filter(|(_, rgb)| *rgb != 0) {
                    let (x, y) = ((i % 16) ^ (15 * across), (i / 16) ^ (15 * down));
                    let (x, y) = (left + (16 * qx + x) as i32, top + (16 * qy + y) as i32);
                    if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
                        out[y as usize * W + x as usize] = rgb & 0xFF_FFFF;
                    }
                }
            }
        }
    }

    fn draw_tiles(&self, screen: &Screen, out: &mut [u32]) {
        for cy in 0..36 {
            for cx in 0..28 {
                let at = Screen::place(cx, cy);
                let colours = &self.tile_colours[usize::from(screen.colours[at] & 0x3F)];
                for (i, pen) in self.tiles[usize::from(screen.tiles[at])].iter().enumerate() {
                    let rgb = colours[usize::from(*pen)];
                    if rgb != 0 {
                        out[(cy * 8 + i / 8) * W + cx * 8 + i % 8] = rgb & 0xFF_FFFF;
                    }
                }
            }
        }
    }
}
