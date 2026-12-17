#!/usr/bin/env python3
"""Read or write ATmega328P flash via Optiboot (STK500v1) in small chunks.

The handheld's bootloader stops answering after a few pages per session,
so this resets the board (DTR toggle) and resumes wherever it left off.
Usage: dump_flash.py PORT OUT.bin           (read whole flash)
       dump_flash.py PORT IN.bin --write    (write image from 0x0000, verify each page)
"""
import sys
import time

import serial

FLASH = 32768
PAGE = 128
BOOTLOADER = 0x7E00  # Optiboot occupies the last 512 bytes
SYNC = b"\x30\x20"


def reset(port: serial.Serial) -> None:
    port.dtr = False
    time.sleep(0.05)
    port.dtr = True
    time.sleep(0.05)
    port.dtr = False
    port.reset_input_buffer()


def sync(port: serial.Serial) -> bool:
    for _ in range(20):
        port.write(SYNC)
        if port.read(2) == b"\x14\x10":
            port.reset_input_buffer()
            return True
        time.sleep(0.02)
    return False


def read_page(port: serial.Serial, addr: int) -> bytes | None:
    word = addr // 2
    port.write(bytes([0x55, word & 0xFF, word >> 8, 0x20]))
    if port.read(2) != b"\x14\x10":
        return None
    port.write(bytes([0x74, 0x00, PAGE, 0x46, 0x20]))
    reply = port.read(PAGE + 2)
    if len(reply) != PAGE + 2 or reply[0] != 0x14 or reply[-1] != 0x10:
        return None
    return reply[1:-1]


def write_page(port: serial.Serial, addr: int, page: bytes) -> bool:
    word = addr // 2
    port.write(bytes([0x55, word & 0xFF, word >> 8, 0x20]))
    if port.read(2) != b"\x14\x10":
        return False
    port.write(bytes([0x64, 0x00, PAGE, 0x46]) + page + b"\x20")
    return port.read(2) == b"\x14\x10" and read_page(port, addr) == page


def write(port: serial.Serial, image: bytes) -> None:
    image += b"\xff" * (-len(image) % PAGE)
    done = 0
    sessions = 0
    while done < len(image):
        reset(port)
        sessions += 1
        if sessions > 2000:
            sys.exit(f"giving up at 0x{done:04x}")
        if not sync(port):
            continue
        while done < len(image) and write_page(port, done, image[done : done + PAGE]):
            done += PAGE
        print(f"\r0x{done:04x} / 0x{len(image):04x}  sessions={sessions}", end="", flush=True)
    port.write(b"\x51\x20")  # leave bootloader, start app
    print()


def main() -> None:
    if sys.argv[3:] == ["--write"]:
        with open(sys.argv[2], "rb") as f:
            image = f.read()
        if len(image) > BOOTLOADER:
            sys.exit(f"image is {len(image)} bytes; writing past 0x{BOOTLOADER:04x} would overwrite the bootloader")
        write(serial.Serial(sys.argv[1], 115200, timeout=0.3), image)
        return
    port = serial.Serial(sys.argv[1], 115200, timeout=0.3)
    data = bytearray()
    sessions = 0
    while len(data) < FLASH:
        reset(port)
        sessions += 1
        if sessions > 2000:
            sys.exit(f"giving up at 0x{len(data):04x}")
        if not sync(port):
            continue
        while len(data) < FLASH:
            page = read_page(port, len(data))
            if page is None:
                break
            data += page
        print(f"\r0x{len(data):04x} / 0x{FLASH:04x}  sessions={sessions}", end="", flush=True)
    port.write(b"\x51\x20")  # leave bootloader
    print()
    with open(sys.argv[2], "wb") as f:
        f.write(data)


if __name__ == "__main__":
    main()
