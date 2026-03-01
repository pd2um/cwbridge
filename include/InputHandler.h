#ifndef INPUT_HANDLER_H
#define INPUT_HANDLER_H

#include <Arduino.h>
#include "Config.h"
#include "ModuleInterface.h"

class InputHandler {
public:
    InputHandler();
    
    // Initialize input pins
    void begin(KeyBridgeConfig* config);
    
    // Update input state and return event if any
    KeyEvent update();
    
    // Get current state of paddles
    bool isLeftPressed() const { return _leftState; }
    bool isRightPressed() const { return _rightState; }
    bool areBothPressed() const { return _leftState && _rightState; }
    
    // Update configuration
    void updateConfig(KeyBridgeConfig* config);

private:
    KeyBridgeConfig* _config;
    
    void reinitPins();
    
    // Current state
    bool _leftState;
    bool _rightState;
    
    // Previous state for edge detection
    bool _prevLeftState;
    bool _prevRightState;
    
    // Debouncing: accepted state + pending (unconfirmed) state per pin
    unsigned long _lastLeftChange;
    unsigned long _lastRightChange;
    bool _pendingLeftState;
    bool _pendingRightState;
    unsigned long _pendingLeftTime;
    unsigned long _pendingRightTime;

    // Read pin with stable-window debouncing
    bool readPin(uint8_t pin, bool& currentState, bool& pendingState,
                 unsigned long& pendingTime);
};

#endif // INPUT_HANDLER_H
