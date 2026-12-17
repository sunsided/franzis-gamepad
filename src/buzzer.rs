//! The piezo buzzer on D6, driven in hardware by Timer0 so sound never blocks.
//!
//! D6 is Timer0's OC0A output. In CTC mode the timer toggles OC0A on every compare match,
//! producing a square wave with no CPU involvement. A small sequencer steps through a
//! [`Melody`]; [`Buzzer::update`] advances it on the [`Clock`].

use arduino_hal::hal::port::PD6;
use arduino_hal::pac::TC0;
use arduino_hal::port::{Pin, mode};

use crate::clock::{Clock, Instant, ms_to_ticks};

/// Timer0 compare-match rate with the 64 prescaler: 16 MHz / 64.
const TIMER_HZ: u32 = 250_000;

/// One step of a melody: a pitch held for a duration, or a rest.
#[derive(Clone, Copy)]
pub struct Note {
    /// Timer0 compare value for the pitch; `0` means silence for this step.
    compare: u8,
    /// Duration in clock ticks.
    ticks: u16,
}

impl Note {
    /// A tone of roughly `hz` (about 490 Hz to 10 kHz) lasting `ms` milliseconds.
    ///
    /// The output toggles on each compare match, so the tone is `TIMER_HZ / (2 × (1 + compare))`.
    /// Pitches outside the range clamp to its ends. The piezo is loudest near 2.7 kHz.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "compare is clamped to 1..=255 first; TryFrom is not usable in const fn"
    )]
    pub const fn tone(hz: u16, ms: u16) -> Self {
        let divider = if hz == 0 {
            u32::MAX
        } else {
            TIMER_HZ / 2 / hz as u32
        };
        let compare = if divider > 256 {
            255
        } else if divider < 2 {
            1
        } else {
            divider - 1
        };

        Self {
            compare: compare as u8,
            ticks: ms_to_ticks(ms),
        }
    }

    /// Silence lasting `ms` milliseconds.
    #[must_use]
    pub const fn rest(ms: u16) -> Self {
        Self {
            compare: 0,
            ticks: ms_to_ticks(ms),
        }
    }
}

/// A sequence of notes played back to back.
pub type Melody = &'static [Note];

/// The default short click-like beep: about 2.7 kHz for 25 ms.
pub const BEEP: Melody = &[Note::tone(2700, 25)];

/// The piezo buzzer and its melody sequencer.
pub struct Buzzer {
    /// Timer0, owned exclusively for tone generation.
    timer: TC0,
    /// D6; must stay an output for OC0A to drive it. Idles LOW.
    pin: Pin<mode::Output, PD6>,
    /// The melody being played; empty while silent.
    melody: Melody,
    /// Index of the current note in `melody`.
    step: usize,
    /// When the current note started.
    started: Instant,
}

impl Buzzer {
    /// Sets Timer0 to CTC mode, stopped and disconnected from D6.
    #[must_use]
    pub fn new(timer: TC0, mut pin: Pin<mode::Output, PD6>) -> Self {
        pin.set_low();
        timer
            .tccr0a()
            .write(|w| w.wgm0().ctc().com0a().disconnected());
        timer.tccr0b().write(|w| w.cs0().no_clock());

        Self {
            timer,
            pin,
            melody: &[],
            step: 0,
            started: Instant::default(),
        }
    }

    /// Plays the default [`BEEP`]; see [`play`](Self::play).
    pub fn beep(&mut self, clock: &Clock) {
        self.play(BEEP, clock);
    }

    /// Starts `melody` and returns immediately, replacing whatever was playing.
    pub fn play(&mut self, melody: Melody, clock: &Clock) {
        self.melody = melody;
        self.step = 0;
        self.start_step(clock.now());
    }

    /// Advances the melody when the current note has played long enough.
    ///
    /// Call at least every few milliseconds; a late call only lengthens the current note.
    pub fn update(&mut self, clock: &Clock) {
        let Some(note) = self.melody.get(self.step) else {
            return;
        };

        let now = clock.now();
        if now.ticks_since(self.started) >= note.ticks {
            self.step = self.step.saturating_add(1);
            self.start_step(now);
        }
    }

    /// Sounds the note at `step`, or silences the buzzer at the end of the melody.
    fn start_step(&mut self, now: Instant) {
        self.started = now;
        match self.melody.get(self.step) {
            Some(note) if note.compare != 0 => self.sound(note.compare),
            Some(_) => self.silence(),
            None => {
                self.silence();
                self.melody = &[];
            }
        }
    }

    /// Connects OC0A and runs Timer0 at the pitch given by `compare`.
    fn sound(&mut self, compare: u8) {
        self.timer.ocr0a().write(|w| w.set(compare));
        self.timer.tcnt0().reset();
        self.timer.tccr0a().modify(|_, w| w.com0a().match_toggle());
        self.timer.tccr0b().write(|w| w.cs0().prescale_64());
    }

    /// Stops the timer, hands D6 back to the port register, and drives it LOW.
    fn silence(&mut self) {
        self.timer.tccr0b().write(|w| w.cs0().no_clock());
        self.timer.tccr0a().modify(|_, w| w.com0a().disconnected());
        self.pin.set_low();
    }
}

const _: () = {
    assert!(
        Note::tone(2717, 1).compare == 45,
        "2.7 kHz matches the old fixed beep"
    );
    assert!(Note::tone(100, 1).compare == 255, "low pitches clamp");
    assert!(Note::tone(60_000, 1).compare == 1, "high pitches clamp");
};
