# franzis-gamepad

Firmware experiments for the FRANZIS
["Spiele programmieren mit KI"](https://www.franzis.de/bausaetze/elektronik-und-elektrotechnik/spiele-programmieren-mit-ki-maker-kit)
handheld: an ATmega328P board with an OLED, a + pad, an analog stick and a piezo buzzer.

As hardware goes, it is obsolete on arrival. The ATmega328P is the chip of the 2010 Arduino
Uno, and Microchip lists it as
["Not Recommended for new designs"](https://www.microchip.com/en-us/product/ATmega328P);
its 32 KB of flash and 2 KB of RAM at 16 MHz are a tight fit by 2026's standards (the three
games here fill all but a few bytes of the flash). The display is black and white, and the
joystick click doesn't work, at least not on my unit. Still, it is an easy way to get a
gamepad-sized platform with buttons, a stick, a screen and a beeper to toy around with.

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

## Games

The default firmware boots to a splash screen and a menu with three games. Pad up/down or the
stick pick one; pad right starts it (the joystick click does not work on this board). Pad up
pauses either game: the in-game menu offers RESUME and QUIT TO MENU. Pad up/down or the stick
choose, pad right confirms, pad left resumes; the stick never confirms.

<p>
  <img src="docs/splash.png" width="384" alt="Splash screen: GAME ON, PLAYER 1 READY">
  <img src="docs/menu.png" width="384" alt="Game menu with Volley, Dungeon and Galaxy">
</p>

The screenshots are rendered on the PC by the firmware's own drawing code
(`task screenshots`), pixel for pixel what the OLED shows.

### Volley

Pong against the computer with a spinning beach ball.

<p>
  <img src="docs/volley.png" width="384" alt="A Volley rally">
  <img src="docs/pause.png" width="384" alt="The in-game menu over a paused match">
</p>

- **Move your hand** (right side) with the joystick up and down; the further you push, the
  faster it moves.
- **Continue** after a match with any pad button. A quit match does not count toward the
  records.
- **Sound** stays between 1.0 and 1.6 kHz, away from the piezo's loud resonance at ~2.7 kHz.
- First to 7 wins. Hitting the ball near the end of your hand sends it off at a steeper angle;
  every return speeds it up a little.
- **Records** (longest rally, win streak and best streak) are kept in the chip's EEPROM and
  survive power-off. A record block is only rewritten when a value changes.

### Dungeon

A first-person walk through a maze, after the Dungeon game in
[retroui](https://github.com/sunsided/retroui): pull the lever to open the gate,
find the key behind it, unlock the door and take the stairs out.

<p>
  <img src="docs/dungeon.png" width="384" alt="A corridor of the dungeon in first person">
  <img src="docs/dungeon-map.png" width="384" alt="The map of the walls seen so far">
</p>

- **Walk** with the stick up and down, **turn** with it left and right.
- **Act** with pad down on what is in front of you: pull the lever, open the gate or the door,
  pick up the key lying nearby.
- **Map** with pad left: shows every wall you have seen; lever and stairs blink.
- Every run is a new maze, generated on the chip with the allocation-free `fixed` module of
  [amaze](https://github.com/sunsided/amaze) (8 × 6 cells). `amaze` is a path dependency on
  its unmerged `no-std` branch at `../../amaze`.

### Galaxy

A chart of procedurally generated star systems to browse: eight galaxies of 128 systems,
all unfolding from three 16-bit seed words, nothing stored. The idea comes from
[elite-galaxies](https://github.com/sunsided/elite-galaxies), a rebuild of Elite's
generator; this one has its own seeds, twist, syllables and phrases.

<p>
  <img src="docs/galaxy.png" width="384" alt="The galaxy chart with a system selected">
  <img src="docs/galaxy-system.png" width="384" alt="A system page with facts and description">
</p>

- **Move the cursor** with the stick; the nearest system is selected.
- **Pad right** opens the system's page: economy, government, tech level, population and a
  description. **Pad left** goes back to the chart.
- **Pad down** jumps to the next galaxy; after the eighth it comes back to the first.
- The word lists and the font live in flash (`avr-progmem`): on this chip, ordinary constant
  data is copied into the 2 KiB of RAM at start-up.

## Building

Needs:

- `rustup`; the pinned nightly from `rust-toolchain.toml` installs itself on first build.
- `avr-gcc` as the linker. The Taskfile uses the one from the Arduino AVR core:
  `arduino-cli core install arduino:avr`.
- [Task](https://taskfile.dev) and Python 3 with `pyserial`.
- `amaze` checked out at `../../amaze`, on its `no-std` branch, for the Dungeon's level
  generator. It is not published with that module yet; `Cargo.toml` uses a path dependency,
  so a fresh clone of this repository alone does not build.

```sh
task build    # release build: target/avr-none/release/{handheld,input-map}.elf
task lint     # rustfmt check + pedantic clippy
task doc      # docs, private items included
task screenshots  # render the screens to docs/*.png on the PC
```

## Flashing

`avrdude`, `arduino-cli upload` and `ravedude` fail on this board: the bootloader stops
answering after two or three 128-byte pages per session. `tools/dump_flash.py` works around
it: it resets the board via DTR, resumes where it left off, and verifies every written page
by reading it back.

```sh
task flash                       # build, convert to .bin, write the game over /dev/ttyUSB0
task flash FIRMWARE=input-map    # the input diagnostic instead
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
| `src/lib.rs` + modules | Board support: pad, joystick, buzzer (Timer0 tones), clock (Timer1), banded display with a 5×7 font, EEPROM records; the display goes through [ssd1306-ng](https://github.com/sunsided/ssd1306) |
| `src/main.rs`, `src/app/` | Game firmware: splash, menu, Volley, Dungeon (fixed-point raycaster), Galaxy |
| `src/bin/input_map.rs` | Input-mapping diagnostic |
| `sketches/oled_probe` | I2C scan and SSD1306 test pattern |
| `sketches/input_map` | Arduino version of the input-mapping demo |
| `tools/dump_flash.py` | Chunked flash reader/writer for the bootloader |
| `src/screenshots.rs`, `docs/` | PC build of the game binary that renders the screens; the rendered PNGs |
