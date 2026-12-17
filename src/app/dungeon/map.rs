//! Draws the map of what the player has seen: 4 × 4 pixels per tile, the player as a
//! blinking dot with a pixel showing where they look.

use handheld::display::{Band, Fill};

use super::level::{HEIGHT, WIDTH};
use super::world::{Tile, World};

/// Pixels per tile on the map.
const SCALE: i16 = 4;

/// Left edge of the map on screen.
const LEFT: i16 = (128 - WIDTH as i16 * SCALE) / 2;

/// Top edge of the map on screen.
const TOP: i16 = (64 - HEIGHT as i16 * SCALE) / 2;

/// Draws the seen tiles, the key if seen, the player and the inventory.
pub fn draw(band: &mut Band<'_>, world: &World, blink: bool) {
    for y in 0..i16::from(HEIGHT) {
        let screen_y = TOP + y * SCALE;
        if !band.touches(screen_y, SCALE) {
            continue;
        }

        for x in 0..i16::from(WIDTH) {
            if world.has_seen(x, y) {
                draw_tile(band, world.tile(x, y), LEFT + x * SCALE, screen_y, blink);
            }
        }
    }

    if let Some((key_x, key_y)) = world.key()
        && blink
        && world.has_seen(key_x >> 8, key_y >> 8)
    {
        band.fill_rect(
            to_screen(key_x, LEFT) - 1,
            to_screen(key_y, TOP) - 1,
            2,
            2,
            Fill::Solid,
        );
    }

    draw_player(band, world, blink);
    if world.has_key {
        band.text("KEY", 0, 0);
    }
}

/// Draws one seen tile with its top-left corner at `(x, y)`.
fn draw_tile(band: &mut Band<'_>, tile: Tile, x: i16, y: i16, blink: bool) {
    let fill = match tile {
        Tile::Floor => return,
        Tile::Wall => Fill::Half,
        Tile::Gate | Tile::Door => Fill::Solid,
        Tile::Lever | Tile::Stairs => {
            if blink {
                Fill::Solid
            } else {
                Fill::Empty
            }
        }
    };
    band.fill_rect(x, y, SCALE, SCALE, fill);
}

/// Draws the player, and a pixel ahead of them in the direction they look.
fn draw_player(band: &mut Band<'_>, world: &World, blink: bool) {
    let (x, y) = (to_screen(world.x, LEFT), to_screen(world.y, TOP));
    let (dx, dy) = world.direction();
    band.set(x + dx * 3 / 256, y + dy * 3 / 256);
    if blink {
        band.fill_rect(x - 1, y - 1, 2, 2, Fill::Solid);
    }
}

/// Screen coordinate of a world coordinate (8.8 tiles) on the map starting at `origin`.
fn to_screen(position: i16, origin: i16) -> i16 {
    origin + position * SCALE / 256
}
