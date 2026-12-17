//! A dungeon level: a tile grid of walls with a lever, a gate, a key, a door and the stairs.
//!
//! The layout follows retroui's Dungeon: cells sit on odd tile coordinates, walls between and
//! around them. The lever is on the end wall of a dead end before the gate; the key lies behind
//! the gate; the door guards the dead end whose end wall holds the stairs.
//!
//! Levels come from [`attempt`]; the hand-made [`TEST`] level is the fallback after
//! [`ATTEMPTS`] failed tries.

mod generate;

pub use self::generate::{ATTEMPTS, attempt};

/// Tiles per row.
pub const WIDTH: u8 = 17;

/// Rows of tiles.
pub const HEIGHT: u8 = 13;

/// Bytes of the wall bitset: one bit per tile, row by row.
const WALL_BYTES: usize = (WIDTH as usize * HEIGHT as usize).div_ceil(8);

/// A tile position: column, row.
pub type Spot = (u8, u8);

/// One dungeon level. Everything but the key is a tile; the key lies on a floor tile.
#[derive(Clone)]
pub struct Level {
    /// One bit per tile, row by row; set for walls, including the lever and stairs walls.
    walls: [u8; WALL_BYTES],
    /// Floor tile the player starts on.
    pub start: Spot,
    /// Wall tile with the lever.
    pub lever: Spot,
    /// Passage tile with the gate.
    pub gate: Spot,
    /// Floor tile with the key.
    pub key: Spot,
    /// Passage tile with the door.
    pub door: Spot,
    /// Wall tile with the stairs out.
    pub stairs: Spot,
}

impl Level {
    /// Whether the tile at `(x, y)` is a wall; everything outside the grid is.
    #[must_use]
    pub fn is_wall(&self, x: i16, y: i16) -> bool {
        let (Ok(column), Ok(row)) = (u8::try_from(x), u8::try_from(y)) else {
            return true;
        };
        if column >= WIDTH || row >= HEIGHT {
            return true;
        }

        let index = usize::from(row) * usize::from(WIDTH) + usize::from(column);
        self.walls
            .get(index / 8)
            .is_none_or(|byte| byte & (1 << (index % 8)) != 0)
    }

    /// Parses a level from one string per row: `#` wall, `.` floor, `S` start, `L` lever,
    /// `G` gate, `K` key, `D` door, `E` stairs. Fails to compile on a malformed level.
    const fn parse(rows: [&str; HEIGHT as usize]) -> Self {
        let mut level = Self {
            walls: [0; WALL_BYTES],
            start: (0, 0),
            lever: (0, 0),
            gate: (0, 0),
            key: (0, 0),
            door: (0, 0),
            stairs: (0, 0),
        };

        let mut y = 0;
        while y < HEIGHT {
            let row = rows[y as usize].as_bytes();
            assert!(row.len() == WIDTH as usize, "every row is WIDTH tiles wide");
            let mut x = 0;
            while x < WIDTH {
                let spot = (x, y);
                match row[x as usize] {
                    b'#' => level.set_wall(spot),
                    b'L' => {
                        level.set_wall(spot);
                        level.lever = spot;
                    }
                    b'E' => {
                        level.set_wall(spot);
                        level.stairs = spot;
                    }
                    b'S' => level.start = spot,
                    b'G' => level.gate = spot,
                    b'K' => level.key = spot,
                    b'D' => level.door = spot,
                    b'.' => {}
                    _ => panic!("unknown tile character"),
                }

                x += 1;
            }

            y += 1;
        }

        level
    }

    /// Marks the tile at `spot` as floor.
    const fn clear_wall(&mut self, (x, y): Spot) {
        let index = y as usize * WIDTH as usize + x as usize;
        self.walls[index / 8] &= !(1 << (index % 8));
    }

    /// Marks the tile at `spot` as a wall.
    const fn set_wall(&mut self, (x, y): Spot) {
        let index = y as usize * WIDTH as usize + x as usize;
        self.walls[index / 8] |= 1 << (index % 8);
    }
}

/// A hand-made level, checked by a breadth-first search: the lever is reachable from the start,
/// the key only through the gate, the stairs only through the door.
pub const TEST: Level = Level::parse([
    "#################",
    "#S......#.......#",
    "#.#####.#.#####.#",
    "#.....#.#.#K..#.#",
    "#####.#.#.###.#.#",
    "L.....#...#...#.#",
    "#######.#####G#.#",
    "#.......#.....#.#",
    "#.#######.#####.#",
    "#.#.......#.....#",
    "#.#.#######.###D#",
    "#...#.......#...E",
    "#################",
]);

const _: () = {
    assert!(TEST.start.0 == 1 && TEST.start.1 == 1, "start parsed");
    assert!(
        TEST.lever.0 == 0 && TEST.stairs.0 == WIDTH - 1,
        "lever and stairs on edge walls"
    );
};
