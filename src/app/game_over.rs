//! The result screen after a match.

use handheld::display::{Band, Line};
use handheld::records::Records;
use ufmt::uwrite;

use super::Input;
use super::volley::Outcome;

/// Frames before a button press counts, so a press meant for the match does not skip this.
const LOCKOUT: u8 = 30;

/// The result screen's state.
pub struct GameOver {
    /// How the match ended.
    outcome: Outcome,
    /// Whether the match broke a record.
    record: bool,
    /// Frames shown so far, saturating at [`LOCKOUT`].
    frame: u8,
}

impl GameOver {
    /// Shows `outcome`; `record` marks a broken record.
    pub fn new(outcome: Outcome, record: bool) -> Self {
        Self {
            outcome,
            record,
            frame: 0,
        }
    }

    /// Advances one frame; returns whether to leave for the menu.
    pub fn update(&mut self, input: &Input) -> bool {
        if self.frame < LOCKOUT {
            self.frame += 1;
            return false;
        }

        !input.pressed.is_empty()
    }

    /// Draws the verdict, the final score, the match's longest rally and the streak.
    pub fn draw(&self, band: &mut Band<'_>, records: &Records) {
        band.title(
            if self.outcome.won {
                "YOU WIN"
            } else {
                "CPU WINS"
            },
            2,
        );

        let mut score = Line::default();
        let _ = uwrite!(
            score,
            "CPU {} : {} YOU",
            self.outcome.cpu,
            self.outcome.player
        );
        band.text_centered(score.as_bytes(), 22);

        let mut rally = Line::default();
        let _ = uwrite!(rally, "LONGEST RALLY {}", self.outcome.longest_rally);
        band.text_centered(rally.as_bytes(), 34);

        let mut streak = Line::default();
        let _ = uwrite!(streak, "STREAK {}", records.streak);
        band.text_centered(streak.as_bytes(), 44);

        if self.record {
            band.text_centered("NEW RECORD!", 56);
        }
    }
}
