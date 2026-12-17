//! High scores kept in the `ATmega328P`'s EEPROM, which holds its contents without power.
//!
//! Layout at EEPROM offset 0 (7 bytes):
//!
//! | Offset | Content                       |
//! |--------|-------------------------------|
//! | 0      | magic `0xB5`                  |
//! | 1      | layout version `1`            |
//! | 2–3    | longest rally, little-endian  |
//! | 4      | current win streak            |
//! | 5      | best win streak               |
//! | 6      | CRC-8 (poly `0x31`) of 0–5    |
//!
//! A fresh chip reads all `0xFF`, which fails the magic check and yields [`Records::default`].
//! [`Records::save`] only writes bytes that differ, so EEPROM wear is negligible.

#[cfg(target_arch = "avr")]
use arduino_hal::Eeprom;

/// Marks a valid record block.
const MAGIC: u8 = 0xB5;

/// Version of the layout described in the module docs.
const VERSION: u8 = 1;

/// Size of the stored block in bytes.
const LEN: usize = 7;

/// EEPROM offset of the block.
#[cfg(target_arch = "avr")]
const OFFSET: u16 = 0;

/// The player's records against the computer.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Records {
    /// Most consecutive paddle hits, both sides counted, in one rally.
    pub best_rally: u16,
    /// Matches won in a row, up to now.
    pub streak: u8,
    /// Longest win streak ever.
    pub best_streak: u8,
}

impl Records {
    /// Reads the records, falling back to defaults if the block is missing or corrupt.
    #[cfg(target_arch = "avr")]
    #[must_use]
    pub fn load(eeprom: &Eeprom) -> Self {
        let mut bytes = [0; LEN];
        if eeprom.read(OFFSET, &mut bytes).is_err() {
            return Self::default();
        }

        Self::decode(&bytes)
    }

    /// Writes the records, touching only the bytes that changed.
    #[cfg(target_arch = "avr")]
    pub fn save(&self, eeprom: &mut Eeprom) {
        for (offset, byte) in (OFFSET..).zip(self.encode()) {
            if eeprom.read_byte(offset) != byte {
                eeprom.write_byte(offset, byte);
            }
        }
    }

    /// Accounts for a finished match with its `longest_rally`; returns whether a record fell.
    pub fn finish_match(&mut self, won: bool, longest_rally: u16) -> bool {
        let mut broken = false;
        if longest_rally > self.best_rally {
            self.best_rally = longest_rally;
            broken = true;
        }

        self.streak = if won {
            self.streak.saturating_add(1)
        } else {
            0
        };
        if self.streak > self.best_streak {
            self.best_streak = self.streak;
            broken = true;
        }

        broken
    }

    /// The stored form of these records.
    const fn encode(&self) -> [u8; LEN] {
        let [rally_low, rally_high] = self.best_rally.to_le_bytes();
        let mut bytes = [
            MAGIC,
            VERSION,
            rally_low,
            rally_high,
            self.streak,
            self.best_streak,
            0,
        ];
        bytes[LEN - 1] = crc8(&bytes, LEN - 1);
        bytes
    }

    /// Records from their stored form; defaults unless magic, version and CRC all match.
    const fn decode(bytes: &[u8; LEN]) -> Self {
        let valid =
            bytes[0] == MAGIC && bytes[1] == VERSION && bytes[LEN - 1] == crc8(bytes, LEN - 1);
        if !valid {
            return Self {
                best_rally: 0,
                streak: 0,
                best_streak: 0,
            };
        }

        Self {
            best_rally: u16::from_le_bytes([bytes[2], bytes[3]]),
            streak: bytes[4],
            best_streak: bytes[5],
        }
    }
}

/// CRC-8 with polynomial `0x31`, initial value `0xFF`, over the first `len` bytes.
const fn crc8(bytes: &[u8], len: usize) -> u8 {
    let mut crc: u8 = 0xFF;
    let mut index = 0;
    while index < len {
        crc ^= bytes[index];
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x31
            } else {
                crc << 1
            };
            bit += 1;
        }

        index += 1;
    }

    crc
}

const _: () = {
    let records = Records {
        best_rally: 513,
        streak: 2,
        best_streak: 9,
    };
    let decoded = Records::decode(&records.encode());
    assert!(
        decoded.best_rally == 513 && decoded.streak == 2 && decoded.best_streak == 9,
        "records survive an encode/decode round trip"
    );

    let fresh = Records::decode(&[0xFF; LEN]);
    assert!(
        fresh.best_rally == 0 && fresh.streak == 0 && fresh.best_streak == 0,
        "erased EEPROM reads as default records"
    );

    let mut corrupt = records.encode();
    corrupt[2] ^= 1;
    assert!(
        Records::decode(&corrupt).best_rally == 0,
        "a flipped bit fails the CRC"
    );
};
