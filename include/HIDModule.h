#ifndef HID_MODULE_H
#define HID_MODULE_H

#include "ModuleInterface.h"
#include <Keyboard.h>
#include <Mouse.h>

// HID Module - Handles USB HID emulation (Keyboard, Mouse, Gamepad)
class HIDModule : public ModuleInterface {
public:
    HIDModule();
    
    bool begin(CWBridgeConfig* config) override;
    void update() override;
    void handleEvent(KeyEvent event) override;
    void onConfigUpdate(CWBridgeConfig* config) override;
    const char* getName() const override { return "HID"; }
    unsigned long getAdaptedDit() const { return _adaptedDit; }
    void setDebug(bool d) { _debug = d; }
    bool getDebug() const { return _debug; }

private:
    // Keyboard emulation
    void handleKeyboardEvent(KeyEvent event);
    void pressKey(char key);
    void releaseKey(char key);
    
    // Mouse emulation
    void handleMouseEvent(KeyEvent event);
    void pressMouseButton(uint8_t button);
    void releaseMouseButton(uint8_t button);

    // Morse text emulation (ITU dot-dash notation)
    void handleMorseTextEvent(KeyEvent event);
    void handleMorseDecodeEvent(KeyEvent event);
    void flushMorseDecodeBuffer();
    void emitDecodedSpace();
    unsigned long currentMorseRefDit() const;

    // State tracking
    bool _leftKeyPressed;
    bool _rightKeyPressed;
    unsigned long _lastEventTime;

    // Morse text state
    unsigned long _pressStartTime;   // millis() when current key press began
    unsigned long _lastElementTime;  // millis() when last dit/dah ended
    bool          _elementSent;      // true once at least one element has been output
    bool          _trackingLeft;     // which paddle started the current press
    unsigned long _adaptedDit;       // rolling average of measured dit durations (0 = not yet calibrated)
    bool          _debug;             // enable verbose timing output on Serial
    char          _morseBuffer[8];   // current .- sequence being collected
    uint8_t       _morseLength;
    bool          _wordSpaceSent;
    bool          _morsePressActive;
};

#endif // HID_MODULE_H
