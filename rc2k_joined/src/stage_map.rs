//! A map picture in the game's tile format (`files\maps\mapNN.sq`): 128 x 128 tiles of 16 x 16
//! pixels, only the tiles the stage touches kept. The file is "SQSM", a word, the version, the
//! tile count, then a 16-bit word a tile (0 for none, else the tile's place in the pixels, from 1)
//! and each kept tile's pixels as 24-bit components (blue, green, red).
//!
//! The connected rally's map is made of the stages' maps turned with their stages and of the
//! pictures drawn for the roads, in one table as large as the route needs: a `Region` is a
//! stretch of a map, and `TileMap` is a table, read from a file (always 128 x 128) or made.

use super::BuildError;

/// Tiles along a side of a packed map's table.
pub const SIDE: usize = 128;
/// Pixels along a tile's side.
pub const TILE: usize = 16;
/// Pixels in a tile.
pub const TILE_PIXELS: usize = TILE * TILE;
/// Bytes in a packed pixel.
const PIXEL_BYTES: usize = 3;
/// The file's header: "SQSM", a word, the version, the tile count.
const HEADER: usize = 16;
const MAGIC: &[u8; 4] = b"SQSM";
const VERSION: u32 = 0x5_0000;
/// The most tiles a file may hold (the count is a 16-bit figure in the game).
const MOST_FILE_TILES: usize = 0xFFFF;

/// A pixel: red, green, blue.
pub type Rgb = [u8; 3];

/// A table of tiles with their pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TileMap {
    /// Tiles along the table's sides.
    pub width: usize,
    pub height: usize,
    /// A word per tile of the table, row by row: 0 for none, else 1 + the tile's place in `pixels`.
    pub words: Vec<u32>,
    /// The kept tiles' pixels, `TILE_PIXELS` a tile, row by row.
    pub pixels: Vec<Rgb>,
}

fn word_at(file: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]])
}

impl TileMap {
    /// A packed map's table with no tile.
    pub fn empty() -> Self {
        Self::sized(SIDE, SIDE)
    }

    /// A table of `width` x `height` tiles with none kept.
    pub fn sized(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            words: vec![0; width * height],
            pixels: Vec::new(),
        }
    }

    /// Reads a packed map. Refused: a file that is not one, or whose tiles are not all there.
    pub fn parse(file: &[u8]) -> Result<Self, BuildError> {
        let words_end = HEADER + 2 * SIDE * SIDE;
        if file.len() < words_end || &file[..4] != MAGIC || word_at(file, 8) != VERSION {
            return Err(BuildError::new("a map file that is not a packed map"));
        }
        let count = word_at(file, 12) as usize;
        if count == 0 || count > MOST_FILE_TILES || file.len() < words_end + count * TILE_PIXELS * 3
        {
            return Err(BuildError::new("a packed map of no tiles or short of them"));
        }
        let words: Vec<u32> = file[HEADER..words_end]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|w| u32::from(u16::from_le_bytes(*w)))
            .collect();
        if words.iter().any(|&w| w as usize > count) {
            return Err(BuildError::new("a packed map's tile past its tiles"));
        }
        let pixels = file[words_end..words_end + count * TILE_PIXELS * PIXEL_BYTES]
            .as_chunks::<PIXEL_BYTES>()
            .0
            .iter()
            .map(|p| [p[2], p[1], p[0]])
            .collect();
        Ok(Self {
            width: SIDE,
            height: SIDE,
            words,
            pixels,
        })
    }

    /// The map as a packed file (a 128 x 128 table's).
    #[cfg(test)]
    fn file(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + 2 * self.words.len() + 3 * self.pixels.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&((self.pixels.len() / TILE_PIXELS) as u32).to_le_bytes());
        for w in &self.words {
            out.extend_from_slice(&(*w as u16).to_le_bytes());
        }
        for p in &self.pixels {
            out.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        out
    }

    /// How many tiles are kept.
    pub fn tile_count(&self) -> usize {
        self.pixels.len() / TILE_PIXELS
    }

    /// The pixels of the tile at (`tx`, `ty`), none if it is not kept or lies outside the table.
    fn tile(&self, tx: i32, ty: i32) -> Option<&[Rgb]> {
        let (x, y) = (usize::try_from(tx).ok()?, usize::try_from(ty).ok()?);
        if x >= self.width || y >= self.height {
            return None;
        }
        let word = self.words[y * self.width + x] as usize;
        (word != 0).then(|| &self.pixels[(word - 1) * TILE_PIXELS..word * TILE_PIXELS])
    }

    /// The pixel at (`x`, `y`) of the table, none where no tile is kept there.
    pub fn pixel(&self, x: usize, y: usize) -> Option<Rgb> {
        let (tx, ty) = (x / TILE, y / TILE);
        if tx >= self.width || ty >= self.height {
            return None;
        }
        let word = self.words[ty * self.width + tx] as usize;
        (word != 0).then(|| self.pixels[(word - 1) * TILE_PIXELS + (y % TILE) * TILE + x % TILE])
    }

    /// The region of the tiles kept, each turned by `turns` quarter turns as the stage is (a
    /// point (x, y) of the picture goes to (y, -x), as the stage's ground (x, z) goes to (-z, x)).
    /// None for a map with no tile.
    pub fn region(&self, turns: u32) -> Option<Region> {
        let mut kept: Vec<(i32, i32, &[Rgb])> = Vec::new();
        for ty in 0..self.height as i32 {
            for tx in 0..self.width as i32 {
                if let Some(t) = self.tile(tx, ty) {
                    kept.push((tx, ty, t));
                }
            }
        }
        let turned: Vec<((i32, i32), Vec<Rgb>)> = kept
            .iter()
            .map(|&(tx, ty, t)| {
                let mut at = (tx, ty);
                let mut pixels = t.to_vec();
                for _ in 0..turns % 4 {
                    at = (at.1, -at.0 - 1);
                    pixels = turn_tile(&pixels);
                }
                (at, pixels)
            })
            .collect();
        let (x0, x1) = (
            turned.iter().map(|t| t.0.0).min()?,
            turned.iter().map(|t| t.0.0).max()?,
        );
        let (y0, y1) = (
            turned.iter().map(|t| t.0.1).min()?,
            turned.iter().map(|t| t.0.1).max()?,
        );
        let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
        let mut region = Region {
            x0: x0 * TILE as i32,
            y0: y0 * TILE as i32,
            w,
            h,
            tiles: vec![None; w * h],
            pixels: Vec::new(),
        };
        for ((x, y), pixels) in turned {
            region.tiles[(y - y0) as usize * w + (x - x0) as usize] =
                Some(region.pixels.len() / TILE_PIXELS);
            region.pixels.extend(pixels);
        }
        Some(region)
    }
}

/// A tile's pixels turned a quarter turn: (i, j) goes to (j, 15 - i).
fn turn_tile(pixels: &[Rgb]) -> Vec<Rgb> {
    let mut out = vec![[0; 3]; TILE_PIXELS];
    for j in 0..TILE {
        for i in 0..TILE {
            out[(TILE - 1 - i) * TILE + j] = pixels[j * TILE + i];
        }
    }
    out
}

/// A point of a map picture turned `turns` quarter turns with its stage (see `TileMap::region`).
pub fn turn_point(x: f64, y: f64, turns: u32) -> (f64, f64) {
    match turns % 4 {
        0 => (x, y),
        1 => (y, -x),
        2 => (-x, -y),
        _ => (-y, x),
    }
}

/// A stretch of a picture made of tiles: `w` x `h` tiles from the pixel (`x0`, `y0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub x0: i32,
    pub y0: i32,
    pub w: usize,
    pub h: usize,
    /// For each tile of the stretch, row by row, its place in `pixels`.
    pub tiles: Vec<Option<usize>>,
    pub pixels: Vec<Rgb>,
}

impl Region {
    /// The pixel at (`x`, `y`) in the picture's own pixels, none where no tile is kept.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Rgb> {
        let (px, py) = (x - self.x0, y - self.y0);
        if px < 0 || py < 0 {
            return None;
        }
        let (tx, ty) = (px as usize / TILE, py as usize / TILE);
        if tx >= self.w || ty >= self.h {
            return None;
        }
        let tile = self.tiles[ty * self.w + tx]?;
        Some(self.pixels[tile * TILE_PIXELS + (py as usize % TILE) * TILE + px as usize % TILE])
    }

    /// The width and height in pixels.
    pub fn size(&self) -> (usize, usize) {
        (self.w * TILE, self.h * TILE)
    }
}

impl TileMap {
    /// Keeps the tile at (`tx`, `ty`) with `pixels`. Refused: outside the table or already kept.
    pub fn set(
        &mut self,
        tx: usize,
        ty: usize,
        pixels: &[Rgb; TILE_PIXELS],
    ) -> Result<(), BuildError> {
        if tx >= self.width || ty >= self.height || self.words[ty * self.width + tx] != 0 {
            return Err(BuildError::new("a map tile outside its place in the map"));
        }
        self.pixels.extend_from_slice(pixels);
        self.words[ty * self.width + tx] = self.tile_count() as u32;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map with a tile at (3, 5) whose pixel (i, j) has red i and green j.
    fn sample() -> TileMap {
        let mut map = TileMap::empty();
        map.words[5 * SIDE + 3] = 1;
        for j in 0..TILE {
            for i in 0..TILE {
                map.pixels.push([i as u8, j as u8, 9]);
            }
        }
        map
    }

    #[test]
    fn a_map_is_read_back_as_it_was_written() {
        let map = sample();
        assert_eq!(TileMap::parse(&map.file()).unwrap(), map);
        assert!(TileMap::parse(&[0; 100]).is_err());
    }

    #[test]
    fn a_region_turns_as_the_stage_does() {
        let map = sample();
        let plain = map.region(0).unwrap();
        assert_eq!((plain.x0, plain.y0, plain.w, plain.h), (48, 80, 1, 1));
        assert_eq!(plain.pixel(48 + 2, 80 + 7), Some([2, 7, 9]));
        // A point (x, y) goes to (y, -x) a turn: the pixel at (50, 87) is where (87, -51) is.
        let one = map.region(1).unwrap();
        assert_eq!(one.pixel(87, -51), Some([2, 7, 9]));
        let (x, y) = turn_point(50.5, 87.5, 1);
        assert_eq!((x, y), (87.5, -50.5));
        let two = map.region(2).unwrap();
        assert_eq!(two.pixel(-51, -88), Some([2, 7, 9]));
        let three = map.region(3).unwrap();
        assert_eq!(three.pixel(-88, 50), Some([2, 7, 9]));
        // Four turns is none.
        assert_eq!(map.region(4).unwrap(), plain);
    }
}
