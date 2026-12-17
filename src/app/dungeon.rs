//! Dungeon: find the lever to open the gate, the key behind it, and the door to the stairs.
//! After retroui's Dungeon, seen in first person or on a map of what was seen.
//!
//! The stick walks (up and down) and turns (left and right). Pad down acts on what is in
//! front: pulls the lever, opens gate and door, picks up the key. Pad left switches between
//! view and map.
//!
//! ```mermaid
//! flowchart LR
//!     input["stick + pad"] --> walk["World::walk"]
//!     input -->|pad down| act["World::interact"]
//!     walk --> cast["raycast::cast"]
//!     act --> cast
//!     cast --> draw{"map?"}
//!     draw -->|no| view["view::draw"]
//!     draw -->|yes| map["map::draw"]
//! ```

mod level;
mod map;
mod raycast;
mod trig;
mod view;
mod world;

use handheld::display::{Band, Fill, WIDTH};
use handheld::pad::Button;

use self::level::Level;
pub use self::raycast::{BLIND, Sight};
use self::world::{Notice, World};
use super::{Events, Input, Sound};

/// Divides stick deflection times elapsed ticks into walking distance (8.8 tiles): about
/// 2 tiles per second at full deflection.
const WALK_DIVISOR: i32 = 14_000;

/// Divides the turn curve times elapsed ticks into turning (65 536 per turn): about 0.3
/// turns per second at full deflection.
const TURN_DIVISOR: i32 = 320;

/// Deflection that scales the turn curve back to stick units: `x · |x| / TURN_CURVE`.
const TURN_CURVE: i32 = 480;

/// Longest single step, in 8.8 tiles: below the player's radius, so a long frame cannot
/// carry them through a wall.
const STRIDE: i16 = 48;

/// Frames a notice stays on screen.
const NOTICE_FRAMES: u8 = 45;

/// Frames after escaping before a button returns to the menu.
const LOCKOUT: u8 = 30;

/// A dungeon run in progress.
pub struct Dungeon {
    /// The level and the player in it.
    world: World,
    /// Whether the map is shown instead of the view.
    showing_map: bool,
    /// The last notice, shown while `notice_frames` counts down.
    notice: Option<Notice>,
    /// Frames the notice stays on screen.
    notice_frames: u8,
    /// Frames since escaping; `None` while still inside.
    escaped: Option<u8>,
    /// Frame counter for blinking; wraps.
    frame: u8,
}

impl Dungeon {
    /// Starts at the beginning of `level`. Call [`Dungeon::update`] before the first draw.
    fn new(level: Level) -> Self {
        Self {
            world: World::new(level),
            showing_map: false,
            notice: None,
            notice_frames: 0,
            escaped: None,
            frame: 0,
        }
    }

    /// Advances one frame and casts the rays into `sight`. Returns the events and whether
    /// the player wants back to the menu.
    pub fn update(&mut self, input: &Input, sight: &mut Sight) -> (Events, bool) {
        self.frame = self.frame.wrapping_add(1);
        self.notice_frames = self.notice_frames.saturating_sub(1);

        if let Some(frames) = &mut self.escaped {
            *frames = frames.saturating_add(1);
            let done = *frames > LOCKOUT && !input.pressed.is_empty();
            return (Events::default(), done);
        }

        if input.pressed.is_pressed(Button::Left) {
            self.showing_map = !self.showing_map;
        }

        let acted = if input.pressed.is_pressed(Button::Down) {
            self.world.interact()
        } else {
            None
        };
        let walked = self.move_player(input);
        raycast::cast(&mut self.world, sight);

        let notice = acted.or(walked);
        if let Some(notice) = notice {
            self.show(notice);
        }

        let events = Events {
            sound: notice.map(sound_for),
            ..Events::default()
        };
        (events, false)
    }

    /// Whether the player is out; the escape screen then takes any button.
    pub const fn has_escaped(&self) -> bool {
        self.escaped.is_some()
    }

    /// Turns and walks by the stick, scaled by the time the frame took, in strides short
    /// enough not to pass through walls.
    fn move_player(&mut self, input: &Input) -> Option<Notice> {
        let elapsed = i32::from(input.elapsed);
        // Squared, so small pushes turn slowly enough to aim.
        let stick_x = i32::from(input.stick_x);
        let curve = stick_x * stick_x.abs() / TURN_CURVE;
        let turn = curve * elapsed / TURN_DIVISOR;
        let mut forward = -i32::from(input.stick_y) * elapsed / WALK_DIVISOR;
        let turn = turn.clamp(i32::from(i16::MIN), i32::from(i16::MAX));
        let mut notice = self.world.walk(0, i16::try_from(turn).unwrap_or(0));

        while forward != 0 && notice.is_none() {
            let stride = forward.clamp(-i32::from(STRIDE), i32::from(STRIDE));
            forward -= stride;
            notice = self.world.walk(i16::try_from(stride).unwrap_or(0), 0);
        }

        notice
    }

    /// Shows `notice` for a while; escaping ends the run.
    fn show(&mut self, notice: Notice) {
        self.notice = Some(notice);
        self.notice_frames = NOTICE_FRAMES;
        if notice == Notice::Escaped {
            self.escaped = Some(0);
            self.showing_map = false;
        }
    }

    /// Draws the view or the map, then any notice over it.
    pub fn draw(&self, band: &mut Band<'_>, sight: &Sight) {
        let blink = (self.frame / 8) % 2 == 0;
        if self.showing_map {
            map::draw(band, &self.world, blink);
        } else {
            view::draw(band, &self.world, sight);
        }

        if self.escaped.is_some() {
            band.clear_rect(16, 20, WIDTH - 32, 24);
            band.text_centered("YOU ESCAPED", 23);
            band.text_centered("PRESS A BUTTON", 34);
        } else if let Some(notice) = self.notice.filter(|_| self.notice_frames > 0) {
            band.clear_rect(0, 0, WIDTH, 9);
            band.text_centered(notice.text(), 1);
        }
    }
}

/// A level being dug, one try per frame, so the screen shows progress instead of freezing.
#[derive(Default)]
pub struct Digging {
    /// Frames so far; the first only puts this screen up.
    tries: u8,
}

impl Digging {
    /// Makes one try with random numbers from `rng`. Returns the dungeon once a level works
    /// out, or the hand-made level after [`level::ATTEMPTS`] failed tries.
    pub fn update(&mut self, rng: impl FnMut() -> u16) -> Option<Dungeon> {
        self.tries = self.tries.saturating_add(1);
        if self.tries == 1 {
            return None;
        }

        let mut rng = rng;
        let level = level::attempt(&mut rng)
            .or_else(|| (self.tries > level::ATTEMPTS).then_some(level::TEST))?;
        Some(Dungeon::new(level))
    }

    /// Draws the title and a row of dots that steps along with each try.
    pub fn draw(&self, band: &mut Band<'_>) {
        band.title("DUNGEON", 8);
        band.text_centered("DIGGING", 32);

        for dot in 0..SPINNER_DOTS {
            let fill = if dot == i16::from(self.tries) % SPINNER_DOTS {
                Fill::Solid
            } else {
                Fill::Quarter
            };
            band.fill_rect(SPINNER_LEFT + dot * 8, 46, 4, 4, fill);
        }
    }
}

/// Dots in the digging screen's spinner.
const SPINNER_DOTS: i16 = 4;

/// Left edge of the spinner, so its dots are centered.
const SPINNER_LEFT: i16 = (WIDTH - (SPINNER_DOTS * 8 - 4)) / 2;

/// The sound for a notice.
const fn sound_for(notice: Notice) -> Sound {
    match notice {
        Notice::GateClosed | Notice::DoorLocked => Sound::Miss,
        Notice::LeverPulled | Notice::KeyFound => Sound::Point,
        Notice::GateOpened | Notice::DoorOpened => Sound::Select,
        Notice::Escaped => Sound::Win,
    }
}
