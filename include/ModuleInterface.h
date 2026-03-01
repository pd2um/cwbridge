#ifndef MODULE_INTERFACE_H
#define MODULE_INTERFACE_H

#include <Arduino.h>
#include "Config.h"

// Events that modules can respond to
enum KeyEvent {
    EVENT_NONE = 0,
    EVENT_LEFT_PRESS,     // Left paddle/dit pressed
    EVENT_LEFT_RELEASE,   // Left paddle/dit released
    EVENT_RIGHT_PRESS,    // Right paddle/dah pressed
    EVENT_RIGHT_RELEASE,  // Right paddle/dah released
    EVENT_BOTH_PRESS,     // Both paddles pressed (squeeze)
    EVENT_BOTH_RELEASE    // Both paddles released
};

// Base class for all modules
class ModuleInterface {
public:
    virtual ~ModuleInterface() {}
    
    // Initialize the module
    // Returns true if initialization was successful
    virtual bool begin(KeyBridgeConfig* config) = 0;
    
    // Update the module (called in main loop)
    virtual void update() = 0;
    
    // Handle key events
    virtual void handleEvent(KeyEvent event) = 0;
    
    // Called when configuration changes
    virtual void onConfigUpdate(KeyBridgeConfig* config) = 0;
    
    // Enable/disable the module at runtime
    virtual void setEnabled(bool enabled) {
        _enabled = enabled;
    }
    
    // Check if module is enabled
    virtual bool isEnabled() const {
        return _enabled;
    }
    
    // Get module name for debugging
    virtual const char* getName() const = 0;
    
protected:
    bool _enabled = true;
    KeyBridgeConfig* _config = nullptr;
};

#endif // MODULE_INTERFACE_H
