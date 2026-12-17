//! The player in the dungeon: walking, turning, bumping into walls, and pressing pad down to
//! pull the lever, open the gate and the door, and pick up the key.
//!
//! Positions are in tiles with 8 fractional bits (256 = one tile); angles are `u16`, a full
//! turn being 65 536, measured from +x toward +y (down the map).

use super::level::{HEIGHT, Level, WIDTH};
use super::trig::{QUARTER_TURN, cos, sin};

/// One tile in fixed point.
pub const ONE: i16 = 256;

/// Distance the player keeps from walls: a quarter tile.
const RADIUS: i16 = 64;

/// How far in front of the player pad down reaches, to the probed point.
const REACH: i16 = 205;

/// How close the key has to be to pick it up.
const KEY_REACH: i16 = 160;

/// Bytes of the seen-tiles bitset.
const SEEN_BYTES: usize = (WIDTH as usize * HEIGHT as usize).div_ceil(8);

/// What a tile is, with the state of gate and door applied.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    /// Nothing in the way.
    Floor,
    /// Plain wall.
    Wall,
    /// The wall with the lever.
    Lever,
    /// The wall with the stairs out.
    Stairs,
    /// The gate, closed.
    Gate,
    /// The door, closed.
    Door,
}

impl Tile {
    /// Whether the tile blocks walking and sight.
    #[must_use]
    pub const fn is_solid(self) -> bool {
        !matches!(self, Self::Floor)
    }
}

/// Something worth telling the player.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The gate is closed, and the lever not pulled.
    GateClosed,
    /// The lever was pulled.
    LeverPulled,
    /// The gate opened.
    GateOpened,
    /// The key was picked up.
    KeyFound,
    /// The door is locked, and the player has no key.
    DoorLocked,
    /// The door opened.
    DoorOpened,
    /// The player took the stairs.
    Escaped,
}

impl Notice {
    /// Text shown on screen.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::GateClosed => "FIND THE LEVER",
            Self::LeverPulled => "SOMETHING CREAKS",
            Self::GateOpened => "THE GATE OPENS",
            Self::KeyFound => "YOU FOUND A KEY",
            Self::DoorLocked => "THE DOOR IS LOCKED",
            Self::DoorOpened => "THE DOOR OPENS",
            Self::Escaped => "YOU ESCAPED",
        }
    }
}

/// A dungeon with the player in it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "lever, gate, key and door are the puzzle's four switches"
)]
pub struct World {
    /// The level.
    level: Level,
    /// Player position, x, in tiles (8.8 fixed point).
    pub x: i16,
    /// Player position, y, in tiles (8.8 fixed point).
    pub y: i16,
    /// Viewing direction.
    pub angle: u16,
    /// Whether the lever was pulled.
    pub lever_pulled: bool,
    /// Whether the gate is open.
    gate_open: bool,
    /// Whether the player carries the key.
    pub has_key: bool,
    /// Whether the door is open.
    door_open: bool,
    /// Which tiles the player has seen, one bit per tile, row by row.
    seen: [u8; SEEN_BYTES],
}

impl World {
    /// Puts the player on the start tile, facing its open side.
    #[must_use]
    pub fn new(level: Level) -> Self {
        let (sx, sy) = level.start;
        let (x, y) = (i16::from(sx), i16::from(sy));
        let angle = [(1, 0, 0), (0, 1, QUARTER_TURN), (-1, 0, 2 * QUARTER_TURN)]
            .into_iter()
            .find(|&(dx, dy, _)| !level.is_wall(x + dx, y + dy))
            .map_or(3 * QUARTER_TURN, |(_, _, angle)| angle);

        Self {
            level,
            x: x * ONE + ONE / 2,
            y: y * ONE + ONE / 2,
            angle,
            lever_pulled: false,
            gate_open: false,
            has_key: false,
            door_open: false,
            seen: [0; SEEN_BYTES],
        }
    }

    /// What the tile at `(x, y)` is; outside the grid is wall.
    #[must_use]
    pub fn tile(&self, x: i16, y: i16) -> Tile {
        let spot = (u8::try_from(x).ok(), u8::try_from(y).ok());
        let is = |(sx, sy): (u8, u8)| spot == (Some(sx), Some(sy));

        if is(self.level.gate) && !self.gate_open {
            Tile::Gate
        } else if is(self.level.door) && !self.door_open {
            Tile::Door
        } else if is(self.level.lever) {
            Tile::Lever
        } else if is(self.level.stairs) {
            Tile::Stairs
        } else if self.level.is_wall(x, y) {
            Tile::Wall
        } else {
            Tile::Floor
        }
    }

    /// The viewing direction as a unit vector in 8.8 fixed point.
    #[must_use]
    pub const fn direction(&self) -> (i16, i16) {
        (cos(self.angle), sin(self.angle))
    }

    /// Where the key lies, in tile fixed point, while it has not been picked up.
    #[must_use]
    pub fn key(&self) -> Option<(i16, i16)> {
        let (kx, ky) = self.level.key;
        (!self.has_key).then(|| (i16::from(kx) * ONE + ONE / 2, i16::from(ky) * ONE + ONE / 2))
    }

    /// Turns by `turn` angle units and walks `forward` tile units along the view, sliding
    /// along walls. Returns [`Notice::Escaped`] when the player walks into the stairs.
    pub fn walk(&mut self, forward: i16, turn: i16) -> Option<Notice> {
        self.angle = self.angle.wrapping_add_signed(turn);
        if forward == 0 {
            return None;
        }

        let (dx, dy) = self.direction();
        let step_x = i16::try_from(i32::from(dx) * i32::from(forward) / 256).unwrap_or(0);
        let step_y = i16::try_from(i32::from(dy) * i32::from(forward) / 256).unwrap_or(0);

        let blocked_x = self.obstacle(self.x + step_x, self.y);
        if blocked_x.is_none() {
            self.x += step_x;
        }

        let blocked_y = self.obstacle(self.x, self.y + step_y);
        if blocked_y.is_none() {
            self.y += step_y;
        }

        let escaped = blocked_x == Some(Tile::Stairs) || blocked_y == Some(Tile::Stairs);
        escaped.then_some(Notice::Escaped)
    }

    /// Pad down: acts on the key nearby or on whatever is right in front.
    pub fn interact(&mut self) -> Option<Notice> {
        if let Some((kx, ky)) = self.key()
            && (kx - self.x).abs() < KEY_REACH
            && (ky - self.y).abs() < KEY_REACH
        {
            self.has_key = true;
            return Some(Notice::KeyFound);
        }

        let (dx, dy) = self.direction();
        let (probe_x, probe_y) = (ahead(self.x, dx), ahead(self.y, dy));
        match self.tile(probe_x >> 8, probe_y >> 8) {
            Tile::Lever if !self.lever_pulled => {
                self.lever_pulled = true;
                Some(Notice::LeverPulled)
            }
            Tile::Gate if self.lever_pulled => {
                self.gate_open = true;
                Some(Notice::GateOpened)
            }
            Tile::Gate => Some(Notice::GateClosed),
            Tile::Door if self.has_key => {
                self.door_open = true;
                Some(Notice::DoorOpened)
            }
            Tile::Door => Some(Notice::DoorLocked),
            Tile::Stairs => Some(Notice::Escaped),
            Tile::Floor | Tile::Wall | Tile::Lever => None,
        }
    }

    /// The solid tile the player's body would overlap at `(x, y)`, if any.
    fn obstacle(&self, x: i16, y: i16) -> Option<Tile> {
        [
            (-RADIUS, -RADIUS),
            (RADIUS, -RADIUS),
            (-RADIUS, RADIUS),
            (RADIUS, RADIUS),
        ]
        .into_iter()
        .map(|(ox, oy)| self.tile((x + ox) >> 8, (y + oy) >> 8))
        .find(|tile| tile.is_solid())
    }

    /// Marks the tile at `(x, y)` as seen.
    pub fn see(&mut self, x: i16, y: i16) {
        if let Some((byte, bit)) = seen_index(x, y)
            && let Some(slot) = self.seen.get_mut(byte)
        {
            *slot |= bit;
        }
    }

    /// Whether the tile at `(x, y)` has been seen.
    #[must_use]
    pub fn has_seen(&self, x: i16, y: i16) -> bool {
        seen_index(x, y)
            .and_then(|(byte, bit)| self.seen.get(byte).map(|slot| slot & bit != 0))
            .unwrap_or(false)
    }
}

/// The coordinate [`REACH`] ahead of `position` along a view direction component `direction`
/// (both 8.8); the product needs 32 bits.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the offset is within ±REACH"
)]
const fn ahead(position: i16, direction: i16) -> i16 {
    let offset = direction as i32 * REACH as i32 / ONE as i32;
    position + offset as i16
}

const _: () = {
    assert!(
        ahead(384, 256) == 589,
        "facing +x from 1.5 tiles probes 2.3"
    );
    assert!(
        ahead(384, -256) == 179,
        "facing -x from 1.5 tiles probes 0.7"
    );
};

/// Byte and bit mask of the tile `(x, y)` in the seen bitset; `None` outside the grid.
fn seen_index(x: i16, y: i16) -> Option<(usize, u8)> {
    let (column, row) = (u8::try_from(x).ok()?, u8::try_from(y).ok()?);
    if column >= WIDTH || row >= HEIGHT {
        return None;
    }

    let index = usize::from(row) * usize::from(WIDTH) + usize::from(column);
    Some((index / 8, 1 << (index % 8)))
}
