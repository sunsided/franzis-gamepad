//! The game menu: Volley and Dungeon, plus the stored Volley records.
//!
//! Pad up and down, or a flick of the stick, pick a game; pad right starts it. The stick
//! never confirms anything.

use handheld::display::{Band, Line};
use handheld::pad::Button;
use handheld::records::Records;
use ufmt::uwrite;

use super::{Flick, Input};

/// Frames per half blink of the cursor: on for 15, off for 15.
const BLINK: u8 = 15;

/// Screen row of the first entry; the second is [`ENTRY_GAP`] below.
const FIRST_ENTRY: i16 = 14;

/// Rows between entries.
const ENTRY_GAP: i16 = 10;

/// A game in the menu.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Game {
    /// Pong against the computer.
    Volley,
    /// Lever, gate, key and door in a maze.
    Dungeon,
}

impl Game {
    /// The name shown in the menu.
    const fn name(self) -> &'static str {
        match self {
            Self::Volley => "VOLLEY",
            Self::Dungeon => "DUNGEON",
        }
    }
}

/// The menu's state.
pub struct Menu {
    /// Frame counter for the blinking cursor; wraps.
    frame: u8,
    /// The entry under the cursor.
    selected: Game,
}

impl Menu {
    /// A menu with the cursor on `selected`.
    pub const fn new(selected: Game) -> Self {
        Self { frame: 0, selected }
    }

    /// Moves the cursor or starts a game; returns the game to start, if any.
    pub fn update(&mut self, input: &Input) -> Option<Game> {
        self.frame = self.frame.wrapping_add(1);

        let pad_moved =
            input.pressed.is_pressed(Button::Up) || input.pressed.is_pressed(Button::Down);
        if pad_moved || input.flick != Flick::None {
            self.selected = match self.selected {
                Game::Volley => Game::Dungeon,
                Game::Dungeon => Game::Volley,
            };
            self.frame = 0;
        }

        input
            .pressed
            .is_pressed(Button::Right)
            .then_some(self.selected)
    }

    /// Draws the heading, the entries with the cursor, the records and a hint.
    pub fn draw(&self, band: &mut Band<'_>, records: &Records) {
        band.text_centered("- GAMES -", 2);

        for (row, game) in (0..).zip([Game::Volley, Game::Dungeon]) {
            let y = FIRST_ENTRY + row * ENTRY_GAP;
            if game == self.selected && (self.frame / BLINK) % 2 == 0 {
                band.text(">", 34, y);
            }
            band.text(game.name(), 46, y);
        }

        let mut rally = Line::default();
        let _ = uwrite!(rally, "BEST RALLY {}", records.best_rally);
        band.text_centered(rally.as_bytes(), 37);

        let mut streak = Line::default();
        let _ = uwrite!(
            streak,
            "STREAK {}  BEST {}",
            records.streak,
            records.best_streak
        );
        band.text_centered(streak.as_bytes(), 46);

        band.text_centered("PLAY >", 57);
    }
}
