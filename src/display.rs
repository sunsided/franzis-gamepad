//! The 128×64 SSD1306 OLED, drawn in eight horizontal bands without a frame buffer.
//!
//! A full frame buffer would take 1 KiB of the 2 KiB RAM. Instead [`Display::render`] asks the
//! [`Scene`] to draw eight times, once per 8-pixel page, into a single 128-byte band, and sends
//! each band as soon as it is drawn. Scenes use global screen coordinates; the [`Band`] drops
//! whatever falls outside it, and [`Band::touches`] lets them skip work for other pages.
//!
//! ```mermaid
//! flowchart LR
//!     r[render] --> c[clear band]
//!     c --> d["scene.draw(band for page p)"]
//!     d --> f[flush band to page p]
//!     f -- "p < 7" --> c
//! ```

use core::convert::Infallible;

#[cfg(target_arch = "avr")]
use ssd1306_ng::{ADDRESS, I2cInterface, PageBuffer, Size, Ssd1306};

use crate::font::{GLYPH_WIDTH, glyph};

/// Screen width in pixels.
pub const WIDTH: i16 = 128;

/// Screen height in pixels.
pub const HEIGHT: i16 = 64;

/// Horizontal advance of one character of the UI font in pixels (5 + 1 spacing).
pub const CHAR_WIDTH: i16 = 6;

/// Height of one character of the UI font in pixels.
pub const CHAR_HEIGHT: i16 = 7;

/// Number of 8-pixel pages on the panel.
pub const PAGES: u8 = 8;

/// Something that can draw itself, one band at a time.
pub trait Scene {
    /// Draws the parts of the scene that fall into `band`.
    fn draw(&self, band: &mut Band<'_>);
}

/// Fill pattern for areas: how the monochrome panel shows "colors".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// Every pixel on.
    Solid,
    /// Checkerboard: half the pixels on.
    Half,
    /// One pixel in four on.
    Quarter,
    /// Nothing drawn.
    Empty,
}

impl Fill {
    /// Whether this pattern lights the pixel at `(x, y)`.
    #[must_use]
    pub const fn lights(self, x: i16, y: i16) -> bool {
        match self {
            Self::Solid => true,
            Self::Half => (x ^ y) & 1 == 0,
            Self::Quarter => x & 1 == 0 && y & 1 == 0,
            Self::Empty => false,
        }
    }
}

/// The OLED and the one band all drawing goes through.
#[cfg(target_arch = "avr")]
pub struct Display {
    /// The driver, on the board's I²C bus.
    driver: Ssd1306<I2cInterface<arduino_hal::I2c>>,
    /// One page of pixels, reused for each band.
    band: PageBuffer,
}

#[cfg(target_arch = "avr")]
impl Display {
    /// Initializes the panel on `i2c` (address `0x3C`) and clears it.
    ///
    /// Display errors are dropped here and in [`render`](Self::render): the screen is
    /// output-only, and a flaky display must not stop the game.
    #[must_use]
    pub fn new(i2c: arduino_hal::I2c) -> Self {
        let mut driver = Ssd1306::new(i2c, ADDRESS, Size::Display128x64);
        let _ = driver.init();
        let _ = driver.clear();

        Self {
            driver,
            band: PageBuffer::new(),
        }
    }

    /// Draws `scene` to the panel, band by band. Takes about 30 ms, mostly I²C transfer.
    pub fn render(&mut self, scene: &impl Scene) {
        for page in 0..PAGES {
            self.band.clear(false);
            scene.draw(&mut Band::new(self.band.data_mut(), page));
            let _ = self.driver.flush(&self.band, 0, page);
        }
    }
}

/// One 8-pixel-tall page of the screen, addressed in global screen coordinates.
pub struct Band<'a> {
    /// One byte per column; bit 0 is the top row of the band.
    pixels: &'a mut [u8],
    /// Screen row of the band's top edge: a multiple of 8.
    top: i16,
}

impl<'a> Band<'a> {
    /// A band over `pixels` (one byte per column, bit 0 on top) for page `page`, 0 to 7.
    pub fn new(pixels: &'a mut [u8], page: u8) -> Self {
        Self {
            pixels,
            top: i16::from(page) * 8,
        }
    }

    /// Whether any of the rows `y .. y + height` falls into this band.
    #[must_use]
    pub fn touches(&self, y: i16, height: i16) -> bool {
        y < self.top + 8 && y + height > self.top
    }

    /// Turns on the pixel at `(x, y)` if it lies in this band.
    pub fn set(&mut self, x: i16, y: i16) {
        let row = y - self.top;
        if !(0..8).contains(&row) {
            return;
        }

        let Ok(column) = usize::try_from(x) else {
            return;
        };
        if let Some(byte) = self.pixels.get_mut(column) {
            *byte |= 1 << row;
        }
    }

    /// Fills the rectangle at `(x, y)` of `width` × `height` with `fill`.
    pub fn fill_rect(&mut self, x: i16, y: i16, width: i16, height: i16, fill: Fill) {
        if !self.touches(y, height) {
            return;
        }

        let rows = y.max(self.top)..(y + height).min(self.top + 8);
        for column in x.max(0)..(x + width).min(WIDTH) {
            for row in rows.clone() {
                if fill.lights(column, row) {
                    self.set(column, row);
                }
            }
        }
    }

    /// Turns off every pixel in the rectangle at `(x, y)` of `width` × `height`.
    pub fn clear_rect(&mut self, x: i16, y: i16, width: i16, height: i16) {
        if !self.touches(y, height) {
            return;
        }

        let first = y.max(self.top) - self.top;
        let last = (y + height).min(self.top + 8) - self.top;
        let mask = !((0xFF_u8 << first) & (0xFF_u8 >> (8 - last)));
        for column in x.max(0)..(x + width).min(WIDTH) {
            if let Some(byte) = usize::try_from(column)
                .ok()
                .and_then(|c| self.pixels.get_mut(c))
            {
                *byte &= mask;
            }
        }
    }

    /// Draws a sprite with its top-left corner at `(x, y)`.
    ///
    /// Each entry of `rows` is one pixel row; bit 0 is the leftmost pixel.
    pub fn sprite(&mut self, x: i16, y: i16, rows: &[u16]) {
        let height = i16::try_from(rows.len()).unwrap_or(i16::MAX);
        if !self.touches(y, height) {
            return;
        }

        for (dy, bits) in (0..).zip(rows) {
            for dx in 0..16 {
                if bits & (1 << dx) != 0 {
                    self.set(x + dx, y + dy);
                }
            }
        }
    }

    /// Writes `text` (ASCII, as `str` or bytes) in the UI font with its top-left corner at
    /// `(x, y)`.
    pub fn text(&mut self, text: &(impl AsRef<[u8]> + ?Sized), x: i16, y: i16) {
        self.write(text.as_ref(), x, y, 1);
    }

    /// Writes `text` centered horizontally, with its top edge at `y`.
    pub fn text_centered(&mut self, text: &(impl AsRef<[u8]> + ?Sized), y: i16) {
        let text = text.as_ref();
        self.write(text, centered(text, 1), y, 1);
    }

    /// Writes `text` at twice the font size, centered horizontally, with its top edge at `y`.
    pub fn title(&mut self, text: &(impl AsRef<[u8]> + ?Sized), y: i16) {
        let text = text.as_ref();
        self.write(text, centered(text, 2), y, 2);
    }

    /// Writes `text` at `scale` times the font size with its top-left corner at `(x, y)`.
    fn write(&mut self, text: &[u8], x: i16, y: i16, scale: i16) {
        if !self.touches(y, CHAR_HEIGHT * scale) {
            return;
        }

        let mut left = x;
        for &byte in text {
            self.glyph(&glyph(byte), left, y, scale);
            left += CHAR_WIDTH * scale;
        }
    }

    /// Draws one glyph's columns at `(x, y)`, each pixel as a `scale` × `scale` block.
    fn glyph(&mut self, columns: &[u8; GLYPH_WIDTH], x: i16, y: i16, scale: i16) {
        for (column, bits) in (0..).zip(columns) {
            for row in 0..8 {
                if bits & (1 << row) != 0 {
                    let (px, py) = (x + column * scale, y + row * scale);
                    self.fill_rect(px, py, scale, scale, Fill::Solid);
                }
            }
        }
    }
}

/// Left edge that centers `text` drawn at `scale` times the font size.
fn centered(text: &[u8], scale: i16) -> i16 {
    let chars = i16::try_from(text.len()).unwrap_or(0);
    (WIDTH - chars * CHAR_WIDTH * scale) / 2
}

/// A short line of text built on the stack with `ufmt`, for numbers on screen.
///
/// Holds up to 21 bytes, one screen line of the UI font; anything longer is cut off.
#[derive(Default)]
pub struct Line {
    /// The text bytes; only the first `len` are used. Always ASCII.
    bytes: [u8; 21],
    /// Number of bytes used.
    len: usize,
}

impl Line {
    /// The text written so far, as ASCII bytes. Not a `str`: UTF-8 validation would pull a
    /// 256-byte table into RAM.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }
}

impl Line {
    /// Appends ASCII `bytes`, as far as they fit.
    pub fn push_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let Some(slot) = self.bytes.get_mut(self.len) else {
                break;
            };
            *slot = byte;
            self.len += 1;
        }
    }

    /// Number of bytes written so far.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing was written yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl ufmt::uWrite for Line {
    type Error = Infallible;

    /// Appends the ASCII characters of `text` that still fit; other characters become `?`.
    fn write_str(&mut self, text: &str) -> Result<(), Infallible> {
        for byte in text.bytes() {
            let Some(slot) = self.bytes.get_mut(self.len) else {
                break;
            };
            *slot = if byte.is_ascii() { byte } else { b'?' };
            self.len += 1;
        }

        Ok(())
    }
}
