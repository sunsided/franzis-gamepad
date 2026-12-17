# franzis-gamepad

Firmware experiments for the FRANZIS "Spiele Programmieren mit KI" handheld: an
ATmega328P board with an OLED, a + pad, an analog stick and a piezo buzzer.

## Board

| Part | Details |
|---|---|
| MCU | ATmega328P @ 16 MHz (Arduino Uno compatible) |
| USB-serial | CH340 (`1a86:7523`), shows up as `/dev/ttyUSB0`; TX/RX LEDs on the serial lines |
| Bootloader | Optiboot 4.4 at `0x7E00`, 115200 baud |

## Pinout

| Function | Pin | Notes |
|---|---|---|
| Pad up (SW3) | D4 | Internal pull-up, LOW while pressed |
| Pad down (SW1) | D2 | Internal pull-up, LOW while pressed |
| Pad left (SW2) | D3 | Internal pull-up, LOW while pressed |
| Pad right (SW4) | D5 | Internal pull-up, LOW while pressed |
| Joystick X | A0 | left ≈ 91–105, center ≈ 540, right ≈ 1005–1016 |
| Joystick Y | A1 | Inverted: up ≈ 33, center ≈ 510, down ≈ 1003–1010 |
| Joystick click (SW6) | — | Clicks mechanically but reaches no pin; treated as broken |
| Buzzer | D6 | Piezo, loudest at about 2.7 kHz |
| OLED | A4 (SDA), A5 (SCL) | SSD1306 128×64, I2C address `0x3C` |
| Breakout headers | D9, D10, A2, A3 | Unused by the board |
| Serial | D0 (RX), D1 (TX) | USB via the CH340 |

The joystick values are raw 10-bit ADC readings. They jitter by about ±15 at rest, so use a
dead zone. A6 and A7 are not connected and float.

The kit's documentation puts the joystick click on D3, shared with pad left. On the board
this was measured on, the click never pulls D3 (or any other pin) LOW.

## Building

Needs:

- `rustup`; the pinned nightly from `rust-toolchain.toml` installs itself on first build.
- `avr-gcc` as the linker. The Taskfile uses the one from the Arduino AVR core:
  `arduino-cli core install arduino:avr`.
- [Task](https://taskfile.dev) and Python 3 with `pyserial`.

```sh
task build    # release build: target/avr-none/release/input-map.elf
task lint     # rustfmt check + pedantic clippy
task doc      # docs, private items included
```

## Flashing

`avrdude`, `arduino-cli upload` and `ravedude` fail on this board: the bootloader stops
answering after two or three 128-byte pages per session. `tools/dump_flash.py` works around
it: it resets the board via DTR, resumes where it left off, and verifies every written page
by reading it back.

```sh
task flash                       # build, convert to .bin, write over /dev/ttyUSB0
task flash PORT=/dev/ttyUSB1     # other port
task monitor                     # serial log at 115200 baud (resets the board)
```

The script also works on its own, with raw binary images starting at `0x0000`:

```sh
python3 tools/dump_flash.py /dev/ttyUSB0 flash.bin           # read all 32 KiB
python3 tools/dump_flash.py /dev/ttyUSB0 app.bin --write     # write and verify
```

`--write` refuses images larger than `0x7E00` bytes: the last 512 bytes of flash hold the
bootloader, and overwriting it can brick the board until it is reflashed with an ISP
programmer. To write back a full 32 KiB dump, trim it to the application first.

### Arduino sketches

The sketches in `sketches/` compile with `arduino-cli` for `arduino:avr:uno`, then flash the
same way:

```sh
arduino-cli compile -b arduino:avr:uno --output-dir build sketches/input_map
avr-objcopy -I ihex -O binary build/input_map.ino.hex build/app.bin
python3 tools/dump_flash.py /dev/ttyUSB0 build/app.bin --write
```

`input_map` needs the U8g2 library (`arduino-cli lib install U8g2`).

## Contents

| Path | What |
|---|---|
| `src/` | Rust input-mapping demo (`avr-hal`, `ssd1306` in terminal mode) |
| `sketches/oled_probe` | I2C scan and SSD1306 test pattern |
| `sketches/input_map` | Arduino version of the input-mapping demo |
| `tools/dump_flash.py` | Chunked flash reader/writer for the bootloader |
