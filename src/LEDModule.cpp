#include "LEDModule.h"
#include "Config.h"

LEDModule::LEDModule() 
    : _currentPattern(PATTERN_IDLE),
      _brightness(128),
      _ledState(false),
      _lastUpdate(0),
      _patternPhase(0),
      _lastReleaseTime(0),
      _ledIgnoreUntil(0),
      _lastPressTime(0) {
}

bool LEDModule::begin(KeyBridgeConfig* config) {
    _config = config;
    
    // Only initialize if LED module is enabled in config
    if (!_config->ledModuleEnabled) {
        _enabled = false;
        return true;  // Not an error, just disabled
    }
    
    _brightness = _config->ledBrightness;
    
    // Initialize LED pin
    pinMode(LED_BUILTIN, OUTPUT);
    
    // Start with idle pattern
    setPattern(PATTERN_IDLE);
    
    _enabled = _config->ledEnabled;
    return true;
}

void LEDModule::update() {
    if (!_enabled) return;
    
    unsigned long now = millis();
    
    // Update LED pattern based on current mode
    // This could implement various blinking patterns, fades, etc.
    updatePattern();
    
    _lastUpdate = now;
}

void LEDModule::handleEvent(KeyEvent event) {
    if (!_enabled) return;
    
    // Visual feedback for paddle events
    switch (event) {
        case EVENT_LEFT_PRESS:
        case EVENT_RIGHT_PRESS:
        case EVENT_BOTH_PRESS:
            _currentPattern = PATTERN_ACTIVE;
            _lastPressTime  = millis();
            break;
            
        case EVENT_LEFT_RELEASE:
        case EVENT_RIGHT_RELEASE:
        case EVENT_BOTH_RELEASE: {
            unsigned long now2    = millis();
            unsigned long onTime  = now2 - _lastPressTime;
            // Visual gap = 40% of element duration, min 60 ms
            // Ensures dahs (180 ms on) get a ~72 ms off gap, clearly visible
            unsigned long gap = onTime * 40 / 100;
            if (gap < 60) gap = 60;
            setLEDState(false);
            _currentPattern  = PATTERN_OFF;
            _lastReleaseTime = now2;
            _ledIgnoreUntil  = now2 + gap;
            break;
        }
            
        default:
            break;
    }
}

void LEDModule::onConfigUpdate(KeyBridgeConfig* config) {
    _config = config;
    _enabled = _config->ledModuleEnabled && _config->ledEnabled;
    
    // Update LED parameters
    if (_enabled) {
        setBrightness(_config->ledBrightness);
    } else {
        setLEDState(false);
    }
}

void LEDModule::setPattern(LEDPattern pattern) {
    _currentPattern = pattern;
    _patternPhase = 0;
}

void LEDModule::setBrightness(uint8_t brightness) {
    _brightness = brightness;
    
    // TODO: For PWM-based dimming, update PWM duty cycle
    // For now, simple on/off based on brightness threshold
}

void LEDModule::setColor(uint8_t r, uint8_t g, uint8_t b) {
    // TODO: Implement for RGB LED
    // This would control separate R, G, B channels via PWM
    // For single LED, this could control brightness or be ignored
}

void LEDModule::updatePattern() {
    unsigned long now = millis();
    unsigned long elapsed = now - _lastUpdate;
    
    // Implement different LED patterns
    switch (_currentPattern) {
        case PATTERN_OFF:
            setLEDState(false);
            // Return to idle breathing after ~700 ms of silence (word gap)
            if (_lastReleaseTime > 0 && (now - _lastReleaseTime) > 700) {
                _currentPattern = PATTERN_IDLE;
            }
            break;
            
        case PATTERN_IDLE:
            // Slow pulse (breathing effect)
            // This is a placeholder - actual implementation would use PWM
            if ((now / 1000) % 2 == 0) {
                setLEDState(true);
            } else {
                setLEDState(false);
            }
            break;
            
        case PATTERN_ACTIVE:
            // Turn on LED only after the minimum visual gap has passed
            if (millis() >= _ledIgnoreUntil) setLEDState(true);
            break;
            
        case PATTERN_CONFIG_MODE:
            // Steady on
            setLEDState(true);
            break;
            
        case PATTERN_ERROR:
            // Fast flash (5 Hz)
            if ((now / 100) % 2 == 0) {
                setLEDState(true);
            } else {
                setLEDState(false);
            }
            break;
            
        case PATTERN_CONNECTED:
            // Steady on
            setLEDState(true);
            break;
    }
}

void LEDModule::setLEDState(bool on) {
    _ledState = on;
    
    // XIAO SAMD21 built-in LED is active-LOW: LOW = on, HIGH = off
    digitalWrite(PIN_LED, on ? LOW : HIGH);
}
