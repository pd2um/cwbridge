#ifndef IAMBIC_KEYER_H
#define IAMBIC_KEYER_H

#include <Arduino.h>
#include "Config.h"
#include "InputHandler.h"
#include "ModuleInterface.h"

// Iambic keyer state machine.
// Handles Iambic A, Iambic B, Ultimatic, and Bug modes.
// Straight key mode is handled directly in the main loop via InputHandler events.
//
// Timing (PARIS standard):
//   dit  = 1200 / wpm  ms
//   dah  = dit * ditDahRatio
//   gap  = 1 dit  (inter-element silence)
//
// Iambic A: both paddles released → current element finishes, then stop.
// Iambic B: if the other paddle was pressed during the current element (squeeze),
//           one more opposite element is generated even after both paddles release.
// Ultimatic: when both paddles held, the most recently pressed one wins.
// Bug: left paddle = auto-dit; right paddle = manual dah (pass-through, no timing).
//
// The keyer dispatches KeyEvents via a callback so AudioModule and LEDModule
// also receive the same events as in straight-key mode.

class IambicKeyer {
public:
    IambicKeyer();

    // Call once at startup.
    // dispatch: function that routes KeyEvents to all modules (broadcastEvent).
    void begin(InputHandler* input, KeyBridgeConfig* config,
               void (*dispatch)(KeyEvent));

    // Call every loop iteration when mode != MODE_STRAIGHT_KEY.
    void update();

    // Call when config changes (e.g. mode switch, WPM change).
    // Releases any held keys and resets state.
    void onConfigUpdate(KeyBridgeConfig* config);

private:
    enum State {
        KEYER_IDLE,
        KEYER_SENDING_DIT,
        KEYER_GAP_AFTER_DIT,
        KEYER_SENDING_DAH,
        KEYER_GAP_AFTER_DAH
    };

    InputHandler*     _input;
    KeyBridgeConfig*  _config;
    void (*_dispatch)(KeyEvent);

    State         _state;
    unsigned long _stateStart;

    // Key output state
    bool _ditKeyDown;
    bool _dahKeyDown;

    // Iambic B squeeze memory: other paddle was touched during current element
    bool _squeezeMemory;

    // Bug mode: independent right paddle (manual dah) state
    bool _bugDahDown;

    // Ultimatic: track which paddle was most recently pressed
    bool _prevDit;
    bool _prevDah;
    bool _lastPressedDah;   // true = dah was most recently pressed

    // Helper: computed timing
    unsigned long ditMs() const;
    unsigned long dahMs() const;

    // Transition helpers (press key + set state)
    void startDit(unsigned long now);
    void startDah(unsigned long now);

    // Release any currently held keys and go to IDLE
    void releaseAll();

    // Per-mode update functions
    void updateIambic(bool dit, bool dah, unsigned long now);
    void updateUltimatic(bool dit, bool dah, unsigned long now);
    void updateBug(bool dit, bool dah, unsigned long now);
};

#endif // IAMBIC_KEYER_H
