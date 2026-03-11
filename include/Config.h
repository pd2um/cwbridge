#ifndef CONFIG_H
#define CONFIG_H

#include <Arduino.h>

// Default pin assignments (can be changed at runtime via config)
// Note: avoid D6/D7 (TX/RX) — those pins drive the TX/RX LEDs on the XIAO SAMD21
#define DEFAULT_PIN_LEFT_PADDLE  1
#define DEFAULT_PIN_RIGHT_PADDLE 2
// PIN_LED is already defined by the board variant as LED_BUILTIN

// Valid pins on Seeeduino XIAO SAMD21: 0-10
#define MIN_PIN 0
#define MAX_PIN 10

// Key modes
enum KeyMode {
    MODE_STRAIGHT_KEY = 0,
    MODE_IAMBIC_A = 1,
    MODE_IAMBIC_B = 2,
    MODE_ULTIMATIC = 3,
    MODE_BUG = 4
};

// Emulation modes
enum EmulationMode {
    EMULATION_KEYBOARD   = 0,
    EMULATION_MOUSE      = 1,
    EMULATION_GAMEPAD    = 2,
    EMULATION_MORSE_TEXT = 3,  // ITU dot-dash notation: outputs . - ' ' and ' / ' as keystrokes
    EMULATION_MORSE_DECODE = 4 // Decodes Morse and outputs translated text characters and spaces
};

// Configuration structure
struct CWBridgeConfig {
    // Pin assignments
    uint8_t pinLeftPaddle;        // GPIO pin for left paddle / straight key
    uint8_t pinRightPaddle;       // GPIO pin for right paddle

    // Key Configuration
    uint8_t keyMode;              // Straight, Iambic A/B, Ultimatic, Bug
    bool leftPaddleReversed;      // Swap paddle functions
    
    // Timing (in milliseconds)
    uint8_t wpm;                  // 5-60 WPM
    uint8_t ditDahRatio;          // Default 3 (1:3)
    uint8_t charSpacing;          // Default 3 dits
    uint8_t wordSpacing;          // Default 7 dits
    uint8_t debounceMs;           // Debounce time
    
    // Emulation
    uint8_t emulationMode;        // 0=Keyboard, 1=Mouse, 2=Gamepad
    char leftPaddleKey;           // Key code for left paddle (dit)
    char rightPaddleKey;          // Key code for right paddle (dah)
    uint8_t modifierKeys;         // Ctrl, Alt, Shift flags (bitmap)
    
    // Audio
    bool sidetoneEnabled;
    uint16_t sidetoneFrequency;   // 500-900 Hz (clamped by AudioModule)
    uint8_t sidetoneVolume;       // 0-100%
    
    // LED
    bool ledEnabled;
    uint8_t ledBrightness;        // 0-255
    
    // Advanced
    bool autoLetterSpace;         // Automatic character spacing
    bool tuneMode;                // Hold for continuous tone
    
    // Module enable flags
    bool audioModuleEnabled;
    bool ledModuleEnabled;
    bool serialModuleEnabled;

    // Morse text options
    bool morseAdaptive;           // Auto-adapt dit timing from measured keypresses
};

// Default configuration
const CWBridgeConfig DEFAULT_CONFIG = {
    .pinLeftPaddle  = DEFAULT_PIN_LEFT_PADDLE,
    .pinRightPaddle = DEFAULT_PIN_RIGHT_PADDLE,

    .keyMode = MODE_IAMBIC_B,
    .leftPaddleReversed = false,
    
    .wpm = 20,
    .ditDahRatio = 3,
    .charSpacing = 3,
    .wordSpacing = 7,
    .debounceMs = 5,
    
    .emulationMode = EMULATION_KEYBOARD,
    .leftPaddleKey = 'z',         // Left paddle = 'z'
    .rightPaddleKey = 'x',        // Right paddle = 'x'
    .modifierKeys = 0,
    
    .sidetoneEnabled = true,
    .sidetoneFrequency = 550,
    .sidetoneVolume = 50,
    
    .ledEnabled = true,
    .ledBrightness = 128,
    
    .autoLetterSpace = true,
    .tuneMode = false,
    
    .audioModuleEnabled = true,
    .ledModuleEnabled = true,
    .serialModuleEnabled = true,

    .morseAdaptive = true
};

// Helper function to calculate dit duration from WPM
inline unsigned long ditDurationMs(uint8_t wpm) {
    // Standard PARIS timing: 50 dit units per word
    // Duration = 1200 / WPM (in milliseconds)
    return 1200UL / wpm;
}

#endif // CONFIG_H
