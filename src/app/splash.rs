//! The splash screen: an arcade-style title, a beach ball rolling past, and a jingle.

use handheld::display::{Band, WIDTH};

use super::{Events, Input, Sound};
use crate::art::{BALL, BALL_FRAMES, BALL_SIZE};

/// Frames the splash stays up without input: about 3 s at 30 fps.
const DURATION: u16 = 90;

/// Screen row of the rolling ball's top edge.
const BALL_Y: i16 = 46;

/// Pixels the ball rolls per frame.
const ROLL_SPEED: i16 = 2;

/// The splash screen's state.
#[derive(Default)]
pub struct Splash {
    /// Frames shown so far.
    frame: u16,
}

impl Splash {
    /// Advances one frame; asks for the jingle on the first.
    pub fn update(&mut self, _input: &Input) -> Events {
        let first = self.frame == 0;
        self.frame = self.frame.saturating_add(1);

        Events {
            sound: first.then_some(Sound::Jingle),
            entered: first.then_some("splash"),
            ..Events::default()
        }
    }

    /// Whether to move on: time is up, or a button was pressed.
    pub fn is_done(&self, input: &Input) -> bool {
        self.frame >= DURATION || !input.pressed.is_empty()
    }

    /// Draws the title and the ball rolling from left to right.
    pub fn draw(&self, band: &mut Band<'_>) {
        band.title("GAME ON", 6);
        band.text_centered("PLAYER 1 READY", 28);

        let travelled = i16::try_from(self.frame)
            .unwrap_or(i16::MAX)
            .saturating_mul(ROLL_SPEED);
        let x = (travelled - BALL_SIZE) % (WIDTH + BALL_SIZE);
        let frame = usize::from(self.frame / 2) % BALL_FRAMES;
        if let Some(sprite) = BALL.get(frame) {
            band.sprite(x, BALL_Y, sprite);
        }
    }
}
