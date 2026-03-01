#include "HIDModule.h"

HIDModule::HIDModule() 
    : _leftKeyPressed(false),
      _rightKeyPressed(false),
      _lastEventTime(0) {
}

bool HIDModule::begin(KeyBridgeConfig* config) {
    _config = config;
    
    // Initialize USB HID based on emulation mode
    if (_config->emulationMode == EMULATION_KEYBOARD) {
        Keyboard.begin();
    } else if (_config->emulationMode == EMULATION_MOUSE) {
        Mouse.begin();
    }
    
    _enabled = true;
    return true;
}

void HIDModule::update() {
    if (!_enabled) return;
    
    // Periodic update if needed
    // For basic HID emulation, event-driven is sufficient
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
            
        case EMULATION_GAMEPAD:
            // Future implementation
            break;
    }
}

void HIDModule::onConfigUpdate(KeyBridgeConfig* config) {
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
