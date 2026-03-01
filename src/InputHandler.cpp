#include "InputHandler.h"

InputHandler::InputHandler() 
    : _config(nullptr),
      _leftState(false),
      _rightState(false),
      _prevLeftState(false),
      _prevRightState(false),
      _lastLeftChange(0),
      _lastRightChange(0),
      _pendingLeftState(false),
      _pendingRightState(false),
      _pendingLeftTime(0),
      _pendingRightTime(0) {}

void InputHandler::begin(KeyBridgeConfig* config) {
    _config = config;
    reinitPins();
}

void InputHandler::reinitPins() {
    // Configure input pins with pull-up resistors
    // Keys/paddles connect to ground when pressed
    pinMode(_config->pinLeftPaddle,  INPUT_PULLUP);
    pinMode(_config->pinRightPaddle, INPUT_PULLUP);
    
    // Initialize state
    _leftState  = !digitalRead(_config->pinLeftPaddle);
    _rightState = !digitalRead(_config->pinRightPaddle);
    _prevLeftState  = _leftState;
    _prevRightState = _rightState;
    _pendingLeftState  = _leftState;
    _pendingRightState = _rightState;
    _lastLeftChange  = 0;
    _lastRightChange = 0;
    _pendingLeftTime  = 0;
    _pendingRightTime = 0;
}

void InputHandler::updateConfig(KeyBridgeConfig* config) {
    bool pinsChanged = (_config == nullptr)
        || (_config->pinLeftPaddle  != config->pinLeftPaddle)
        || (_config->pinRightPaddle != config->pinRightPaddle);
    _config = config;
    if (pinsChanged) reinitPins();
}

// Stable-window debounce: the new state must be held continuously for
// debounceMs before it is accepted. Any bounce resets the timer.
bool InputHandler::readPin(uint8_t pin, bool& currentState, bool& pendingState,
                           unsigned long& pendingTime) {
    bool rawState = !digitalRead(pin);  // active-low (pull-up)

    if (rawState == currentState) {
        // Back to accepted state — discard any pending transient
        pendingState = currentState;
        return false;
    }

    // rawState differs from accepted state
    unsigned long now = millis();
    if (rawState != pendingState) {
        // New transient (or bounce back to the new value) — restart timer
        pendingState = rawState;
        pendingTime  = now;
        return false;
    }

    // Same pending state as before — check if it has been stable long enough
    if (now - pendingTime >= _config->debounceMs) {
        currentState = rawState;
        pendingState = rawState;
        return true;
    }

    return false;
}

KeyEvent InputHandler::update() {
    if (!_config) return EVENT_NONE;
    
    // Store previous states
    _prevLeftState = _leftState;
    _prevRightState = _rightState;
    
    // Read both pins with stable-window debouncing
    bool leftChanged  = readPin(_config->pinLeftPaddle,  _leftState,  _pendingLeftState,  _pendingLeftTime);
    bool rightChanged = readPin(_config->pinRightPaddle, _rightState, _pendingRightState, _pendingRightTime);
    
    // Apply paddle reversal if configured
    if (_config->leftPaddleReversed) {
        bool temp = _leftState;
        _leftState = _rightState;
        _rightState = temp;
        
        temp = leftChanged;
        leftChanged = rightChanged;
        rightChanged = temp;
    }
    
    // Determine event based on state changes
    // Priority: both paddles > individual paddles
    
    if (leftChanged && rightChanged) {
        // Both changed at once (unlikely but possible)
        if (_leftState && _rightState) {
            return EVENT_BOTH_PRESS;
        } else if (!_leftState && !_rightState) {
            return EVENT_BOTH_RELEASE;
        }
    }
    
    // Check for squeeze (both pressed)
    if ((_leftState && _rightState) && (!_prevLeftState || !_prevRightState)) {
        return EVENT_BOTH_PRESS;
    }
    
    // Check for release from squeeze (both were held, now both are released)
    if ((!_leftState && !_rightState) && (_prevLeftState && _prevRightState)) {
        return EVENT_BOTH_RELEASE;
    }
    
    // Individual paddle events
    if (leftChanged) {
        return _leftState ? EVENT_LEFT_PRESS : EVENT_LEFT_RELEASE;
    }
    
    if (rightChanged) {
        return _rightState ? EVENT_RIGHT_PRESS : EVENT_RIGHT_RELEASE;
    }
    
    return EVENT_NONE;
}
