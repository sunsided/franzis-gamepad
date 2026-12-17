//! First-person view by raycasting: one ray per 2-pixel screen column, stepping tile by tile
//! (DDA) until it hits something solid. All in fixed point; about 64 divisions per frame.
//!
//! Rays also mark every tile they pass and hit as seen, which fills in the map.

use super::world::{ONE, Tile, World};

/// Rays per frame; each covers [`COLUMN_WIDTH`] screen pixels.
pub const RAYS: usize = 64;

/// Screen pixels per ray.
pub const COLUMN_WIDTH: i16 = 2;

/// Wall height on screen, in pixels, at one tile distance.
pub const FOCAL: i32 = 64;

/// Camera plane half-width relative to the view direction (0.66 in 8.8): a 66° field of view.
const PLANE: i32 = 169;

/// Most tiles a ray walks before giving up (the level is 17 × 13 tiles).
const MAX_STEPS: u8 = 32;

/// Nearest distance a wall counts as, in 8.8 tiles, so heights stay finite.
const NEAREST: i32 = 24;

/// Ray parameter per tile for an axis the ray does not move along: never the nearer edge.
const NEVER: i32 = 1 << 20;

/// What every ray hit this frame, left to right. Kept in [`crate::app::App`], not in the
/// dungeon, so the dungeon stays small to move around on the stack.
pub type Sight = [Hit; RAYS];

/// A sight before anything was cast.
pub const BLIND: Sight = [Hit::NOTHING; RAYS];

/// What one ray hit: enough to draw its column. Three bytes, since 64 of them stay in RAM.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// Wall height on screen in pixels, capped at 255.
    pub height: u8,
    /// What was hit.
    pub tile: Tile,
    /// Bits 0–3: where along the face the ray hit, 0 to 15. Bit 4: the face runs along x
    /// (north or south) rather than along y.
    face: u8,
}

impl Hit {
    /// A hit that draws nothing: zero height. All zero bytes, so filling with it needs no
    /// table in RAM.
    const NOTHING: Self = Self {
        height: 0,
        tile: Tile::Floor,
        face: 0,
    };

    /// Where along the face the ray hit, 0 to 15 from one edge to the other.
    #[must_use]
    pub const fn texture(self) -> u8 {
        self.face & 15
    }

    /// Whether the ray hit a face running along x (north or south) rather than along y.
    #[must_use]
    pub const fn y_side(self) -> bool {
        self.face & 16 != 0
    }
}

/// Casts all rays from the player's position and fills `hits`, left to right.
// Out of line, so its frame does not sit under every other path through `App::update`.
#[inline(never)]
pub fn cast(world: &mut World, hits: &mut Sight) {
    let (dx, dy) = world.direction();
    let (dx, dy) = (i32::from(dx), i32::from(dy));
    let (plane_x, plane_y) = (-dy * PLANE / 256, dx * PLANE / 256);

    for (column, hit) in (0_i32..).zip(hits.iter_mut()) {
        // From −1 to +1 across the screen, in 8.8, sampling each column's center.
        let camera = column * 8 + 4 - 256;
        let ray = (dx + plane_x * camera / 256, dy + plane_y * camera / 256);
        *hit = cast_ray(world, ray);
    }
}

/// Follows one ray with direction `(rx, ry)` (8.8) through the grid.
fn cast_ray(world: &mut World, (rx, ry): (i32, i32)) -> Hit {
    let (px, py) = (i32::from(world.x), i32::from(world.y));
    let mut x = AxisWalk::new(px, rx);
    let mut y = AxisWalk::new(py, ry);
    let mut y_side = false;
    let mut tile = Tile::Wall;

    for _ in 0..MAX_STEPS {
        y_side = y.next_edge < x.next_edge;
        if y_side {
            y.advance();
        } else {
            x.advance();
        }

        let (tx, ty) = (narrow(x.tile), narrow(y.tile));
        world.see(tx, ty);
        tile = world.tile(tx, ty);
        if tile.is_solid() {
            break;
        }
    }

    let distance = if y_side { y.distance() } else { x.distance() }.max(NEAREST);
    let along = if y_side {
        px + distance * rx / 256
    } else {
        py + distance * ry / 256
    };
    let mut texture = (along & 255) >> 4;
    // Mirror faces seen from the other side, so textures do not flip with the view.
    if (y_side && ry < 0) || (!y_side && rx > 0) {
        texture = 15 - texture;
    }

    Hit {
        height: u8::try_from(FOCAL * i32::from(ONE) / distance).unwrap_or(u8::MAX),
        tile,
        face: u8::try_from(texture).unwrap_or(0) | if y_side { 16 } else { 0 },
    }
}

/// DDA state along one axis.
struct AxisWalk {
    /// The tile index the ray is in along this axis.
    tile: i32,
    /// +1 or −1: the direction tiles are stepped in.
    step: i32,
    /// Ray length (8.8 tiles) to cross one whole tile along this axis.
    per_tile: i32,
    /// Ray length (8.8 tiles) to the next tile edge along this axis.
    next_edge: i32,
}

impl AxisWalk {
    /// Starts at `position` (8.8) with ray component `direction` (8.8).
    fn new(position: i32, direction: i32) -> Self {
        let per_tile = if direction == 0 {
            NEVER
        } else {
            (65_536 / direction.abs()).min(NEVER)
        };
        let within = position & 255;
        let (step, to_edge) = if direction < 0 {
            (-1, within)
        } else {
            (1, 256 - within)
        };

        Self {
            tile: position >> 8,
            step,
            per_tile,
            next_edge: to_edge * per_tile / 256,
        }
    }

    /// Steps into the next tile along this axis.
    fn advance(&mut self) {
        self.tile += self.step;
        self.next_edge += self.per_tile;
    }

    /// Perpendicular distance to the edge just crossed.
    fn distance(&self) -> i32 {
        self.next_edge - self.per_tile
    }
}

/// A tile index that fits a grid coordinate; far off-grid values map off-grid.
fn narrow(value: i32) -> i16 {
    i16::try_from(value).unwrap_or(i16::MIN)
}
