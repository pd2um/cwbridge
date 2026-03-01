#ifndef LED_MODULE_H
#define LED_MODULE_H

#include "ModuleInterface.h"

// LED status indicators
enum LEDPattern {
    PATTERN_OFF = 0,
    PATTERN_IDLE,           // Slow pulse or dim
    PATTERN_ACTIVE,         // Blinks with morse rhythm
    PATTERN_CONFIG_MODE,    // Steady amber/yellow
    PATTERN_ERROR,          // Fast red flash
    PATTERN_CONNECTED       // Steady green
};

// LED Module - Handles visual feedback via LED
// This is a skeleton implementation ready for future expansion
class LEDModule : public ModuleInterface {
public:
    LEDModule();
    
    bool begin(KeyBridgeConfig* config) override;
    void update() override;
    void handleEvent(KeyEvent event) override;
    void onConfigUpdate(KeyBridgeConfig* config) override;
    const char* getName() const override { return "LED"; }
    
    // LED control methods
    void setPattern(LEDPattern pattern);
    void setBrightness(uint8_t brightness);
    void setColor(uint8_t r, uint8_t g, uint8_t b);  // For RGB LED
    
private:
    LEDPattern _currentPattern;
    uint8_t _brightness;
    bool _ledState;
    unsigned long _lastUpdate;
    unsigned long _patternPhase;
    unsigned long _lastReleaseTime;
    unsigned long _ledIgnoreUntil;  // LED stays off until this time (min visual gap)
    unsigned long _lastPressTime;   // when the current element started (for gap scaling)
    
    // Internal methods
    void updatePattern();
    void setLEDState(bool on);
};

#endif // LED_MODULE_H
