//! Every word the galaxy uses, kept in flash: on AVR, ordinary constant data is copied into
//! the 2 KiB of RAM at start-up, and the RAM is spoken for.
//!
//! The words sit in one byte string, separated by `|`, in groups of eight; [`word`] finds
//! one by scanning, which is cheap next to drawing.

use avr_progmem::progmem;

/// All words, in the groups named by the `*_BASE` constants.
const TEXT: &[u8] = b"\
FAMOUS|FEARED|ADORED|MOCKED|NOTED|PRIZED|SHUNNED|ENVIED|\
SINGING|GLASS|DRIFTING|ACID|CRYSTAL|SLOW|BURNING|HOLLOW|\
DUNES|FORESTS|MOONS|SEAS|CAVES|STORMS|SPIRES|CANYONS|\
SPICED EELS|GIANT SNAILS|TALL TALES|BITTER TEA|LOUD BAZAARS|LAZY GUARDS|ODD ROBOTS|WILD FEASTS|\
MINING|FARMING|FORGE|TRADE|SHIPYARD|RESEARCH|RESORT|FRONTIER|\
COUNCIL|GUILDS|TRIBES|EMPIRE|TEMPLE|MACHINES|PIRATES|NOBODY|\
KA|RO|VE|LI|TU|ZE|MA|SO|NI|XA|QU|EL|OR|AN|US|IR|\
TH|EN|OB|YA|DI|FE|GO|HA|JU|PI|SE|WI|CA|BE|ON|LA";

/// First word of the group saying how the world is thought of.
pub const REPUTE: u8 = 0;

/// First word of the group of adjectives for the landmarks.
pub const LOOK: u8 = 8;

/// First word of the group of landmarks.
pub const LANDMARK: u8 = 16;

/// First word of the group of local specialities.
pub const SPECIALITY: u8 = 24;

/// First word of the group of economies.
pub const ECONOMY: u8 = 32;

/// First word of the group of governments.
pub const GOVERNMENT: u8 = 40;

/// First of the 32 syllables that names are made of.
pub const SYLLABLE: u8 = 48;

/// Length of [`TEXT`].
const LENGTH: usize = TEXT.len();

progmem! {
    /// [`TEXT`], in flash.
    static progmem WORDS: [u8; LENGTH] = copied(TEXT);
}

/// The longest word, in bytes: a speciality must fit "AND ITS ", itself and "." on one line.
pub const LONGEST: usize = 12;

/// A word loaded from flash.
pub struct Word {
    /// The bytes; only the first `len` are used.
    bytes: [u8; LONGEST],
    /// Number of bytes used.
    len: usize,
}

impl Word {
    /// The word's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }
}

/// Loads word number `index`; empty past the end.
pub fn word(index: u8) -> Word {
    let mut word = Word {
        bytes: [0; LONGEST],
        len: 0,
    };
    let mut separators = 0;
    for byte in &WORDS {
        if byte == b'|' {
            separators += 1;
            if separators > index {
                break;
            }
        } else if separators == index
            && let Some(slot) = word.bytes.get_mut(word.len)
        {
            *slot = byte;
            word.len += 1;
        }
    }

    word
}

/// `text` as an array, for the `progmem!` static.
const fn copied<const N: usize>(text: &[u8]) -> [u8; N] {
    let mut array = [0; N];
    let mut index = 0;
    while index < N {
        array[index] = text[index];
        index += 1;
    }

    array
}

/// Counts the `|`-separated words in `text`, and checks none is longer than [`LONGEST`].
const fn count_words(text: &[u8]) -> u8 {
    let (mut count, mut length, mut index) = (1, 0, 0);
    while index < text.len() {
        if text[index] == b'|' {
            count += 1;
            length = 0;
        } else {
            length += 1;
            assert!(length <= LONGEST, "a word is longer than LONGEST");
        }
        index += 1;
    }

    count
}

const _: () = assert!(
    count_words(TEXT) == SYLLABLE + 32,
    "eight words per group, then 32 syllables"
);
