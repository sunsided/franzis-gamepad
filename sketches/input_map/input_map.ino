// Input mapping demo: shows joystick ADC values and every free pin that reads LOW,
// beeps on each new press, and logs changes over serial (115200).
#include <U8x8lib.h>

// Text-only driver: no frame buffer, so almost no RAM.
U8X8_SSD1306_128X64_NONAME_HW_I2C oled;

const uint8_t BUZZER = 6;
const uint16_t BEEP_HZ = 2700;  // piezo resonance

// Free digital pins except D0/D1 (serial), D6 (buzzer), A0/A1 (joystick), A4/A5 (I2C),
// and the D9/D10/A2/A3 breakout headers.
const uint8_t PINS[] = {2, 3, 4, 5, 7, 8, 11, 12, 13};
const char *const NAMES[] = {"D2", "D3", "D4", "D5", "D7", "D8", "D11", "D12", "D13"};
const uint8_t N = sizeof(PINS);

uint16_t lastState = 0xFFFF;
int lastX = -100, lastY = -100;

void setup() {
  Serial.begin(115200);
  for (uint8_t i = 0; i < N; i++) pinMode(PINS[i], INPUT_PULLUP);
  oled.begin();
  oled.setFont(u8x8_font_chroma48medium8_r);
  oled.drawString(0, 0, "INPUT MAP");
  oled.drawString(0, 3, "LOW = inverted");  // pin grid below, rows 4..6
  Serial.println(F("input_map ready"));
}

void drawPins(uint16_t state) {
  // 4 labels per row (4 chars each), rows 4..7.
  for (uint8_t i = 0; i < N; i++) {
    bool low = !(state & (1 << i));
    oled.setInverseFont(low);
    char label[5] = "    ";
    memcpy(label, NAMES[i], strlen(NAMES[i]));
    oled.drawString((i % 4) * 4, 4 + i / 4, label);
  }
  oled.setInverseFont(0);
}

void loop() {
  uint16_t state = 0;
  for (uint8_t i = 0; i < N; i++) state |= (uint16_t)digitalRead(PINS[i]) << i;

  if (state != lastState) {
    for (uint8_t i = 0; i < N; i++) {
      uint16_t bit = 1 << i;
      if ((state ^ lastState) & bit) {
        bool low = !(state & bit);
        Serial.print(NAMES[i]);
        Serial.println(low ? F(" LOW") : F(" HIGH"));
        if (low) tone(BUZZER, BEEP_HZ, 25);
      }
    }
    drawPins(state);
    lastState = state;
  }

  int x = analogRead(A0), y = analogRead(A1);
  if (abs(x - lastX) > 12 || abs(y - lastY) > 12) {  // ignore ADC jitter (~±10 at rest)
    char line[17];
    snprintf(line, sizeof line, "X%4d  Y%4d   ", x, y);
    oled.drawString(0, 1, line);
    Serial.print(F("A0=")); Serial.print(x);
    Serial.print(F(" A1=")); Serial.println(y);
    lastX = x;
    lastY = y;
  }
  delay(10);  // crude debounce
}
