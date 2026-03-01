#ifndef HID_MODULE_H
#define HID_MODULE_H

#include "ModuleInterface.h"
#include <Keyboard.h>
#include <Mouse.h>

// HID Module - Handles USB HID emulation (Keyboard, Mouse, Gamepad)
class HIDModule : public ModuleInterface {
public:
    HIDModule();
    
    bool begin(KeyBridgeConfig* config) override;
    void update() override;
    void handleEvent(KeyEvent event) override;
    void onConfigUpdate(KeyBridgeConfig* config) override;
    const char* getName() const override { return "HID"; }
    
private:
    // Keyboard emulation
    void handleKeyboardEvent(KeyEvent event);
    void pressKey(char key);
    void releaseKey(char key);
    
    // Mouse emulation
    void handleMouseEvent(KeyEvent event);
    void pressMouseButton(uint8_t button);
    void releaseMouseButton(uint8_t button);
    
    // State tracking
    bool _leftKeyPressed;
    bool _rightKeyPressed;
    unsigned long _lastEventTime;
};

#endif // HID_MODULE_H
