//! Draws the first-person view from the rays: one 2-pixel column per ray, with a dither or
//! pattern per kind of wall, the key as a sprite on the floor, and what the player carries.

use handheld::display::{Band, Fill, HEIGHT, WIDTH};

use super::raycast::{COLUMN_WIDTH, FOCAL, Hit, Sight};
use super::world::{ONE, Tile, World};

/// Screen row of the horizon.
const HORIZON: i16 = HEIGHT / 2;

/// Walls lower than this, in pixels, are far away and drawn faintly.
const FAR: u8 = 14;

/// Courses of bricks on a wall. Odd, so no mortar line sits still on the horizon.
const COURSES: i16 = 5;

/// Nearest floor row, counted below the horizon, that gets grid dots; further rows crowd.
const FLOOR_FROM: i16 = 5;

/// Width of a floor grid line, in 1/256 tiles.
const GRID_LINE: i32 = 20;

/// The key seen up close, 9 × 4, bit 0 on the left.
const KEY_BIG: [u16; 4] = [0b0_0000_0110, 0b1_1111_1001, 0b1_0100_1001, 0b0_0000_0110];

/// Width of [`KEY_BIG`] in dots.
const KEY_WIDTH: i16 = 9;

/// Rows of [`KEY_BIG`].
const KEY_ROWS: i16 = 4;

/// Camera plane half-width, as in [`super::raycast`]: 0.66 in 8.8.
const PLANE: i32 = 169;

/// Draws walls, the key and the inventory.
pub fn draw(band: &mut Band<'_>, world: &World, hits: &Sight) {
    for (column, hit) in (0_i16..).zip(hits) {
        draw_column(band, column * COLUMN_WIDTH, *hit, world.lever_pulled);
    }

    draw_floor(band, world, hits);
    draw_key(band, world, hits);
    if world.has_key {
        band.clear_rect(116, 0, 12, 6);
        band.sprite(118, 1, &KEY_BIG);
    }
}

/// Draws one column of wall at screen x `x`.
fn draw_column(band: &mut Band<'_>, x: i16, hit: Hit, lever_pulled: bool) {
    let height = i16::from(hit.height).min(HEIGHT);
    let top = HORIZON - height / 2;
    if !band.touches(top, height) {
        return;
    }

    let texture = hit.texture();
    let edge = texture == 0 || texture == 15;
    match hit.tile {
        Tile::Gate => {
            let fill = if texture % 4 < 2 {
                Fill::Solid
            } else {
                Fill::Empty
            };
            band.fill_rect(x, top, COLUMN_WIDTH, height, fill);
            outline(band, x, top, height);
            band.fill_rect(x, top + height / 4, COLUMN_WIDTH, 1, Fill::Solid);
        }
        Tile::Door => {
            let fill = if edge { Fill::Solid } else { Fill::Half };
            band.fill_rect(x, top, COLUMN_WIDTH, height, fill);
            if (7..=8).contains(&texture) {
                band.clear_rect(x, HORIZON - height / 8, COLUMN_WIDTH, (height / 6).max(1));
            }
        }
        Tile::Stairs => draw_stairs(band, x, top, height, edge),
        Tile::Lever => {
            band.fill_rect(x, top, COLUMN_WIDTH, height, wall_fill(hit));
            draw_lever(band, x, height, texture, lever_pulled);
        }
        Tile::Wall | Tile::Floor => {
            band.fill_rect(x, top, COLUMN_WIDTH, height, wall_fill(hit));
            draw_bricks(band, x, hit);
            outline(band, x, top, height);
        }
    }
}

/// Dark mortar lines over a near wall column: courses of bricks, each offset by half a
/// brick. Placed by the unclamped wall height, so the lines spread apart as the player
/// walks closer, which is what makes forward motion visible.
fn draw_bricks(band: &mut Band<'_>, x: i16, hit: Hit) {
    if hit.height < FAR {
        return;
    }

    let full = i16::from(hit.height);
    let top = HORIZON - full / 2;
    let course = (full / COURSES).max(1);
    for row in 0..COURSES {
        let course_top = top + full * row / COURSES;
        if row > 0 {
            band.clear_rect(x, course_top, COLUMN_WIDTH, 1);
        }

        let joint = if row % 2 == 0 { 0 } else { 8 };
        if hit.texture() == joint {
            band.clear_rect(x, course_top, 1, course);
        }
    }
}

/// The dither of a plain wall: faint far away, darker on faces along y, for depth.
fn wall_fill(hit: Hit) -> Fill {
    if hit.height < FAR {
        Fill::Quarter
    } else if hit.y_side() {
        Fill::Half
    } else {
        Fill::Solid
    }
}

/// Lights the top and bottom pixel of a wall column, so walls keep their shape when dithered.
fn outline(band: &mut Band<'_>, x: i16, top: i16, height: i16) {
    band.fill_rect(x, top, COLUMN_WIDTH, 1, Fill::Solid);
    band.fill_rect(x, top + height - 1, COLUMN_WIDTH, 1, Fill::Solid);
}

/// A dark doorway with steps going down.
fn draw_stairs(band: &mut Band<'_>, x: i16, top: i16, height: i16, edge: bool) {
    if edge {
        band.fill_rect(x, top, COLUMN_WIDTH, height, Fill::Solid);
        return;
    }

    outline(band, x, top, height);
    for step in 1..5 {
        band.fill_rect(
            x,
            top + height * (4 + step) / 9,
            COLUMN_WIDTH,
            1,
            Fill::Solid,
        );
    }
}

/// A plate on the wall with a handle, up until pulled, then down.
fn draw_lever(band: &mut Band<'_>, x: i16, height: i16, texture: u8, pulled: bool) {
    if !(5..=10).contains(&texture) {
        return;
    }

    let reach = (height / 4).max(1);
    band.clear_rect(x, HORIZON - reach, COLUMN_WIDTH, 2 * reach);
    if (7..=8).contains(&texture) {
        let top = if pulled { HORIZON } else { HORIZON - reach };
        band.fill_rect(x, top, COLUMN_WIDTH, reach, Fill::Solid);
    }
}

/// Dots on the floor where the tile edges run, on every other pixel, so the floor scrolls
/// under the player. Each row is one division; the columns then step by additions only.
fn draw_floor(band: &mut Band<'_>, world: &World, hits: &Sight) {
    let (dx, dy) = world.direction();
    let (dx, dy) = (i32::from(dx), i32::from(dy));
    let (plane_x, plane_y) = (-dy * PLANE / 256, dx * PLANE / 256);

    for y in HORIZON + FLOOR_FROM..HEIGHT {
        if !band.touches(y, 1) {
            continue;
        }

        // Distance of this row's floor in 8.8 tiles, where a wall's bottom edge would be.
        let distance = FOCAL * i32::from(ONE) / (2 * i32::from(y - HORIZON));
        // Floor point under the leftmost column and the step per column, in 16.16 tiles.
        let mut floor_x = (i32::from(world.x) << 8) + distance * (dx - plane_x);
        let mut floor_y = (i32::from(world.y) << 8) + distance * (dy - plane_y);
        let step_x = distance * 2 * plane_x / i32::from(WIDTH / COLUMN_WIDTH);
        let step_y = distance * 2 * plane_y / i32::from(WIDTH / COLUMN_WIDTH);

        for (column, hit) in (0_i16..).zip(hits) {
            let on_line = (floor_x >> 8) & 255 < GRID_LINE || (floor_y >> 8) & 255 < GRID_LINE;
            let below_wall = y > HORIZON + i16::from(hit.height) / 2;
            if on_line && below_wall && (column + y) % 2 == 0 {
                band.set(column * COLUMN_WIDTH, y);
            }

            floor_x += step_x;
            floor_y += step_y;
        }
    }
}

/// Draws the key where it lies, if it is in front and no wall hides it.
fn draw_key(band: &mut Band<'_>, world: &World, hits: &Sight) {
    let Some((key_x, key_y)) = world.key() else {
        return;
    };

    let (dx, dy) = world.direction();
    let (rel_x, rel_y) = (i32::from(key_x - world.x), i32::from(key_y - world.y));
    let depth = (rel_x * i32::from(dx) + rel_y * i32::from(dy)) / 256;
    if depth < 32 {
        return;
    }

    let lateral = (-rel_x * i32::from(dy) + rel_y * i32::from(dx)) / 256;
    let Ok(screen_x) = i16::try_from(64 + 64 * 256 * lateral / (depth * PLANE)) else {
        return;
    };
    let size = FOCAL * i32::from(ONE) / depth;
    let column = usize::try_from(screen_x / COLUMN_WIDTH).ok();
    let hidden = column
        .and_then(|column| hits.get(column))
        .is_none_or(|hit| i32::from(hit.height) > size);
    if hidden {
        return;
    }

    // Floats a fifth of a wall below the eyes, scaled with distance, 1 to 4 pixels per dot.
    let scale = i16::try_from(size / 16).unwrap_or(4).clamp(1, 4);
    let center_y = HORIZON + i16::try_from(size / 5).unwrap_or(HEIGHT);
    draw_scaled_key(band, screen_x, center_y, scale);
}

/// Draws [`KEY_BIG`] centered on `(x, y)` with each dot `scale` pixels wide, on a cleared
/// border so it stands out from the floor dots.
fn draw_scaled_key(band: &mut Band<'_>, x: i16, y: i16, scale: i16) {
    let (width, height) = (KEY_WIDTH * scale, KEY_ROWS * scale);
    let (left, top) = (x - width / 2, y - height / 2);
    if !band.touches(top - 2, height + 4) {
        return;
    }

    band.clear_rect(left - 2, top - 2, width + 4, height + 4);
    for (row, bits) in (0..).zip(KEY_BIG) {
        for column in 0..KEY_WIDTH {
            if bits & (1 << column) != 0 {
                let (px, py) = (left + column * scale, top + row * scale);
                band.fill_rect(px, py, scale, scale, Fill::Solid);
            }
        }
    }
}
