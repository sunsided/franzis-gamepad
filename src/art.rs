//! Sprites, computed at compile time: the spinning beach ball and the players' hands.
//!
//! Sprites are row-major: one `u16` per pixel row, bit 0 the leftmost pixel, as
//! [`Band::sprite`](handheld::display::Band::sprite) expects.

/// Side length of the ball sprite in pixels.
pub const BALL_SIZE: i16 = 9;

/// Number of rotation frames of the ball.
pub const BALL_FRAMES: usize = 8;

/// Degrees the ball turns between frames. Its pattern repeats every 120°, so eight 15° steps
/// make one seamless cycle.
const DEGREES_PER_FRAME: i32 = 15;

/// The beach ball's rotation frames.
pub const BALL: [[u16; 9]; BALL_FRAMES] = ball_frames();

/// Width of a hand sprite in pixels.
pub const HAND_WIDTH: i16 = 4;

/// Height of a hand sprite in pixels.
pub const HAND_HEIGHT: i16 = 14;

/// The player's right hand: palm on the right, thumb on top, fingertips facing the ball (left).
pub const RIGHT_HAND: [u16; 14] = [
    0b1110, 0b1111, 0b1100, 0b1111, 0b1111, 0b1110, 0b1111, 0b1111, 0b1110, 0b1111, 0b1111, 0b1110,
    0b1111, 0b0110,
];

/// The computer's left hand: [`RIGHT_HAND`] mirrored.
pub const LEFT_HAND: [u16; 14] = mirror_hand(RIGHT_HAND);

/// Builds all frames of the ball. See [`ball_pixel`] for the drawing.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "row < 9 and frame < 8: tiny indices; TryFrom is not usable in const fn"
)]
const fn ball_frames() -> [[u16; 9]; BALL_FRAMES] {
    let mut frames = [[0; 9]; BALL_FRAMES];
    let mut frame = 0;
    while frame < BALL_FRAMES {
        let mut row = 0;
        while row < 9 {
            let mut column = 0;
            while column < 9 {
                if ball_pixel(column - 4, row as i32 - 4, frame as i32 * DEGREES_PER_FRAME) {
                    frames[frame][row] |= 1 << column;
                }

                column += 1;
            }

            row += 1;
        }

        frame += 1;
    }

    frames
}

/// Whether the ball pixel at offset `(dx, dy)` from the center is lit when turned by
/// `rotation` degrees.
///
/// The ball is a ring with six wedge panels inside, cycling solid, checkered and empty: the
/// monochrome stand-in for a beach ball's colors.
const fn ball_pixel(dx: i32, dy: i32, rotation: i32) -> bool {
    let distance = dx * dx + dy * dy;
    if distance > 20 {
        return false;
    }

    if distance >= 13 || distance == 0 {
        return true;
    }

    let panel = (angle(dx, dy) + 360 - rotation) % 360 / 60;
    match panel % 3 {
        0 => true,
        1 => (dx + dy) & 1 == 0,
        _ => false,
    }
}

/// Approximate direction of `(dx, dy)` in degrees, 0 to 359, counter-clockwise from +x
/// with y pointing down the screen. Within a few degrees, plenty for a 9-pixel ball.
const fn angle(dx: i32, dy: i32) -> i32 {
    let (ax, ay) = (dx.abs(), dy.abs());
    if ax == 0 && ay == 0 {
        return 0;
    }

    let first_quadrant = if ax >= ay {
        45 * ay / ax
    } else {
        90 - 45 * ax / ay
    };
    match (dx >= 0, dy >= 0) {
        (true, true) => first_quadrant,
        (false, true) => 180 - first_quadrant,
        (false, false) => 180 + first_quadrant,
        (true, false) => (360 - first_quadrant) % 360,
    }
}

/// Mirrors a 4-pixel-wide sprite left to right.
const fn mirror_hand(rows: [u16; 14]) -> [u16; 14] {
    let mut mirrored = [0; 14];
    let mut row = 0;
    while row < 14 {
        let mut bit = 0;
        while bit < 4 {
            if rows[row] & (1 << bit) != 0 {
                mirrored[row] |= 1 << (3 - bit);
            }

            bit += 1;
        }

        row += 1;
    }

    mirrored
}

const _: () = {
    assert!(
        angle(1, 0) == 0 && angle(0, 1) == 90,
        "angle starts at +x and turns toward +y"
    );
    assert!(
        angle(-1, 0) == 180 && angle(0, -1) == 270,
        "angle covers all quadrants"
    );
    assert!(BALL[0][4] & (1 << 4) != 0, "the ball's center is lit");
    assert!(BALL[0][0] & 1 == 0, "the ball's corners are clear");
    assert!(
        BALL[0][4] & 1 != 0 && BALL[0][4] & (1 << 8) != 0,
        "the ring reaches the edges"
    );
    assert!(
        BALL[0][2] != BALL[1][2] || BALL[0][6] != BALL[1][6],
        "frames differ: it spins"
    );
    assert!(LEFT_HAND[0] == 0b0111, "the left hand mirrors the right");
};
