//! The in-game menu, opened with pad up: resume, or quit to the game menu.
//!
//! Pad up and down, or a flick of the stick, pick an entry; pad right confirms it, pad left
//! resumes. The stick never confirms anything.

use handheld::display::{Band, Fill};
use handheld::pad::Button;

use super::{Flick, Input};

/// Left edge of the menu box.
const BOX_X: i16 = 20;

/// Top edge of the menu box.
const BOX_Y: i16 = 16;

/// Width of the menu box.
const BOX_WIDTH: i16 = 88;

/// Height of the menu box.
const BOX_HEIGHT: i16 = 40;

/// Frames per half blink of the cursor.
const BLINK: u8 = 10;

/// What the player chose in the in-game menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Stay in the menu.
    Stay,
    /// Back to the game.
    Resume,
    /// Leave the game for the game menu.
    Quit,
}

/// The in-game menu's state.
#[derive(Default)]
pub struct Pause {
    /// Whether the cursor is on "quit" rather than "resume".
    on_quit: bool,
    /// Frame counter for the blinking cursor; wraps.
    frame: u8,
}

impl Pause {
    /// Handles one frame of input.
    pub fn update(&mut self, input: &Input) -> Choice {
        self.frame = self.frame.wrapping_add(1);

        let pad_moved =
            input.pressed.is_pressed(Button::Up) || input.pressed.is_pressed(Button::Down);
        if pad_moved || input.flick != Flick::None {
            self.on_quit = !self.on_quit;
            self.frame = 0;
        }

        if input.pressed.is_pressed(Button::Left) {
            return Choice::Resume;
        }

        if !input.pressed.is_pressed(Button::Right) {
            return Choice::Stay;
        }

        if self.on_quit {
            Choice::Quit
        } else {
            Choice::Resume
        }
    }

    /// Draws the menu box over whatever is behind it.
    pub fn draw(&self, band: &mut Band<'_>) {
        if !band.touches(BOX_Y, BOX_HEIGHT) {
            return;
        }

        band.clear_rect(BOX_X, BOX_Y, BOX_WIDTH, BOX_HEIGHT);
        band.fill_rect(BOX_X, BOX_Y, BOX_WIDTH, 1, Fill::Solid);
        band.fill_rect(BOX_X, BOX_Y + BOX_HEIGHT - 1, BOX_WIDTH, 1, Fill::Solid);
        band.fill_rect(BOX_X, BOX_Y, 1, BOX_HEIGHT, Fill::Solid);
        band.fill_rect(BOX_X + BOX_WIDTH - 1, BOX_Y, 1, BOX_HEIGHT, Fill::Solid);

        band.text("RESUME", BOX_X + 14, BOX_Y + 5);
        band.text("QUIT TO MENU", BOX_X + 14, BOX_Y + 15);
        if (self.frame / BLINK) % 2 == 0 {
            let cursor_y = if self.on_quit { BOX_Y + 15 } else { BOX_Y + 5 };
            band.text(">", BOX_X + 5, cursor_y);
        }

        band.fill_rect(BOX_X + 4, BOX_Y + 25, BOX_WIDTH - 8, 1, Fill::Half);
        band.text_centered("< BACK    OK >", BOX_Y + 29);
    }
}
