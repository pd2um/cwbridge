#include "IambicKeyer.h"

IambicKeyer::IambicKeyer()
    : _input(nullptr), _config(nullptr), _dispatch(nullptr),
      _state(KEYER_IDLE), _stateStart(0),
      _ditKeyDown(false), _dahKeyDown(false),
      _squeezeMemory(false),
      _bugDahDown(false),
      _prevDit(false), _prevDah(false), _lastPressedDah(false) {}

void IambicKeyer::begin(InputHandler* input, KeyBridgeConfig* config,
                        void (*dispatch)(KeyEvent)) {
    _input    = input;
    _config   = config;
    _dispatch = dispatch;
}

void IambicKeyer::onConfigUpdate(KeyBridgeConfig* config) {
    _config = config;
    releaseAll();
}

// ---- Timing ---------------------------------------------------------------

unsigned long IambicKeyer::ditMs() const {
    return 1200UL / _config->wpm;
}

unsigned long IambicKeyer::dahMs() const {
    return ditMs() * _config->ditDahRatio;
}

// ---- State transitions ----------------------------------------------------

void IambicKeyer::startDit(unsigned long now) {
    _state        = KEYER_SENDING_DIT;
    _stateStart   = now;
    _squeezeMemory = false;
    if (!_ditKeyDown) { _dispatch(EVENT_LEFT_PRESS); _ditKeyDown = true; }
}

void IambicKeyer::startDah(unsigned long now) {
    _state        = KEYER_SENDING_DAH;
    _stateStart   = now;
    _squeezeMemory = false;
    if (!_dahKeyDown) { _dispatch(EVENT_RIGHT_PRESS); _dahKeyDown = true; }
}

void IambicKeyer::releaseAll() {
    if (_ditKeyDown) { _dispatch(EVENT_LEFT_RELEASE);  _ditKeyDown  = false; }
    if (_dahKeyDown) { _dispatch(EVENT_RIGHT_RELEASE); _dahKeyDown  = false; }
    if (_bugDahDown) { _dispatch(EVENT_RIGHT_RELEASE); _bugDahDown  = false; }
    _state         = KEYER_IDLE;
    _squeezeMemory = false;
    _prevDit = _prevDah = false;
}

// ---- Main dispatch --------------------------------------------------------

void IambicKeyer::update() {
    if (!_input || !_config || !_dispatch) return;

    // isLeftPressed() / isRightPressed() already have paddle reversal applied
    // by InputHandler::update(), which is called each loop before us.
    bool dit = _input->isLeftPressed();
    bool dah = _input->isRightPressed();
    unsigned long now = millis();

    switch (_config->keyMode) {
        case MODE_IAMBIC_A:
        case MODE_IAMBIC_B:
            updateIambic(dit, dah, now);
            break;
        case MODE_ULTIMATIC:
            updateUltimatic(dit, dah, now);
            break;
        case MODE_BUG:
            updateBug(dit, dah, now);
            break;
        default:
            break;
    }
}

// ---- Iambic A / B ---------------------------------------------------------

void IambicKeyer::updateIambic(bool dit, bool dah, unsigned long now) {
    const bool modeB = (_config->keyMode == MODE_IAMBIC_B);

    switch (_state) {
        // ------------------------------------------------------------------
        case KEYER_IDLE:
            if (dit)      startDit(now);
            else if (dah) startDah(now);
            break;

        // ------------------------------------------------------------------
        case KEYER_SENDING_DIT:
            // Track if dah paddle is touched while we're sending dit (Iambic B)
            if (dah) _squeezeMemory = true;

            if (now - _stateStart >= ditMs()) {
                _dispatch(EVENT_LEFT_RELEASE); _ditKeyDown = false;
                _state      = KEYER_GAP_AFTER_DIT;
                _stateStart = now;
            }
            break;

        // ------------------------------------------------------------------
        case KEYER_GAP_AFTER_DIT:
            if (dah) _squeezeMemory = true;

            if (now - _stateStart >= ditMs()) {
                // In Iambic B, squeeze memory fires one opposite element
                if (dah || (modeB && _squeezeMemory)) startDah(now);
                else if (dit)                          startDit(now);
                else                                   _state = KEYER_IDLE;
            }
            break;

        // ------------------------------------------------------------------
        case KEYER_SENDING_DAH:
            if (dit) _squeezeMemory = true;

            if (now - _stateStart >= dahMs()) {
                _dispatch(EVENT_RIGHT_RELEASE); _dahKeyDown = false;
                _state      = KEYER_GAP_AFTER_DAH;
                _stateStart = now;
            }
            break;

        // ------------------------------------------------------------------
        case KEYER_GAP_AFTER_DAH:
            if (dit) _squeezeMemory = true;

            if (now - _stateStart >= ditMs()) {
                if (dit || (modeB && _squeezeMemory)) startDit(now);
                else if (dah)                          startDah(now);
                else                                   _state = KEYER_IDLE;
            }
            break;
    }
}

// ---- Ultimatic ------------------------------------------------------------
// When both paddles are held, the most recently pressed one wins.

void IambicKeyer::updateUltimatic(bool dit, bool dah, unsigned long now) {
    // Detect rising edges to update "last pressed" tracker
    if (dit && !_prevDit) _lastPressedDah = false;
    if (dah && !_prevDah) _lastPressedDah = true;
    _prevDit = dit;
    _prevDah = dah;

    // When both held, only the last-pressed side is active
    bool effectiveDit = dit && (!dah || !_lastPressedDah);
    bool effectiveDah = dah && (!dit ||  _lastPressedDah);

    switch (_state) {
        case KEYER_IDLE:
            if (effectiveDit)      startDit(now);
            else if (effectiveDah) startDah(now);
            break;

        case KEYER_SENDING_DIT:
            if (now - _stateStart >= ditMs()) {
                _dispatch(EVENT_LEFT_RELEASE); _ditKeyDown = false;
                _state      = KEYER_GAP_AFTER_DIT;
                _stateStart = now;
            }
            break;

        case KEYER_GAP_AFTER_DIT:
            if (now - _stateStart >= ditMs()) {
                if (effectiveDah)      startDah(now);
                else if (effectiveDit) startDit(now);
                else                   _state = KEYER_IDLE;
            }
            break;

        case KEYER_SENDING_DAH:
            if (now - _stateStart >= dahMs()) {
                _dispatch(EVENT_RIGHT_RELEASE); _dahKeyDown = false;
                _state      = KEYER_GAP_AFTER_DAH;
                _stateStart = now;
            }
            break;

        case KEYER_GAP_AFTER_DAH:
            if (now - _stateStart >= ditMs()) {
                if (effectiveDit)      startDit(now);
                else if (effectiveDah) startDah(now);
                else                   _state = KEYER_IDLE;
            }
            break;
    }
}

// ---- Bug mode -------------------------------------------------------------
// Left paddle: automatic dit generator (holds generate continuous dits).
// Right paddle: manual dah — pass-through, no automatic timing.

void IambicKeyer::updateBug(bool dit, bool dah, unsigned long now) {
    // Right paddle: direct pass-through (manual dah)
    if (dah && !_bugDahDown) {
        _dispatch(EVENT_RIGHT_PRESS);
        _bugDahDown = true;
    } else if (!dah && _bugDahDown) {
        _dispatch(EVENT_RIGHT_RELEASE);
        _bugDahDown = false;
    }

    // Left paddle: auto-dit state machine.
    // Dah takes priority: don't start (or continue) dits while the dah paddle is held.
    // A dit already in progress is allowed to finish naturally, matching physical bug behaviour.
    switch (_state) {
        case KEYER_IDLE:
            if (dit && !dah) startDit(now);
            break;

        case KEYER_SENDING_DIT:
            if (now - _stateStart >= ditMs()) {
                _dispatch(EVENT_LEFT_RELEASE); _ditKeyDown = false;
                _state      = KEYER_GAP_AFTER_DIT;
                _stateStart = now;
            }
            break;

        case KEYER_GAP_AFTER_DIT:
            if (now - _stateStart >= ditMs()) {
                if (dit && !dah) startDit(now);  // only continue if dah is not active
                else             _state = KEYER_IDLE;
            }
            break;

        // Bug mode only uses the dit states; dah timing is never entered here
        case KEYER_SENDING_DAH:
        case KEYER_GAP_AFTER_DAH:
            _state = KEYER_IDLE;
            break;
    }
}
