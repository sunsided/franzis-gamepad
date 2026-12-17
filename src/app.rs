//! The game firmware's logic, free of hardware: scenes, input, and the events they raise.
//!
//! [`App::update`] runs once per frame with the latest [`Input`] and returns [`Events`] for
//! the hardware loop to carry out (sounds, saving records). The app draws itself as a
//! [`Scene`].
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Splash
//!     Splash --> Menu: timeout or button
//!     Menu --> Volley: pad right
//!     Menu --> Digging: pad right
//!     Digging --> Dungeon: a level worked out
//!     Volley --> Paused: pad up
//!     Dungeon --> Paused: pad up
//!     Paused --> Volley: resume
//!     Paused --> Dungeon: resume
//!     Paused --> Menu: quit
//!     Volley --> GameOver: a side reaches 7
//!     Dungeon --> Menu: escaped, then button
//!     Menu --> Galaxy: pad right
//!     Galaxy --> Paused: pad up
//!     Paused --> Galaxy: resume
//!     GameOver --> Menu: button
//! ```

mod dungeon;
mod galaxy;
mod game_over;
mod menu;
mod pause;
mod splash;
mod volley;

use handheld::display::{Band, Scene};
use handheld::pad::{Button, Buttons};
use handheld::records::Records;

use self::dungeon::{BLIND, Digging, Dungeon, Sight};
use self::galaxy::Galaxy;
use self::game_over::GameOver;
use self::menu::{Game, Menu};
use self::pause::{Choice, Pause};
use self::splash::Splash;
use self::volley::{Outcome, Volley};

/// One frame's worth of player input.
#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Pad buttons pressed since the previous frame.
    pub pressed: Buttons,
    /// Horizontal stick deflection from its rest position, dead zone removed; positive is
    /// right. Roughly −400 to +450.
    pub stick_x: i16,
    /// Vertical stick deflection from its rest position, dead zone removed; positive is down.
    /// Roughly −480 to +490.
    pub stick_y: i16,
    /// Timer ticks since the previous frame started (15 625 per second), for motion that
    /// keeps its speed however long frames take.
    pub elapsed: u16,
    /// A stick flick this frame, for menu navigation: fires once per push past the threshold.
    pub flick: Flick,
}

/// A deliberate push of the stick up or down, reported once until it returns toward center.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Flick {
    /// No new flick this frame.
    #[default]
    None,
    /// Pushed up.
    Up,
    /// Pushed down.
    Down,
}

/// Sounds the app asks for; the hardware loop maps them to melodies.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// Start-up jingle on the splash screen.
    Jingle,
    /// A menu choice was made.
    Select,
    /// The ball hit a hand.
    Hit,
    /// The ball bounced off the top or bottom wall.
    Wall,
    /// The player scored.
    Point,
    /// The computer scored.
    Miss,
    /// The player won the match.
    Win,
    /// The computer won the match.
    Lose,
}

/// What the hardware loop should do after a frame.
#[derive(Default)]
#[cfg_attr(
    not(target_arch = "avr"),
    expect(dead_code, reason = "only the firmware plays sounds and saves records")
)]
pub struct Events {
    /// A sound to start, replacing any playing one.
    pub sound: Option<Sound>,
    /// Whether [`App::records`] changed and should be written to EEPROM.
    pub save: bool,
    /// Name of a scene just entered, for the serial log.
    pub entered: Option<&'static str>,
}

/// The current screen and its state.
enum Screen {
    /// Title and jingle.
    Splash(Splash),
    /// Game selection.
    Menu(Menu),
    /// A game in progress, with the in-game menu open over it while `pause` is set.
    Playing {
        /// The game.
        play: Play,
        /// The in-game menu, while open; the game is frozen meanwhile.
        pause: Option<Pause>,
    },
    /// A Dungeon level being generated.
    Digging(Digging),
    /// Result of the last match.
    GameOver(GameOver),
}

/// A game in progress.
enum Play {
    /// A Volley match.
    Volley(Volley),
    /// A Dungeon run.
    Dungeon(Dungeon),
    /// Browsing the galaxy chart.
    Galaxy(Galaxy),
}

impl Play {
    /// Whether pad up opens the in-game menu; not on the escape screen, which takes any
    /// button back to the menu.
    const fn can_pause(&self) -> bool {
        match self {
            Self::Volley(_) | Self::Galaxy(_) => true,
            Self::Dungeon(dungeon) => !dungeon.has_escaped(),
        }
    }
}

/// The whole game: current screen, records, and the random source.
pub struct App {
    /// What is on screen.
    screen: Screen,
    /// The player's records, as loaded from EEPROM and updated after each match.
    records: Records,
    /// Random numbers for serves.
    rng: Rng,
    /// What the dungeon's rays hit, for drawing; here so moving screens around stays cheap.
    sight: Sight,
}

impl App {
    /// Starts on the splash screen with the stored `records`.
    pub fn new(records: Records) -> Self {
        Self {
            screen: Screen::Splash(Splash::default()),
            records,
            rng: Rng::new(0xACE1),
            sight: BLIND,
        }
    }

    /// The player's records.
    #[cfg_attr(
        not(target_arch = "avr"),
        expect(dead_code, reason = "only the firmware saves records")
    )]
    pub fn records(&self) -> Records {
        self.records
    }

    /// Advances one frame. `entropy` should differ from frame to frame (a timer reading).
    // Out of line, like `draw`: their temporaries then take turns on the stack instead of
    // all sitting in the frame loop at once.
    #[inline(never)]
    pub fn update(&mut self, input: &Input, entropy: u16) -> Events {
        self.rng.stir(entropy);

        match &mut self.screen {
            Screen::Splash(splash) => {
                let mut events = splash.update(input);
                if splash.is_done(input) {
                    events.entered = Some("menu");
                    self.screen = Screen::Menu(Menu::new(Game::Volley));
                }

                events
            }
            Screen::Menu(menu) => match menu.update(input) {
                Some(game) => self.start(game),
                None => Events::default(),
            },
            Screen::Playing {
                pause: Some(menu), ..
            } => match menu.update(input) {
                Choice::Stay => Events::default(),
                Choice::Resume => self.resume(),
                Choice::Quit => self.quit(),
            },
            Screen::Playing { play, pause }
                if input.pressed.is_pressed(Button::Up) && play.can_pause() =>
            {
                *pause = Some(Pause::default());
                Events {
                    sound: Some(Sound::Select),
                    entered: Some("pause"),
                    ..Events::default()
                }
            }
            Screen::Playing {
                play: Play::Volley(game),
                ..
            } => match game.update(input, &mut self.rng) {
                (_, Some(outcome)) => self.finish_match(outcome),
                (events, None) => events,
            },
            Screen::Playing {
                play: Play::Dungeon(dungeon),
                ..
            } => match dungeon.update(input, &mut self.sight) {
                (_, true) => self.quit(),
                (events, false) => events,
            },
            Screen::Playing {
                play: Play::Galaxy(galaxy),
                ..
            } => galaxy.update(input),
            Screen::Digging(_) => self.dig(),
            Screen::GameOver(game_over) => {
                if !game_over.update(input) {
                    return Events::default();
                }

                self.screen = Screen::Menu(Menu::new(Game::Volley));
                Events {
                    entered: Some("menu"),
                    ..Events::default()
                }
            }
        }
    }

    /// Starts `game` from the menu.
    // Kept out of line: a new screen is built on the stack, and inlined into the frame loop
    // it would hold that space for good.
    #[inline(never)]
    fn start(&mut self, game: Game) -> Events {
        let (play, name) = match game {
            Game::Volley => (Play::Volley(Volley::new(&mut self.rng)), "volley"),
            Game::Galaxy => (Play::Galaxy(Galaxy::new()), "galaxy"),
            Game::Dungeon => {
                self.screen = Screen::Digging(Digging::default());
                return Events {
                    sound: Some(Sound::Select),
                    entered: Some("digging"),
                    ..Events::default()
                };
            }
        };
        self.screen = Screen::Playing { play, pause: None };

        Events {
            sound: Some(Sound::Select),
            entered: Some(name),
            ..Events::default()
        }
    }

    /// One try at a Dungeon level; enters the dungeon once it is there.
    // Kept out of line, like `start`.
    #[inline(never)]
    fn dig(&mut self) -> Events {
        let Screen::Digging(digging) = &mut self.screen else {
            return Events::default();
        };
        let Some(dungeon) = digging.update(|| self.rng.next()) else {
            return Events::default();
        };
        self.screen = Screen::Playing {
            play: Play::Dungeon(dungeon),
            pause: None,
        };

        Events {
            entered: Some("dungeon"),
            ..Events::default()
        }
    }

    /// Closes the in-game menu and continues the game.
    // Kept out of line: a new screen is built on the stack, and inlined into the frame loop
    // it would hold that space for good.
    #[inline(never)]
    fn resume(&mut self) -> Events {
        if let Screen::Playing { pause, .. } = &mut self.screen {
            *pause = None;
        }

        Events {
            sound: Some(Sound::Select),
            entered: Some("resume"),
            ..Events::default()
        }
    }

    /// Leaves the game for the menu, with the cursor on it. A quit Volley match does not
    /// count: records stay untouched.
    // Kept out of line: a new screen is built on the stack, and inlined into the frame loop
    // it would hold that space for good.
    #[inline(never)]
    fn quit(&mut self) -> Events {
        let game = match &self.screen {
            Screen::Playing {
                play: Play::Dungeon(_),
                ..
            } => Game::Dungeon,
            Screen::Playing {
                play: Play::Galaxy(_),
                ..
            } => Game::Galaxy,
            _ => Game::Volley,
        };
        self.screen = Screen::Menu(Menu::new(game));

        Events {
            sound: Some(Sound::Select),
            entered: Some("menu"),
            ..Events::default()
        }
    }

    /// Records a finished match and shows its result.
    // Kept out of line: a new screen is built on the stack, and inlined into the frame loop
    // it would hold that space for good.
    #[inline(never)]
    fn finish_match(&mut self, outcome: Outcome) -> Events {
        let broken = self
            .records
            .finish_match(outcome.won, outcome.longest_rally);
        self.screen = Screen::GameOver(GameOver::new(outcome, broken));

        Events {
            sound: Some(if outcome.won { Sound::Win } else { Sound::Lose }),
            save: true,
            entered: Some("game over"),
        }
    }
}

impl Scene for App {
    #[inline(never)]
    fn draw(&self, band: &mut Band<'_>) {
        match &self.screen {
            Screen::Splash(splash) => splash.draw(band),
            Screen::Digging(digging) => digging.draw(band),
            Screen::Menu(menu) => menu.draw(band, &self.records),
            Screen::Playing { play, pause } => {
                match play {
                    Play::Volley(game) => game.draw(band),
                    Play::Dungeon(dungeon) => dungeon.draw(band, &self.sight),
                    Play::Galaxy(galaxy) => galaxy.draw(band),
                }

                if let Some(menu) = pause {
                    menu.draw(band);
                }
            }
            Screen::GameOver(game_over) => game_over.draw(band, &self.records),
        }
    }
}

const _: () = assert!(
    size_of::<App>() < 400,
    "the app lives on the stack next to about 1.3 KiB of static data"
);

/// A 16-bit xorshift generator, stirred with timer readings so matches differ.
pub struct Rng {
    /// Current state; never zero.
    state: u16,
}

impl Rng {
    /// Starts from `seed`; zero is replaced, since xorshift would stay at zero forever.
    const fn new(seed: u16) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    /// Mixes `entropy` into the state.
    fn stir(&mut self, entropy: u16) {
        let mixed = self.state ^ entropy.rotate_left(7);
        self.state = if mixed == 0 { 1 } else { mixed };
    }

    /// The next pseudo-random number.
    pub fn next(&mut self) -> u16 {
        let mut x = self.state;
        x ^= x << 7;
        x ^= x >> 9;
        x ^= x << 8;
        self.state = x;
        x
    }

    /// A pseudo-random number in `0..bound`; `bound` must not be zero.
    pub fn below(&mut self, bound: u16) -> u16 {
        self.next() % bound.max(1)
    }
}
