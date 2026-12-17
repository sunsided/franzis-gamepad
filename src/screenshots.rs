//! Renders the game's screens to PNG files, on the PC, for the README.
//!
//! Plays the [`App`] through a fixed script of inputs, with the same drawing code as the
//! firmware, and saves the screen at chosen moments. Every pixel is the one the OLED would
//! show; each is drawn as a lit dot in a [`SCALE`]-wide cell.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use handheld::display::{Band, HEIGHT, PAGES, Scene as _, WIDTH};
use handheld::pad::{Button, Buttons};
use handheld::records::Records;

use crate::app::{App, Flick, Input};

/// Image pixels per screen pixel.
const SCALE: usize = 4;

/// Color of a lit pixel: the panel's white, a little blue.
const LIT: [u8; 3] = [0xE6, 0xF2, 0xFF];

/// Color of a dark pixel, and of the gaps between pixels.
const DARK: [u8; 3] = [0x0A, 0x0C, 0x12];

/// Timer ticks per frame at 30 frames per second.
const FRAME: u16 = 520;

/// Screen width in pixels.
const COLUMNS: usize = WIDTH as usize;

/// Screen height in pixels.
const ROWS: usize = HEIGHT as usize;

/// The script: plays through every game and saves a screenshot at each stop.
pub fn render_all(directory: &Path) -> io::Result<()> {
    std::fs::create_dir_all(directory)?;
    let mut player = Player::new(directory);

    player.idle(20);
    player.save("splash")?;
    player.press(Button::Right);
    player.idle(3);
    player.save("menu")?;

    player.press(Button::Right);
    player.idle(75);
    player.save("volley")?;
    player.press(Button::Up);
    player.save("pause")?;
    player.press(Button::Down);
    player.press(Button::Right);

    player.press(Button::Down);
    player.press(Button::Right);
    player.save("digging")?;
    player.idle(40);
    player.walk(-300, 0, 12);
    player.save("dungeon")?;
    explore(&mut player);
    player.press(Button::Left);
    player.idle(3);
    player.save("dungeon-map")?;
    player.press(Button::Up);
    player.press(Button::Down);
    player.press(Button::Right);

    player.press(Button::Down);
    player.press(Button::Right);
    player.walk(200, -150, 14);
    // Sixteen frames in, the selection box is in the lit half of its blink.
    player.idle(2);
    player.save("galaxy")?;
    player.press(Button::Right);
    player.save("galaxy-system")
}

/// Wanders the dungeon for a while, so the map has something on it: looks all around,
/// walks on, and turns a varying amount whenever it stops.
fn explore(player: &mut Player<'_>) {
    for round in 0..16 {
        player.walk(0, 400, 121);
        player.walk(-400, 0, 40);
        player.walk(0, 400, 20 + 9 * (round % 5));
        player.walk(-400, 0, 40);
    }
}

/// The app with a clock and a place to save screenshots.
struct Player<'a> {
    /// The game.
    app: App,
    /// Frames played; also stands in for the timer reading the firmware stirs in.
    frame: u16,
    /// Where screenshots go.
    directory: &'a Path,
}

impl<'a> Player<'a> {
    /// Starts the app as after power-on, with some records to show.
    fn new(directory: &'a Path) -> Self {
        let records = Records {
            best_rally: 23,
            streak: 2,
            best_streak: 5,
        };

        Self {
            app: App::new(records),
            frame: 0,
            directory,
        }
    }

    /// Plays one frame with `input`, and fills in the frame time.
    fn step(&mut self, input: Input) {
        let input = Input {
            elapsed: FRAME,
            ..input
        };
        self.frame += 1;
        let _ = self.app.update(&input, self.frame.wrapping_mul(0x9E37));
    }

    /// Plays `frames` frames without input.
    fn idle(&mut self, frames: u16) {
        for _ in 0..frames {
            self.step(Input::default());
        }
    }

    /// Plays one frame with `button` newly pressed.
    fn press(&mut self, button: Button) {
        self.step(Input {
            pressed: Buttons::only(button),
            flick: Flick::None,
            ..Input::default()
        });
    }

    /// Plays `frames` frames with the stick held at `(x, y)`.
    fn walk(&mut self, y: i16, x: i16, frames: u16) {
        for _ in 0..frames {
            self.step(Input {
                stick_x: x,
                stick_y: y,
                ..Input::default()
            });
        }
    }

    /// Saves the screen as `<name>.png`.
    fn save(&self, name: &str) -> io::Result<()> {
        let pixels = screen(&self.app);
        let path = self.directory.join(format!("{name}.png"));
        write_png(&path, &pixels)?;
        println!("{}", path.display());

        Ok(())
    }
}

/// The screen as the panel would show it: one byte per pixel, row by row, 1 for lit.
fn screen(app: &App) -> Vec<u8> {
    let mut pixels = vec![0; COLUMNS * ROWS];
    for page in 0..PAGES {
        let mut band = [0; COLUMNS];
        app.draw(&mut Band::new(&mut band, page));

        for (column, bits) in band.iter().enumerate() {
            for bit in 0..8 {
                let row = usize::from(page) * 8 + bit;
                pixels[row * COLUMNS + column] = (bits >> bit) & 1;
            }
        }
    }

    pixels
}

/// Writes `pixels` (see [`screen`]) as an RGB PNG, each pixel a lit or dark dot with a
/// one-pixel gap to its neighbours.
fn write_png(path: &Path, pixels: &[u8]) -> io::Result<()> {
    let (width, height) = (COLUMNS * SCALE, ROWS * SCALE);
    let mut image = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            let in_gap = x % SCALE == SCALE - 1 || y % SCALE == SCALE - 1;
            let lit = pixels[(y / SCALE) * COLUMNS + x / SCALE] == 1;
            image.extend_from_slice(if lit && !in_gap { &LIT } else { &DARK });
        }
    }

    let size = |value: usize| u32::try_from(value).map_err(io::Error::other);
    let mut encoder = png::Encoder::new(
        BufWriter::new(File::create(path)?),
        size(width)?,
        size(height)?,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&image))
        .map_err(io::Error::other)
}
