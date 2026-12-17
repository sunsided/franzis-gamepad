//! Galaxy: a chart of procedurally generated star systems to browse, eight galaxies of 128.
//!
//! The stick moves a cursor over the chart, which picks the nearest system. Pad right opens
//! the system's page (economy, government, tech level, population and a description), pad
//! left goes back, pad down jumps to the next galaxy.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Chart
//!     Chart --> Page: pad right
//!     Page --> Chart: pad left
//!     Chart --> Chart: pad down, next galaxy
//! ```

mod system;
mod words;

use handheld::display::{Band, CHAR_WIDTH, Fill, Line, WIDTH};
use handheld::pad::Button;
use ufmt::uwrite;

use self::system::{CHART_HEIGHT, GALAXIES, System, each_system, system};
use self::words::word;
use super::{Events, Input, Sound};

/// Screen row of the chart's top edge.
const CHART_TOP: i16 = 2;

/// Screen row of the status line under the chart; below every system and the cursor.
const STATUS: i16 = 57;

/// Cursor units per pixel.
const SUBPIXELS: i16 = 8;

/// Divides stick deflection times elapsed ticks into cursor movement: about 60 pixels per
/// second at full deflection.
const CURSOR_DIVISOR: i32 = 14_000;

/// The galaxy browser's state.
pub struct Galaxy {
    /// Current galaxy, 0-based.
    number: u8,
    /// Index of the system nearest the cursor.
    selected: u8,
    /// Cursor position in [`SUBPIXELS`], relative to the chart's top-left corner.
    cursor: (i16, i16),
    /// Whether the selected system's page is shown instead of the chart.
    showing_page: bool,
    /// Frame counter for blinking; wraps.
    frame: u8,
}

impl Galaxy {
    /// Starts on the chart of the first galaxy, cursor in the middle.
    pub fn new() -> Self {
        let mut galaxy = Self {
            number: 0,
            selected: 0,
            cursor: (64 * SUBPIXELS, i16::from(CHART_HEIGHT) / 2 * SUBPIXELS),
            showing_page: false,
            frame: 0,
        };
        galaxy.select_nearest();

        galaxy
    }

    /// Advances one frame.
    // Out of line, like the drawing functions: inlined, they are copied into every caller
    // and the firmware outgrows the flash.
    #[inline(never)]
    pub fn update(&mut self, input: &Input) -> Events {
        self.frame = self.frame.wrapping_add(1);

        if self.showing_page {
            if input.pressed.is_pressed(Button::Left) {
                self.showing_page = false;
                return sound(Sound::Select);
            }
            return Events::default();
        }

        if input.pressed.is_pressed(Button::Right) {
            self.showing_page = true;
            return sound(Sound::Select);
        }

        if input.pressed.is_pressed(Button::Down) {
            self.number = (self.number + 1) % GALAXIES;
            self.select_nearest();
            return sound(Sound::Point);
        }

        self.move_cursor(input);
        Events::default()
    }

    /// Moves the cursor by the stick, scaled by frame time, and picks the nearest system.
    fn move_cursor(&mut self, input: &Input) {
        let elapsed = i32::from(input.elapsed);
        let step = |stick: i16| {
            let step = i32::from(stick) * elapsed / CURSOR_DIVISOR;
            i16::try_from(step).unwrap_or(0)
        };
        let (x, y) = self.cursor;
        self.cursor = (
            (x + step(input.stick_x)).clamp(0, 127 * SUBPIXELS),
            (y + step(input.stick_y)).clamp(0, (i16::from(CHART_HEIGHT) - 1) * SUBPIXELS),
        );

        if input.stick_x != 0 || input.stick_y != 0 {
            self.select_nearest();
        }
    }

    /// Selects the system nearest the cursor.
    #[inline(never)]
    fn select_nearest(&mut self) {
        let (cx, cy) = (self.cursor.0 / SUBPIXELS, self.cursor.1 / SUBPIXELS);
        // Taxicab distance: 16-bit only, and close enough to pick a star.
        let distance = |system: System| {
            (i16::from(system.x()) - cx).abs() + (i16::from(system.y()) - cy).abs()
        };

        let mut nearest = (i16::MAX, 0);
        each_system(self.number, &mut |index, system| {
            let distance = distance(system);
            if distance < nearest.0 {
                nearest = (distance, index);
            }
        });
        self.selected = nearest.1;
    }

    /// Draws the chart or the selected system's page.
    #[inline(never)]
    pub fn draw(&self, band: &mut Band<'_>) {
        let selected = system(self.number, self.selected);
        if self.showing_page {
            draw_page(band, selected);
        } else {
            self.draw_chart(band, selected);
        }
    }

    /// Draws every system as a dot, the selection, the cursor and a status line.
    fn draw_chart(&self, band: &mut Band<'_>, selected: System) {
        each_system(self.number, &mut |_, system| {
            band.set(i16::from(system.x()), CHART_TOP + i16::from(system.y()));
        });

        let (sx, sy) = (i16::from(selected.x()), CHART_TOP + i16::from(selected.y()));
        if (self.frame / 8) % 2 == 0 {
            band.fill_rect(sx - 2, sy - 2, 5, 5, Fill::Solid);
            band.clear_rect(sx - 1, sy - 1, 3, 3);
            band.set(sx, sy);
        }

        let (cx, cy) = (
            self.cursor.0 / SUBPIXELS,
            CHART_TOP + self.cursor.1 / SUBPIXELS,
        );
        band.set(cx - 2, cy);
        band.set(cx + 2, cy);

        let mut status = Line::default();
        status.push_bytes(&[b'G', b'1' + self.number, b' ']);
        selected.write_name(&mut status);
        band.text(status.as_bytes(), 0, STATUS);
        band.text(b"INFO >", WIDTH - 6 * CHAR_WIDTH, STATUS);
    }
}

/// Draws a system's page: name, facts and a three-line description.
#[inline(never)]
fn draw_page(band: &mut Band<'_>, system: System) {
    let mut name = Line::default();
    system.write_name(&mut name);
    band.title(name.as_bytes(), 1);

    band.text("ECONOMY", 0, 17);
    band.text(system.economy_name().as_bytes(), 8 * CHAR_WIDTH, 17);
    band.text("RULED BY", 0, 25);
    band.text(system.government_name().as_bytes(), 9 * CHAR_WIDTH, 25);

    let mut line = Line::default();
    let population = system.population();
    let _ = uwrite!(
        line,
        "TECH {}  POP {}.{} BN",
        system.tech(),
        population / 10,
        population % 10
    );
    band.text(line.as_bytes(), 0, 33);

    // NAME IS <repute> FOR / ITS <look> <landmark> / AND ITS <speciality>.
    let [repute, look, landmark, speciality] = system.description();
    let mut line = name;
    line.push_bytes(b" IS ");
    push_word(&mut line, repute);
    line.push_bytes(b" FOR");
    band.text(line.as_bytes(), 0, 41);

    let mut line = Line::default();
    line.push_bytes(b"ITS ");
    push_word(&mut line, look);
    line.push_bytes(b" ");
    push_word(&mut line, landmark);
    band.text(line.as_bytes(), 0, 49);

    let mut line = Line::default();
    line.push_bytes(b"AND ITS ");
    push_word(&mut line, speciality);
    line.push_bytes(b".");
    band.text(line.as_bytes(), 0, 57);
}

/// Appends word number `index` to `line`.
#[inline(never)]
fn push_word(line: &mut Line, index: u8) {
    line.push_bytes(word(index).as_bytes());
}

/// Events with just `sound`.
fn sound(sound: Sound) -> Events {
    Events {
        sound: Some(sound),
        ..Events::default()
    }
}
