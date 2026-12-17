//! Volley: pong with a spinning beach ball. The player's hand is on the right, steered with
//! the joystick; the computer plays the left hand. First to 7 wins.
//!
//! ```mermaid
//! flowchart LR
//!     u[update] --> p[move player hand]
//!     p --> c[move cpu hand]
//!     c --> s{serving?}
//!     s -- yes --> w[count down, launch]
//!     s -- no --> b[move ball, bounce walls, spin]
//!     b --> h[hand hits]
//!     h --> o[ball out? score, serve or finish]
//! ```

mod physics;

use handheld::display::{Band, Fill, Line, WIDTH};
use ufmt::uwrite;

use self::physics::{
    FIELD_BOTTOM, FIELD_TOP, SERVE_SPEED, SUB, bounce, deflect, speed_up, to_pixels,
};
use super::{Events, Input, Rng, Sound};
use crate::art::{BALL, BALL_FRAMES, BALL_SIZE, HAND_HEIGHT, HAND_WIDTH, LEFT_HAND, RIGHT_HAND};

/// Points needed to win a match.
const WINNING_SCORE: u8 = 7;

/// Screen column of the computer's hand.
const CPU_X: i16 = 2;

/// Screen column of the player's hand.
const PLAYER_X: i16 = 122;

/// Width of the strip in front of a hand where the ball counts as caught, in pixels.
const CATCH_DEPTH: i16 = 5;

/// Topmost position of a hand, in fixed point.
const HAND_MIN_Y: i16 = FIELD_TOP * SUB;

/// Lowest position of a hand, in fixed point.
const HAND_MAX_Y: i16 = (FIELD_BOTTOM - HAND_HEIGHT) * SUB;

/// Hand position centered in the field, in fixed point.
const HAND_CENTER_Y: i16 = HAND_MIN_Y.midpoint(HAND_MAX_Y);

/// Computer hand speed cap, in fixed point per frame (about 1.4 px): slower than a steep
/// fast ball, so the computer can be beaten.
const CPU_SPEED: i16 = 22;

/// The computer only chases the ball once it is left of this screen column.
const CPU_REACTION_X: i16 = 96;

/// Frames between a point and the next serve; the ball blinks meanwhile.
const SERVE_DELAY: u8 = 40;

/// How a finished match ended.
#[derive(Clone, Copy)]
pub struct Outcome {
    /// Whether the player won.
    pub won: bool,
    /// The computer's final score.
    pub cpu: u8,
    /// The player's final score.
    pub player: u8,
    /// Most hand hits in one rally during the match.
    pub longest_rally: u16,
}

/// The ball, in fixed point.
struct Ball {
    /// Left edge.
    x: i16,
    /// Top edge.
    y: i16,
    /// Horizontal speed; positive is toward the player.
    vx: i16,
    /// Vertical speed; positive is down.
    vy: i16,
}

/// A match in progress.
pub struct Volley {
    /// The ball.
    ball: Ball,
    /// Top edge of the computer's hand, in fixed point.
    cpu: i16,
    /// Top edge of the player's hand, in fixed point.
    player: i16,
    /// The computer's score.
    cpu_score: u8,
    /// The player's score.
    player_score: u8,
    /// Hand hits in the current rally.
    rally: u16,
    /// Most hand hits in one rally so far.
    longest_rally: u16,
    /// Frames left before the next serve; zero while the ball is in play.
    serve_wait: u8,
    /// Ball rotation accumulator; its top bits pick the sprite frame.
    spin: u16,
    /// Spin direction: flips on every hand hit.
    spin_forward: bool,
}

impl Volley {
    /// A new match, serving toward the player after the usual delay.
    pub fn new(rng: &mut Rng) -> Self {
        let mut volley = Self {
            ball: Ball {
                x: 0,
                y: 0,
                vx: 0,
                vy: 0,
            },
            cpu: HAND_CENTER_Y,
            player: HAND_CENTER_Y,
            cpu_score: 0,
            player_score: 0,
            rally: 0,
            longest_rally: 0,
            serve_wait: 0,
            spin: 0,
            spin_forward: true,
        };
        volley.prepare_serve(true, rng);
        volley
    }

    /// Advances one frame. Returns the events to carry out and, once a side has won, the
    /// match's outcome.
    pub fn update(&mut self, input: &Input, rng: &mut Rng) -> (Events, Option<Outcome>) {
        self.move_player(input);
        self.move_cpu();

        if self.serve_wait > 0 {
            self.serve_wait -= 1;
            return (Events::default(), None);
        }

        let mut sound = self.move_ball();
        if self.catch_hits() {
            sound = Some(Sound::Hit);
        }

        let (point_sound, outcome) = self.check_out(rng);
        let events = Events {
            sound: point_sound.or(sound),
            ..Events::default()
        };

        (events, outcome)
    }

    /// Steers the player's hand: stick deflection sets its speed.
    fn move_player(&mut self, input: &Input) {
        let speed = input.stick_y / 11;
        self.player = (self.player + speed).clamp(HAND_MIN_Y, HAND_MAX_Y);
    }

    /// Moves the computer's hand toward the ball once it approaches, else back to center.
    fn move_cpu(&mut self) {
        let approaching =
            self.serve_wait == 0 && self.ball.vx < 0 && to_pixels(self.ball.x) < CPU_REACTION_X;
        let target = if approaching {
            self.ball.y + (BALL_SIZE - HAND_HEIGHT) * SUB / 2
        } else {
            HAND_CENTER_Y
        };

        let step = (target - self.cpu).clamp(-CPU_SPEED, CPU_SPEED);
        self.cpu = (self.cpu + step).clamp(HAND_MIN_Y, HAND_MAX_Y);
    }

    /// Moves and spins the ball and bounces it off the walls; returns a wall sound if one hit.
    fn move_ball(&mut self) -> Option<Sound> {
        self.ball.x += self.ball.vx;
        let (y, vy, hit_wall) = bounce(self.ball.y + self.ball.vy, self.ball.vy);
        self.ball.y = y;
        self.ball.vy = vy;

        let turn = self.ball.vx.unsigned_abs();
        self.spin = if self.spin_forward {
            self.spin.wrapping_add(turn)
        } else {
            self.spin.wrapping_sub(turn)
        };

        hit_wall.then_some(Sound::Wall)
    }

    /// Returns the ball off whichever hand it reached; returns whether one did.
    fn catch_hits(&mut self) -> bool {
        let left = to_pixels(self.ball.x);
        let right = left + BALL_SIZE;

        let player_catch = self.ball.vx > 0
            && (PLAYER_X..PLAYER_X + CATCH_DEPTH).contains(&right)
            && self.overlaps(self.player);
        let cpu_face = CPU_X + HAND_WIDTH;
        let cpu_catch = self.ball.vx < 0
            && (cpu_face - CATCH_DEPTH..cpu_face).contains(&left)
            && self.overlaps(self.cpu);

        if player_catch {
            self.return_ball(self.player, (PLAYER_X - BALL_SIZE) * SUB);
        } else if cpu_catch {
            self.return_ball(self.cpu, cpu_face * SUB);
        }

        player_catch || cpu_catch
    }

    /// Whether the ball overlaps vertically with a hand whose top edge is `hand`.
    fn overlaps(&self, hand: i16) -> bool {
        let ball_top = to_pixels(self.ball.y);
        let hand_top = to_pixels(hand);
        ball_top < hand_top + HAND_HEIGHT && ball_top + BALL_SIZE > hand_top
    }

    /// Sends the ball back from the hand at `hand`, placing its left edge at `x`.
    fn return_ball(&mut self, hand: i16, x: i16) {
        let speed = speed_up(self.ball.vx.abs());
        let offset = to_pixels(self.ball.y - hand) + (BALL_SIZE - HAND_HEIGHT) / 2;

        self.ball.vx = if self.ball.vx > 0 { -speed } else { speed };
        self.ball.vy = deflect(offset, speed);
        self.ball.x = x;
        self.spin_forward = !self.spin_forward;
        self.rally = self.rally.saturating_add(1);
    }

    /// Scores a ball that left the field. Returns the point's sound and, if that point
    /// decided the match, its outcome; otherwise lines up the next serve.
    fn check_out(&mut self, rng: &mut Rng) -> (Option<Sound>, Option<Outcome>) {
        let left = to_pixels(self.ball.x);
        let player_scored = left + BALL_SIZE < 0;
        let cpu_scored = left > WIDTH;
        if !player_scored && !cpu_scored {
            return (None, None);
        }

        self.longest_rally = self.longest_rally.max(self.rally);
        self.rally = 0;
        if player_scored {
            self.player_score += 1;
        } else {
            self.cpu_score += 1;
        }

        if self.player_score >= WINNING_SCORE || self.cpu_score >= WINNING_SCORE {
            return (None, Some(self.outcome()));
        }

        self.prepare_serve(cpu_scored, rng);
        let sound = if player_scored {
            Sound::Point
        } else {
            Sound::Miss
        };
        (Some(sound), None)
    }

    /// The match result as it stands.
    fn outcome(&self) -> Outcome {
        Outcome {
            won: self.player_score > self.cpu_score,
            cpu: self.cpu_score,
            player: self.player_score,
            longest_rally: self.longest_rally,
        }
    }

    /// Centers the ball and schedules a serve toward the player (`toward_player`) or the
    /// computer, at a random shallow angle.
    fn prepare_serve(&mut self, toward_player: bool, rng: &mut Rng) {
        let random = i16::try_from(rng.below(33)).unwrap_or(0);
        self.ball = Ball {
            x: (WIDTH - BALL_SIZE) * SUB / 2,
            y: (FIELD_TOP + FIELD_BOTTOM - BALL_SIZE) * SUB / 2,
            vx: if toward_player {
                SERVE_SPEED
            } else {
                -SERVE_SPEED
            },
            vy: random - 16,
        };
        self.serve_wait = SERVE_DELAY;
    }

    /// Draws the score, walls, net, hands and ball.
    pub fn draw(&self, band: &mut Band<'_>) {
        self.draw_score(band);

        band.fill_rect(0, FIELD_TOP - 1, WIDTH, 1, Fill::Solid);
        band.fill_rect(0, FIELD_BOTTOM, WIDTH, 1, Fill::Solid);
        for y in (FIELD_TOP..FIELD_BOTTOM).step_by(4) {
            band.fill_rect(WIDTH / 2 - 1, y, 2, 2, Fill::Half);
        }

        band.sprite(CPU_X, to_pixels(self.cpu), &LEFT_HAND);
        band.sprite(PLAYER_X, to_pixels(self.player), &RIGHT_HAND);

        let blink_off = self.serve_wait > 0 && (self.serve_wait / 4) % 2 == 1;
        if !blink_off {
            let frame = usize::from(self.spin >> 7) % BALL_FRAMES;
            if let Some(sprite) = BALL.get(frame) {
                band.sprite(to_pixels(self.ball.x), to_pixels(self.ball.y), sprite);
            }
        }
    }

    /// Draws both scores either side of the net, and the running rally on the right.
    fn draw_score(&self, band: &mut Band<'_>) {
        if !band.touches(0, FIELD_TOP) {
            return;
        }

        let mut cpu = Line::default();
        let _ = uwrite!(cpu, "{}", self.cpu_score);
        band.text(cpu.as_bytes(), WIDTH / 2 - 10, 1);

        let mut player = Line::default();
        let _ = uwrite!(player, "{}", self.player_score);
        band.text(player.as_bytes(), WIDTH / 2 + 5, 1);

        if self.rally > 0 {
            let mut rally = Line::default();
            let _ = uwrite!(rally, "x{}", self.rally);
            band.text(rally.as_bytes(), WIDTH - 30, 1);
        }
    }
}
