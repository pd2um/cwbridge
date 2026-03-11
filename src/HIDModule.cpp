#include "HIDModule.h"

#include <string.h>

namespace {
struct MorseDecodeEntry {
    const char* code;
    char value;
};

const MorseDecodeEntry MORSE_DECODE_TABLE[] = {
    {".-", 'a'},   {"-...", 'b'}, {"-.-.", 'c'}, {"-..", 'd'},  {".", 'e'},
    {"..-.", 'f'}, {"--.", 'g'},  {"....", 'h'}, {"..", 'i'},   {".---", 'j'},
    {"-.-", 'k'},  {".-..", 'l'}, {"--", 'm'},   {"-.", 'n'},   {"---", 'o'},
    {".--.", 'p'}, {"--.-", 'q'}, {".-.", 'r'},  {"...", 's'},  {"-", 't'},
    {"..-", 'u'},  {"...-", 'v'}, {".--", 'w'},  {"-..-", 'x'}, {"-.--", 'y'},
    {"--..", 'z'},
    {"-----", '0'}, {".----", '1'}, {"..---", '2'}, {"...--", '3'}, {"....-", '4'},
    {".....", '5'}, {"-....", '6'}, {"--...", '7'}, {"---..", '8'}, {"----.", '9'},
    {".-.-.-", '.'}, {"--..--", ','}, {"..--..", '?'}, {"-..-.", '/'},
    {"-....-", '-'}, {"-.-.--", '!'}, {"-.--.", '('}, {"-.--.-", ')'},
    {".-..-.", '"'}, {".----.", '\''}, {"---...", ':'}, {"-.-.-.", ';'},
    {"-...-", '='}, {".-.-.", '+'}, {"..--.-", '_'}, {".--.-.", '@'}
};

char decodeMorseSequence(const char* sequence) {
    for (size_t i = 0; i < sizeof(MORSE_DECODE_TABLE) / sizeof(MORSE_DECODE_TABLE[0]); i++) {
        if (strcmp(MORSE_DECODE_TABLE[i].code, sequence) == 0) {
            return MORSE_DECODE_TABLE[i].value;
        }
    }
    return '?';
}
}

HIDModule::HIDModule() 
    : _leftKeyPressed(false),
      _rightKeyPressed(false),
      _lastEventTime(0),
      _pressStartTime(0),
      _lastElementTime(0),
      _elementSent(false),
      _trackingLeft(true),
      _adaptedDit(0),
            _debug(false),
            _morseBuffer{0},
            _morseLength(0),
            _wordSpaceSent(false),
            _morsePressActive(false) {
}

bool HIDModule::begin(CWBridgeConfig* config) {
    _config = config;
    
    // Initialize USB HID based on emulation mode
    if (_config->emulationMode == EMULATION_KEYBOARD ||
        _config->emulationMode == EMULATION_MORSE_TEXT ||
        _config->emulationMode == EMULATION_MORSE_DECODE) {
        Keyboard.begin();
    } else if (_config->emulationMode == EMULATION_MOUSE) {
        Mouse.begin();
    }
    _pressStartTime  = 0;
    _lastElementTime = 0;
    _elementSent     = false;
    _trackingLeft    = true;
    _adaptedDit      = 0;
    _debug           = false;
    _morseLength     = 0;
    _morseBuffer[0]  = '\0';
    _wordSpaceSent   = false;
    _morsePressActive = false;
    
    _enabled = true;
    return true;
}

void HIDModule::update() {
    if (!_enabled) return;

    if (_config->emulationMode == EMULATION_MORSE_DECODE && _elementSent && !_morsePressActive) {
        unsigned long gap = millis() - _lastElementTime;
        unsigned long refDit = currentMorseRefDit();

        if (_morseLength > 0 && gap > refDit * 3UL) {
            flushMorseDecodeBuffer();
        }
        if (_morseLength == 0 && !_wordSpaceSent && gap > refDit * 7UL) {
            emitDecodedSpace();
        }
    }
}

void HIDModule::handleEvent(KeyEvent event) {
    if (!_enabled) return;
    
    _lastEventTime = millis();
    
    // Route to appropriate handler based on emulation mode
    switch (_config->emulationMode) {
        case EMULATION_KEYBOARD:
            handleKeyboardEvent(event);
            break;
            
        case EMULATION_MOUSE:
            handleMouseEvent(event);
            break;
            
        case EMULATION_MORSE_TEXT:
            handleMorseTextEvent(event);
            break;

        case EMULATION_MORSE_DECODE:
            handleMorseDecodeEvent(event);
            break;

        case EMULATION_GAMEPAD:
            // Future implementation
            break;
    }
}

unsigned long HIDModule::currentMorseRefDit() const {
    unsigned long cfgDit = ditDurationMs(_config->wpm);
    bool iambicMode = (_config->keyMode != MODE_STRAIGHT_KEY);
    return (!iambicMode && _config->morseAdaptive && _adaptedDit > 0) ? _adaptedDit : cfgDit;
}

// Output ITU dot-dash notation via keyboard HID.
//
// Straight key mode:
//   Dit/dah boundary:   2× reference dit (optionally adaptive)
//
// Iambic / Ultimatic / Bug mode:
//   The IambicKeyer already handles all timing.  Left paddle = dit, right = dah.
//   The keyer inserts exactly 1 dit of inter-element gap between elements, which
//   is < 3× dit, so it never triggers a letter space.  Longer operator pauses
//   (both paddles released) are measured by the gap between the last RELEASE and
//   the next PRESS, giving the letter / word separators below.
//
// Gap thresholds (ITU standard):
//   ≤ 3× dit  → inter-element (no separator)
//   > 3× dit  → letter space (' ')
//   > 7× dit  → word space (' / ')
void HIDModule::handleMorseTextEvent(KeyEvent event) {
    unsigned long now    = millis();
    bool iambicMode = (_config->keyMode != MODE_STRAIGHT_KEY);
    unsigned long refDit = currentMorseRefDit();

    bool isLeft    = (event == EVENT_LEFT_PRESS  || event == EVENT_LEFT_RELEASE);
    bool isPress   = (event == EVENT_LEFT_PRESS  || event == EVENT_RIGHT_PRESS);
    bool isRelease = (event == EVENT_LEFT_RELEASE || event == EVENT_RIGHT_RELEASE);

    if (isPress) {
        // Classify the gap since the last element ended.
        if (_elementSent) {
            unsigned long gap = now - _lastElementTime;
            if (gap > refDit * 7UL) {
                // ITU word gap (7 dits)
                Keyboard.press(' ');   Keyboard.release(' ');
                Keyboard.press('/');   Keyboard.release('/');
                Keyboard.press(' ');   Keyboard.release(' ');
                if (_debug) {
                    Serial.print(F("[morse] word gap ("));
                    Serial.print(gap);
                    Serial.print(F("ms, ref="));
                    Serial.print(refDit);
                    Serial.println(F("ms) -> ' / '"));
                }
            } else if (gap > refDit * 3UL) {
                // ITU letter gap (3 dits)
                Keyboard.press(' ');   Keyboard.release(' ');
                if (_debug) {
                    Serial.print(F("[morse] letter gap ("));
                    Serial.print(gap);
                    Serial.print(F("ms, ref="));
                    Serial.print(refDit);
                    Serial.println(F("ms) -> ' '"));
                }
            }
            // gap <= 3x dit: inter-element — no separator
        }
        if (isLeft) { _pressStartTime = now; _trackingLeft = true; }
        else        { _pressStartTime = now; _trackingLeft = false; }
    }

    if (isRelease) {
        // Only process a release that matches the paddle we started tracking.
        if (isLeft != _trackingLeft) return;

        char c;
        if (iambicMode) {
            // Keyer mode: paddle identity determines element type.
            c = isLeft ? '.' : '-';
        } else {
            // Straight key: press duration determines dit vs dah.
            unsigned long dur = now - _pressStartTime;
            c = (dur < refDit * 2UL) ? '.' : '-';
            // Update rolling dit estimate for adaptive timing.
            if (c == '.' && _config->morseAdaptive) {
                _adaptedDit = (_adaptedDit == 0) ? dur : (_adaptedDit * 7 + dur) / 8;
            }
            if (_debug) {
                Serial.print(F("[morse] dur="));
                Serial.print(dur);
                Serial.print(F("ms"));
            }
        }

        Keyboard.press(c);   Keyboard.release(c);
        _lastElementTime = now;
        _elementSent     = true;

        if (_debug) {
            Serial.print(F("[morse] -> "));
            Serial.print(c);
            Serial.print(F("  ref="));  Serial.print(refDit);
            Serial.println(F("ms"));
        }
    }
}

void HIDModule::flushMorseDecodeBuffer() {
    if (_morseLength == 0) return;

    _morseBuffer[_morseLength] = '\0';
    char decoded = decodeMorseSequence(_morseBuffer);
    Keyboard.press(decoded);
    Keyboard.release(decoded);

    if (_debug) {
        Serial.print(F("[decode] "));
        Serial.print(_morseBuffer);
        Serial.print(F(" -> "));
        Serial.println(decoded);
    }

    _morseLength = 0;
    _morseBuffer[0] = '\0';
}

void HIDModule::emitDecodedSpace() {
    Keyboard.press(' ');
    Keyboard.release(' ');
    _wordSpaceSent = true;

    if (_debug) {
        Serial.println(F("[decode] word gap -> <space>"));
    }
}

void HIDModule::handleMorseDecodeEvent(KeyEvent event) {
    unsigned long now = millis();
    bool iambicMode = (_config->keyMode != MODE_STRAIGHT_KEY);
    unsigned long refDit = currentMorseRefDit();

    bool isLeft    = (event == EVENT_LEFT_PRESS  || event == EVENT_LEFT_RELEASE);
    bool isPress   = (event == EVENT_LEFT_PRESS  || event == EVENT_RIGHT_PRESS);
    bool isRelease = (event == EVENT_LEFT_RELEASE || event == EVENT_RIGHT_RELEASE);

    if (isPress) {
        if (_elementSent) {
            unsigned long gap = now - _lastElementTime;
            if (_morseLength > 0 && gap > refDit * 3UL) {
                flushMorseDecodeBuffer();
            }
            if (_morseLength == 0 && !_wordSpaceSent && gap > refDit * 7UL) {
                emitDecodedSpace();
            }
        }

        _morsePressActive = true;
        _pressStartTime = now;
        _trackingLeft = isLeft;
    }

    if (isRelease) {
        if (isLeft != _trackingLeft) return;

        char symbol;
        if (iambicMode) {
            symbol = isLeft ? '.' : '-';
        } else {
            unsigned long dur = now - _pressStartTime;
            symbol = (dur < refDit * 2UL) ? '.' : '-';
            if (symbol == '.' && _config->morseAdaptive) {
                _adaptedDit = (_adaptedDit == 0) ? dur : (_adaptedDit * 7 + dur) / 8;
            }
            if (_debug) {
                Serial.print(F("[decode] dur="));
                Serial.print(dur);
                Serial.print(F("ms -> "));
                Serial.println(symbol);
            }
        }

        if (_morseLength < sizeof(_morseBuffer) - 1) {
            _morseBuffer[_morseLength++] = symbol;
            _morseBuffer[_morseLength] = '\0';
        } else {
            _morseLength = 0;
            _morseBuffer[0] = '\0';
            Keyboard.press('?');
            Keyboard.release('?');
        }

        _lastElementTime = now;
        _elementSent = true;
        _wordSpaceSent = false;
        _morsePressActive = false;
    }
}

void HIDModule::onConfigUpdate(CWBridgeConfig* config) {
    // Release any pressed keys before changing configuration
    if (_leftKeyPressed) {
        releaseKey(_config->leftPaddleKey);
        _leftKeyPressed = false;
    }
    if (_rightKeyPressed) {
        releaseKey(_config->rightPaddleKey);
        _rightKeyPressed = false;
    }
    
    _config = config;
    _pressStartTime = 0;
    _lastElementTime = 0;
    _elementSent = false;
    _trackingLeft = true;
    _adaptedDit = 0;
    _morseLength = 0;
    _morseBuffer[0] = '\0';
    _wordSpaceSent = false;
    _morsePressActive = false;
    
    // Reinitialize if emulation mode changed
    // Note: In a full implementation, you'd need to track the previous mode
    // and only reinitialize if it actually changed
}

void HIDModule::handleKeyboardEvent(KeyEvent event) {
    switch (event) {
        case EVENT_LEFT_PRESS:
            if (!_leftKeyPressed) {
                pressKey(_config->leftPaddleKey);
                _leftKeyPressed = true;
            }
            break;
            
        case EVENT_LEFT_RELEASE:
            if (_leftKeyPressed) {
                releaseKey(_config->leftPaddleKey);
                _leftKeyPressed = false;
            }
            break;
            
        case EVENT_RIGHT_PRESS:
            if (!_rightKeyPressed) {
                pressKey(_config->rightPaddleKey);
                _rightKeyPressed = true;
            }
            break;
            
        case EVENT_RIGHT_RELEASE:
            if (_rightKeyPressed) {
                releaseKey(_config->rightPaddleKey);
                _rightKeyPressed = false;
            }
            break;
            
        case EVENT_BOTH_PRESS:
            // Press both keys
            if (!_leftKeyPressed) {
                pressKey(_config->leftPaddleKey);
                _leftKeyPressed = true;
            }
            if (!_rightKeyPressed) {
                pressKey(_config->rightPaddleKey);
                _rightKeyPressed = true;
            }
            break;
            
        case EVENT_BOTH_RELEASE:
            // Release both keys
            if (_leftKeyPressed) {
                releaseKey(_config->leftPaddleKey);
                _leftKeyPressed = false;
            }
            if (_rightKeyPressed) {
                releaseKey(_config->rightPaddleKey);
                _rightKeyPressed = false;
            }
            break;
            
        default:
            break;
    }
}

void HIDModule::handleMouseEvent(KeyEvent event) {
    // Map left paddle to left mouse button (1)
    // Map right paddle to right mouse button (2)
    
    switch (event) {
        case EVENT_LEFT_PRESS:
            pressMouseButton(MOUSE_LEFT);
            break;
            
        case EVENT_LEFT_RELEASE:
            releaseMouseButton(MOUSE_LEFT);
            break;
            
        case EVENT_RIGHT_PRESS:
            pressMouseButton(MOUSE_RIGHT);
            break;
            
        case EVENT_RIGHT_RELEASE:
            releaseMouseButton(MOUSE_RIGHT);
            break;
            
        case EVENT_BOTH_PRESS:
            pressMouseButton(MOUSE_LEFT);
            pressMouseButton(MOUSE_RIGHT);
            break;
            
        case EVENT_BOTH_RELEASE:
            releaseMouseButton(MOUSE_LEFT);
            releaseMouseButton(MOUSE_RIGHT);
            break;
            
        default:
            break;
    }
}

void HIDModule::pressKey(char key) {
    // Apply modifier keys if configured
    // Modifier keys are stored as a bitmap:
    // Bit 0: Ctrl
    // Bit 1: Shift
    // Bit 2: Alt
    // Bit 3: GUI (Windows/Command key)
    
    if (_config->modifierKeys & 0x01) Keyboard.press(KEY_LEFT_CTRL);
    if (_config->modifierKeys & 0x02) Keyboard.press(KEY_LEFT_SHIFT);
    if (_config->modifierKeys & 0x04) Keyboard.press(KEY_LEFT_ALT);
    if (_config->modifierKeys & 0x08) Keyboard.press(KEY_LEFT_GUI);
    
    Keyboard.press(key);
}

void HIDModule::releaseKey(char key) {
    Keyboard.release(key);
    
    // Release modifier keys
    if (_config->modifierKeys & 0x01) Keyboard.release(KEY_LEFT_CTRL);
    if (_config->modifierKeys & 0x02) Keyboard.release(KEY_LEFT_SHIFT);
    if (_config->modifierKeys & 0x04) Keyboard.release(KEY_LEFT_ALT);
    if (_config->modifierKeys & 0x08) Keyboard.release(KEY_LEFT_GUI);
}

void HIDModule::pressMouseButton(uint8_t button) {
    Mouse.press(button);
}

void HIDModule::releaseMouseButton(uint8_t button) {
    Mouse.release(button);
}
