// Probe for the handheld's I2C OLED: scan the bus, report over serial,
// then init an SSD1306 (128x64) at the first responding address and draw stripes.
#include <Wire.h>

static uint8_t oled = 0;

static void cmd(uint8_t c) {
  Wire.beginTransmission(oled);
  Wire.write(0x00);  // control byte: command
  Wire.write(c);
  Wire.endTransmission();
}

void setup() {
  Serial.begin(115200);
  Wire.begin();
  Serial.println(F("I2C scan:"));
  for (uint8_t a = 1; a < 127; a++) {
    Wire.beginTransmission(a);
    if (Wire.endTransmission() == 0) {
      Serial.print(F("  found 0x"));
      Serial.println(a, HEX);
      if (!oled && (a == 0x3C || a == 0x3D)) oled = a;
    }
  }
  if (!oled) {
    Serial.println(F("no OLED at 0x3C/0x3D"));
    return;
  }
  Serial.print(F("init SSD1306 at 0x"));
  Serial.println(oled, HEX);

  static const uint8_t init[] = {
    0xAE,        // display off
    0xD5, 0x80,  // clock divide
    0xA8, 0x3F,  // multiplex 64
    0xD3, 0x00,  // display offset 0
    0x40,        // start line 0
    0x8D, 0x14,  // charge pump on (internal VCC)
    0x20, 0x00,  // horizontal addressing
    0xA1, 0xC8,  // segment remap, COM scan descending
    0xDA, 0x12,  // COM pins for 128x64
    0x81, 0xCF,  // contrast
    0xD9, 0xF1,  // precharge
    0xDB, 0x40,  // VCOMH
    0xA4, 0xA6,  // resume RAM display, normal (not inverted)
    0x21, 0, 127, 0x22, 0, 7,  // column/page window
    0xAF,        // display on
  };
  for (uint8_t c : init) cmd(c);

  // 1024 data bytes; Wire buffer is 32, so send 16 per transaction.
  for (uint16_t i = 0; i < 1024; i += 16) {
    Wire.beginTransmission(oled);
    Wire.write(0x40);  // control byte: data
    for (uint8_t j = 0; j < 16; j++) {
      uint16_t col = (i + j) % 128;
      Wire.write((col / 8) % 2 ? 0xFF : 0x81);  // vertical bars + top/bottom row per page
    }
    Wire.endTransmission();
  }
  Serial.println(F("done"));
}

void loop() {}
