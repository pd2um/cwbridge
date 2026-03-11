#include <Arduino.h>
#include "Version.h"
#include "Config.h"
#include "ConfigStorage.h"
#include "InputHandler.h"
#include "IambicKeyer.h"
#include "ModuleInterface.h"
#include "HIDModule.h"
#include "AudioModule.h"
#include "LEDModule.h"

// ============================================================================
// CWBridge - Modular USB HID Morse Code Interface
// ============================================================================

// Configuration
CWBridgeConfig config = DEFAULT_CONFIG;

// Configuration storage
ConfigStorage configStorage;

// Input handler
InputHandler inputHandler;

// Iambic keyer (handles Iambic A/B, Ultimatic, Bug modes)
// Forward-declare broadcastEvent so the function pointer can be passed in setup().
void broadcastEvent(KeyEvent event);
IambicKeyer iambicKeyer;

// Modules
// Note: Modules are stored as pointers to allow dynamic enable/disable
HIDModule hidModule;
AudioModule audioModule;
LEDModule ledModule;

// Module registry for easy iteration
const int MAX_MODULES = 10;
ModuleInterface* modules[MAX_MODULES];
int moduleCount = 0;

// Startup input guard: after flash/reset, ignore keying until paddles are
// stably released to avoid boot-time false presses.
static bool g_inputStartupGuardActive = true;
static unsigned long g_bootStartMs = 0;
static unsigned long g_releaseStableSinceMs = 0;
static const unsigned long INPUT_STARTUP_GRACE_MS = 250;
static const unsigned long INPUT_RELEASE_STABLE_MS = 30;

static void rearmInputStartupGuard() {
    g_bootStartMs = millis();
    g_inputStartupGuardActive = true;
    g_releaseStableSinceMs = 0;
    audioModule.stopTone();
}

// Print a key code in human-readable <name> notation
void printKeyName(char k) {
    uint8_t code = (uint8_t)k;
    if      (code == 0x20) Serial.print(F("<space>"));
    else if (code == 0x80) Serial.print(F("<ctrl>"));
    else if (code == 0x81) Serial.print(F("<shift>"));
    else if (code == 0x82) Serial.print(F("<alt>"));
    else if (code == 0x83) Serial.print(F("<gui>"));
    else if (code == 0x84) Serial.print(F("<rctrl>"));
    else if (code == 0x85) Serial.print(F("<rshift>"));
    else if (code == 0x86) Serial.print(F("<ralt>"));
    else if (code == 0x87) Serial.print(F("<rgui>"));
    else if (code == 0xB0) Serial.print(F("<return>"));
    else if (code == 0xB1) Serial.print(F("<esc>"));
    else if (code == 0xB2) Serial.print(F("<backspace>"));
    else if (code == 0xB3) Serial.print(F("<tab>"));
    else if (code == 0xD1) Serial.print(F("<ins>"));
    else if (code == 0xD2) Serial.print(F("<home>"));
    else if (code == 0xD3) Serial.print(F("<pgup>"));
    else if (code == 0xD4) Serial.print(F("<del>"));
    else if (code == 0xD5) Serial.print(F("<end>"));
    else if (code == 0xD6) Serial.print(F("<pgdn>"));
    else if (code == 0xD7) Serial.print(F("<right>"));
    else if (code == 0xD8) Serial.print(F("<left>"));
    else if (code == 0xD9) Serial.print(F("<down>"));
    else if (code == 0xDA) Serial.print(F("<up>"));
    else if (code == 0xCE) Serial.print(F("<printscreen>"));
    else if (code == 0xCF) Serial.print(F("<scrolllock>"));
    else if (code == 0xD0) Serial.print(F("<pause>"));
    else if (code >= 0xF0 && code <= 0xFB) {
        Serial.print(F("<f")); Serial.print(code - 0xF0 + 13); Serial.print('>');
    }
    else if (code >= 0xC2 && code <= 0xCD) {
        Serial.print(F("<f")); Serial.print(code - 0xC2 + 1); Serial.print('>');
    }
    else { Serial.print('\"'); Serial.print(k); Serial.print('\"'); }
}

// Parse a key character from a value string.
// Accepts: z  'z'  "["  <space>  <ctrl>  <f1>  etc.
char parseKeyChar(const String& value) {
    String v = value;
    v.trim();
    // Strip surrounding single or double quotes
    if (v.length() >= 2 &&
        ((v[0] == '\'' && v[v.length()-1] == '\'') ||
         (v[0] == '"'  && v[v.length()-1] == '"'))) {
        v = v.substring(1, v.length() - 1);
    }
    // Strip <angle brackets>
    if (v.length() >= 3 && v[0] == '<' && v[v.length()-1] == '>') {
        v = v.substring(1, v.length() - 1);
    }
    v.toLowerCase();
    // Named special keys
    if (v == "space"   || v == " ")          return (char)0x20;
    if (v == "ctrl"    || v == "lctrl")      return (char)0x80;
    if (v == "shift"   || v == "lshift")     return (char)0x81;
    if (v == "alt"     || v == "lalt"
                       || v == "option")     return (char)0x82;
    if (v == "gui"     || v == "cmd"
                       || v == "win")        return (char)0x83;
    if (v == "rctrl")                        return (char)0x84;
    if (v == "rshift")                       return (char)0x85;
    if (v == "ralt"    || v == "altgr")      return (char)0x86;
    if (v == "rgui"    || v == "rcmd")       return (char)0x87;
    if (v == "return"  || v == "enter")      return (char)0xB0;
    if (v == "esc"     || v == "escape")     return (char)0xB1;
    if (v == "backspace"|| v == "bs")        return (char)0xB2;
    if (v == "tab")                          return (char)0xB3;
    if (v == "ins"     || v == "insert")     return (char)0xD1;
    if (v == "home")                         return (char)0xD2;
    if (v == "pgup")                         return (char)0xD3;
    if (v == "del"     || v == "delete")     return (char)0xD4;
    if (v == "end")                          return (char)0xD5;
    if (v == "pgdn")                         return (char)0xD6;
    if (v == "right")                        return (char)0xD7;
    if (v == "left")                         return (char)0xD8;
    if (v == "down")                         return (char)0xD9;
    if (v == "up")                           return (char)0xDA;
    if (v == "f1")  return (char)0xC2;
    if (v == "f2")  return (char)0xC3;
    if (v == "f3")  return (char)0xC4;
    if (v == "f4")  return (char)0xC5;
    if (v == "f5")  return (char)0xC6;
    if (v == "f6")  return (char)0xC7;
    if (v == "f7")  return (char)0xC8;
    if (v == "f8")  return (char)0xC9;
    if (v == "f9")  return (char)0xCA;
    if (v == "f10") return (char)0xCB;
    if (v == "f11") return (char)0xCC;
    if (v == "f12") return (char)0xCD;
    if (v == "printscreen" || v == "prtsc") return (char)0xCE;
    if (v == "scrolllock")                  return (char)0xCF;
    if (v == "pause")                       return (char)0xD0;
    if (v == "f13") return (char)0xF0;
    if (v == "f14") return (char)0xF1;
    if (v == "f15") return (char)0xF2;
    if (v == "f16") return (char)0xF3;
    if (v == "f17") return (char)0xF4;
    if (v == "f18") return (char)0xF5;
    if (v == "f19") return (char)0xF6;
    if (v == "f20") return (char)0xF7;
    if (v == "f21") return (char)0xF8;
    if (v == "f22") return (char)0xF9;
    if (v == "f23") return (char)0xFA;
    if (v == "f24") return (char)0xFB;
    if (v.length() == 0) return '\0';
    return v[0];
}

// ============================================================================
// Module Management Functions
// ============================================================================

void registerModule(ModuleInterface* module) {
    if (moduleCount < MAX_MODULES) {
        modules[moduleCount++] = module;
    }
}

void initializeModules() {
    Serial.println(F("Initializing modules..."));
    
    for (int i = 0; i < moduleCount; i++) {
        if (modules[i]->begin(&config)) {
            Serial.print(F("  [OK] "));
        } else {
            Serial.print(F("  [FAIL] "));
        }
        Serial.print(modules[i]->getName());
        Serial.print(F(" Module"));
        if (!modules[i]->isEnabled()) {
            Serial.print(F(" (disabled)"));
        }
        Serial.println();
    }
}

void updateModules() {
    for (int i = 0; i < moduleCount; i++) {
        if (modules[i]->isEnabled()) {
            modules[i]->update();
        }
    }
}

void broadcastEvent(KeyEvent event) {
    if (event == EVENT_NONE) return;
    
    // Send event to all enabled modules
    for (int i = 0; i < moduleCount; i++) {
        if (modules[i]->isEnabled()) {
            modules[i]->handleEvent(event);
        }
    }
}

void updateModuleConfigs() {
    for (int i = 0; i < moduleCount; i++) {
        modules[i]->onConfigUpdate(&config);
    }
    iambicKeyer.onConfigUpdate(&config);
}

static void applyRuntimeConfig(bool rearmInputGuard) {
    updateModuleConfigs();
    inputHandler.updateConfig(&config);
    if (rearmInputGuard) {
        rearmInputStartupGuard();
    }
}

// ============================================================================
// Serial Command Interface (Basic)
// ============================================================================

void processSerialCommands() {
    if (Serial.available() > 0) {
        String cmd = Serial.readStringUntil('\n');
        cmd.trim();
        
        // Echo command for visibility
        if (cmd.length() > 0) {
            Serial.print(F("> "));
            Serial.println(cmd);
        }
        
        if (cmd.equalsIgnoreCase("version")) {
            // Compact base version M.m.p only — always machine-parseable
            int maj = 0, min = 0, pat = 0;
            sscanf(CWBRIDGE_VERSION, "%d.%d.%d", &maj, &min, &pat);
            char base[12];
            snprintf(base, sizeof(base), "%d.%d.%d", maj, min, pat);
            Serial.print(F("VERSION:"));
            Serial.println(base);
        } else if (cmd.equalsIgnoreCase("versiondetail")) {
            // Full version string including any pre-release suffix
            Serial.print(F("VERSIONDETAIL:"));
            Serial.println(F(CWBRIDGE_VERSION));
        } else if (cmd.equalsIgnoreCase("adapteddit")) {
            // Current adaptive dit estimate for Morse text mode (0 = not yet calibrated)
            Serial.print(F("ADAPTEDDIT:"));
            Serial.println(hidModule.getAdaptedDit());
        } else if (cmd.equalsIgnoreCase("debug")) {
            // Toggle morse timing debug output
            bool on = !hidModule.getDebug();
            hidModule.setDebug(on);
            Serial.print(F("Morse debug: "));
            Serial.println(on ? F("on") : F("off"));
        } else if (cmd.equalsIgnoreCase("status")) {
            Serial.println(F("\n=== CWBridge Status ==="));
            Serial.print(F("Version: "));
            Serial.println(F(CWBRIDGE_VERSION));
            Serial.print(F("Pins: left="));
            Serial.print(config.pinLeftPaddle);
            Serial.print(F(", right="));
            Serial.println(config.pinRightPaddle);

            Serial.print(F("Key Mode: "));
            const char* modeNames[] = {"Straight", "Iambic A", "Iambic B", "Ultimatic", "Bug"};
            Serial.println(config.keyMode < 5 ? modeNames[config.keyMode] : "Unknown");
            
            Serial.print(F("Emulation: "));
            Serial.println(config.emulationMode == EMULATION_KEYBOARD   ? "Keyboard"   :
                          config.emulationMode == EMULATION_MOUSE      ? "Mouse"      :
                          config.emulationMode == EMULATION_MORSE_TEXT ? "Morse text" :
                          config.emulationMode == EMULATION_MORSE_DECODE ? "Morse decode" : "Gamepad");
            
            Serial.print(F("Left Paddle Key: "));
            printKeyName(config.leftPaddleKey);
            Serial.print(F(", Right Paddle Key: "));
            printKeyName(config.rightPaddleKey);
            Serial.println();
            
            Serial.print(F("Modifiers: "));
            if (config.modifierKeys == 0) Serial.print("None");
            if (config.modifierKeys & 0x01) Serial.print("Ctrl ");
            if (config.modifierKeys & 0x02) Serial.print("Shift ");
            if (config.modifierKeys & 0x04) Serial.print("Alt ");
            if (config.modifierKeys & 0x08) Serial.print("GUI ");
            Serial.println();
            
            Serial.print(F("WPM: "));
            Serial.print(config.wpm);
            Serial.print(F(" (dit = "));
            Serial.print(ditDurationMs(config.wpm));
            Serial.println(F(" ms)"));
            
            Serial.print(F("Debounce: "));
            Serial.print(config.debounceMs);
            Serial.println(F(" ms"));
            
            Serial.print(F("Paddle Reversed: "));
            Serial.println(config.leftPaddleReversed ? "Yes" : "No");
            
            Serial.println(F("\nAudio:"));
            Serial.print(F("  Enabled: "));
            Serial.println(config.audioModuleEnabled && config.sidetoneEnabled ? "Yes" : "No");
            Serial.print(F("  Frequency: "));
            Serial.print(config.sidetoneFrequency);
            Serial.println(F(" Hz"));
            Serial.print(F("  Volume: "));
            Serial.print(config.sidetoneVolume);
            Serial.println(F("%"));
            
            Serial.println(F("\nLED:"));
            Serial.print(F("  Enabled: "));
            Serial.println(config.ledModuleEnabled && config.ledEnabled ? "Yes" : "No");
            Serial.print(F("  Brightness: "));
            Serial.println(config.ledBrightness);
            
            Serial.println(F("\nModules:"));
            for (int i = 0; i < moduleCount; i++) {
                Serial.print(F("  "));
                Serial.print(modules[i]->getName());
                Serial.print(F(": "));
                Serial.println(modules[i]->isEnabled() ? "Enabled" : "Disabled");
            }
            Serial.println();
            
        } else if (cmd.equalsIgnoreCase("help")) {
            Serial.println(F("\n=== CWBridge Commands ==="));
            Serial.println(F("Configuration:"));
            Serial.println(F("  set mode <0-4>       - Key mode (0=Straight, 1=IambicA, 2=IambicB, 3=Ultimatic, 4=Bug)"));
            Serial.println(F("  set emulation <k|m|t|d>  - Emulation (k=Keyboard, m=Mouse, t=Morse text, d=Morse decode)"));
            Serial.println(F("  set key <key>        - Straight key (sets both paddles)"));
            Serial.println(F("  set leftkey <key>    - Left paddle key"));
            Serial.println(F("  set rightkey <key>   - Right paddle key"));
            Serial.println(F("  set stealth <0|1>    - 1=use F13/F16 event keys (no side-effects)"));
            Serial.println(F("  <key>: z  '['  <space>  <ctrl>  <alt>  <shift>"));
            Serial.println(F("         <esc>  <tab>  <return>  <f1>..<f12>"));
            Serial.println(F("         <up> <down> <left> <right>  <gui>"));
            Serial.println(F("         <scrolllock> <pause> <printscreen> <f13>..<f24>"));
            Serial.println(F("  set wpm <5-60>       - Words per minute"));
            Serial.println(F("  set debounce <1-50>  - Debounce time in ms"));
            Serial.println(F("  set pin left <0-10>   - GPIO pin for left/straight key"));
            Serial.println(F("  set pin right <0-10>  - GPIO pin for right paddle"));
            Serial.println(F("  set pin swap          - Swap left and right pin"));
            Serial.println(F("  set reverse <0|1>    - Reverse paddles (0=no, 1=yes)"));
            Serial.println(F("  set audio <0|1>      - Enable audio module"));
            Serial.println(F("  set freq <400-1000>  - Audio frequency in Hz"));
            Serial.println(F("  set volume <0-100>   - Audio volume %"));
            Serial.println(F("  set led <0|1>        - Enable LED module"));
            Serial.println(F("\nInformation:"));
            Serial.println(F("  status               - Show current configuration"));
            Serial.println(F("  help                 - Show this help"));
            Serial.println(F("  info                 - Show device information"));
            Serial.println(F("  adapteddit           - Adaptive dit duration in ms (Morse text/decode mode)"));
            Serial.println(F("  debug                - Toggle morse timing diagnostics"));
            Serial.println(F("\nProfiles:"));
            Serial.println(F("  profile list              - List all saved profiles"));
            Serial.println(F("  profile save <name>       - Save current config as profile"));
            Serial.println(F("  profile load <name>       - Load profile into active config"));
            Serial.println(F("  profile delete <name>     - Delete a profile"));
            Serial.println(F("\nExport / Import:"));
            Serial.println(F("  export                    - Print config as shareable string"));
            Serial.println(F("  import <KB1:...>          - Import config from string"));
            Serial.println(F("\nSystem:"));
            Serial.println(F("  reset                - Reset to default configuration"));
            Serial.println(F("  save                 - Save configuration to flash memory"));
            Serial.println(F("  erase                - Erase saved configuration"));
            Serial.println(F("  bootloader           - Restart into UF2 bootloader (DFU mode)"));
            Serial.println();
            
        } else if (cmd.equalsIgnoreCase("info")) {
            Serial.println(F("\n=== CWBridge Info ==="));
            Serial.println(F("Device: Seeeduino XIAO SAMD21"));
            Serial.println(F("MCU: ATSAMD21G18A-MU"));
            Serial.println(F("RAM: 32KB SRAM"));
            Serial.println(F("Flash: 256KB"));
            Serial.println(F("Firmware: v1.0.0"));
            Serial.println(F("Architecture: Modular"));
            Serial.println();
            
        } else if (cmd.equalsIgnoreCase("reset")) {
            config = DEFAULT_CONFIG;
            applyRuntimeConfig(true);
            Serial.println(F("Configuration reset to defaults."));

        } else if (cmd.equalsIgnoreCase("bootloader")) {
            Serial.println(F("Entering UF2 bootloader... (double-click RST if it doesn't work)"));
            Serial.flush();
            delay(10);
            // SAMD21 UF2/Arduino bootloader: write magic at end of RAM, then reset
            *((volatile uint32_t *)0x20007FFCUL) = 0xf01669efUL;  // SAMD21: 32KB SRAM end
            NVIC_SystemReset();

        } else if (cmd.startsWith("set ")) {
            // Parse "set parameter value" command
            cmd.remove(0, 4); // Remove "set "
            int spaceIndex = cmd.indexOf(' ');
            
            if (spaceIndex > 0) {
                String param = cmd.substring(0, spaceIndex);
                String value = cmd.substring(spaceIndex + 1);
                param.toLowerCase();
                value.trim();
                
                bool configChanged = false;
                
                if (param == "mode") {
                    int mode = value.toInt();
                    if (mode >= 0 && mode <= 4) {
                        config.keyMode = mode;
                        configChanged = true;
                        Serial.print(F("Key mode set to: "));
                        const char* modeNames[] = {"Straight", "Iambic A", "Iambic B", "Ultimatic", "Bug"};
                        Serial.println(modeNames[mode]);
                    } else {
                        Serial.println(F("Error: Mode must be 0-4"));
                    }
                    
                } else if (param == "emulation") {
                    if (value == "k" || value == "keyboard") {
                        config.emulationMode = EMULATION_KEYBOARD;
                        configChanged = true;
                        Serial.println(F("Emulation set to: Keyboard"));
                    } else if (value == "m" || value == "mouse") {
                        config.emulationMode = EMULATION_MOUSE;
                        configChanged = true;
                        Serial.println(F("Emulation set to: Mouse"));
                    } else if (value == "t" || value == "morse" || value == "morsetext") {
                        config.emulationMode = EMULATION_MORSE_TEXT;
                        configChanged = true;
                        Serial.println(F("Emulation set to: Morse text (ITU dot-dash notation)"));
                    } else if (value == "d" || value == "decode" || value == "morsedecode") {
                        config.emulationMode = EMULATION_MORSE_DECODE;
                        configChanged = true;
                        Serial.println(F("Emulation set to: Morse decode (translated text output)"));
                    } else {
                        Serial.println(F("Error: Use 'k' (keyboard), 'm' (mouse), 't' (morse text) or 'd' (morse decode)"));
                    }
                    
                } else if (param == "key") {
                    // Straight key: set both paddles to the same key
                    if (value.length() > 0) {
                        char k = parseKeyChar(value);
                        if (k == '\0') { Serial.println(F("Error: no character given")); }
                        else {
                        config.leftPaddleKey = k;
                        config.rightPaddleKey = k;
                        configChanged = true;
                        Serial.print(F("Straight key set to: "));
                        printKeyName(k);
                        Serial.println();
                        }
                    }
                    
                } else if (param == "leftkey") {
                    if (value.length() > 0) {
                        char k = parseKeyChar(value);
                        if (k == '\0') { Serial.println(F("Error: no character given")); }
                        else {
                        config.leftPaddleKey = k;
                        configChanged = true;
                        Serial.print(F("Left paddle key set to: "));
                        printKeyName(k);
                        Serial.println();
                        }
                    }
                    
                } else if (param == "rightkey") {
                    if (value.length() > 0) {
                        char k = parseKeyChar(value);
                        if (k == '\0') { Serial.println(F("Error: no character given")); }
                        else {
                        config.rightPaddleKey = k;
                        configChanged = true;
                        Serial.print(F("Right paddle key set to: "));
                        printKeyName(k);
                        Serial.println();
                        }
                    }

                } else if (param == "stealth") {
                    int en = value.toInt();
                    if (en != 0) {
                        // Lock-free "invisible" event channel over existing keyboard HID.
                        // ScrollLock/Pause are typically unused by apps, but still observable.
                        config.emulationMode = EMULATION_KEYBOARD;
                        config.modifierKeys = 0;
                        config.leftPaddleKey = (char)0xF0;   // <f13>
                        config.rightPaddleKey = (char)0xF3;  // <f16>
                        configChanged = true;
                        Serial.println(F("Stealth events enabled: left=<f13>, right=<f16>"));
                    } else {
                        config.leftPaddleKey = 'z';
                        config.rightPaddleKey = 'x';
                        configChanged = true;
                        Serial.println(F("Stealth events disabled: left='z', right='x'"));
                    }
                    
                } else if (param == "wpm") {
                    int wpm = value.toInt();
                    if (wpm >= 5 && wpm <= 60) {
                        config.wpm = wpm;
                        configChanged = true;
                        Serial.print(F("WPM set to: "));
                        Serial.print(wpm);
                        Serial.print(F(" (dit = "));
                        Serial.print(ditDurationMs(wpm));
                        Serial.println(F(" ms)"));
                    } else {
                        Serial.println(F("Error: WPM must be 5-60"));
                    }
                    
                } else if (param == "debounce") {
                    int debounce = value.toInt();
                    if (debounce >= 1 && debounce <= 50) {
                        config.debounceMs = debounce;
                        configChanged = true;
                        Serial.print(F("Debounce set to: "));
                        Serial.print(debounce);
                        Serial.println(F(" ms"));
                    } else {
                        Serial.println(F("Error: Debounce must be 1-50 ms"));
                    }
                    
                } else if (param == "pin") {
                    if (value.equalsIgnoreCase("swap")) {
                        uint8_t tmp = config.pinLeftPaddle;
                        config.pinLeftPaddle  = config.pinRightPaddle;
                        config.pinRightPaddle = tmp;
                        configChanged = true;
                        Serial.print(F("Pins swapped: left="));
                        Serial.print(config.pinLeftPaddle);
                        Serial.print(F(", right="));
                        Serial.println(config.pinRightPaddle);
                    } else {
                        int spaceIdx = value.indexOf(' ');
                        if (spaceIdx > 0) {
                            String side   = value.substring(0, spaceIdx);
                            int    pinNum = value.substring(spaceIdx + 1).toInt();
                            if (pinNum < MIN_PIN || pinNum > MAX_PIN) {
                                Serial.print(F("Error: valid pins are "));
                                Serial.print(MIN_PIN);
                                Serial.print(F("-"));
                                Serial.println(MAX_PIN);
                            } else if (side.equalsIgnoreCase("left")) {
                                config.pinLeftPaddle = (uint8_t)pinNum;
                                configChanged = true;
                                Serial.print(F("Left paddle pin set to: "));
                                Serial.println(pinNum);
                            } else if (side.equalsIgnoreCase("right")) {
                                config.pinRightPaddle = (uint8_t)pinNum;
                                configChanged = true;
                                Serial.print(F("Right paddle pin set to: "));
                                Serial.println(pinNum);
                            } else {
                                Serial.println(F("Usage: set pin left <n> | set pin right <n> | set pin swap"));
                            }
                        } else {
                            Serial.println(F("Usage: set pin left <n> | set pin right <n> | set pin swap"));
                        }
                    }

                } else if (param == "reverse") {
                    int rev = value.toInt();
                    config.leftPaddleReversed = (rev != 0);
                    configChanged = true;
                    Serial.print(F("Paddle reversed: "));
                    Serial.println(config.leftPaddleReversed ? "Yes" : "No");
                    
                } else if (param == "audio") {
                    int en = value.toInt();
                    config.audioModuleEnabled = (en != 0);
                    config.sidetoneEnabled = (en != 0);
                    configChanged = true;
                    Serial.print(F("Audio module: "));
                    Serial.println(config.audioModuleEnabled ? "Enabled" : "Disabled");
                    
                } else if (param == "freq" || param == "frequency") {
                    int freq = value.toInt();
                    if (freq >= 400 && freq <= 1000) {
                        config.sidetoneFrequency = freq;
                        configChanged = true;
                        Serial.print(F("Audio frequency set to: "));
                        Serial.print(freq);
                        Serial.println(F(" Hz"));
                    } else {
                        Serial.println(F("Error: Frequency must be 400-1000 Hz"));
                    }
                    
                } else if (param == "volume") {
                    int vol = value.toInt();
                    if (vol >= 0 && vol <= 100) {
                        config.sidetoneVolume = vol;
                        configChanged = true;
                        Serial.print(F("Audio volume set to: "));
                        Serial.print(vol);
                        Serial.println(F("%"));
                    } else {
                        Serial.println(F("Error: Volume must be 0-100%"));
                    }
                    
                } else if (param == "led") {
                    int en = value.toInt();
                    config.ledModuleEnabled = (en != 0);
                    config.ledEnabled = (en != 0);
                    configChanged = true;
                    Serial.print(F("LED module: "));
                    Serial.println(config.ledModuleEnabled ? "Enabled" : "Disabled");
                    
                } else {
                    Serial.print(F("Error: Unknown parameter: "));
                    Serial.println(param);
                    Serial.println(F("Type 'help' for available parameters."));
                }
                
                // Update all modules with new configuration
                if (configChanged) {
                    const bool shouldRearmInputGuard = (param == "pin")
                        || (param == "reverse")
                        || (param == "mode");
                    applyRuntimeConfig(shouldRearmInputGuard);
                }
                
            } else {
                Serial.println(F("Error: Invalid syntax. Use: set <parameter> <value>"));
                Serial.println(F("Type 'help' for available parameters."));
            }
            
        } else if (cmd.equalsIgnoreCase("save")) {
            Serial.println(F("Saving configuration to flash..."));
            if (configStorage.saveConfig(&config)) {
                Serial.println(F("✓ Configuration saved successfully!"));
                Serial.println(F("Settings will be restored on next power-up."));
            } else {
                Serial.println(F("✗ ERROR: Failed to save configuration"));
            }
            
        } else if (cmd.equalsIgnoreCase("erase")) {
            Serial.println(F("Erasing stored configuration..."));
            configStorage.eraseConfig();
            Serial.println(F("✓ Configuration erased from flash"));
            Serial.println(F("Default configuration will be used on next restart."));
            Serial.println(F("Type 'reset' to load defaults now."));

        } else if (cmd.startsWith("profile ")) {
            String sub = cmd.substring(8);
            sub.trim();

            if (sub.equalsIgnoreCase("list")) {
                Serial.println(F("\n=== Profiles ==="));
                configStorage.listProfiles(Serial);
                Serial.println();

            } else if (sub.startsWith("save ")) {
                String name = sub.substring(5);
                name.trim();
                if (name.length() == 0 || name.length() >= PROFILE_NAME_LEN) {
                    Serial.println(F("Error: Name must be 1-15 characters"));
                } else if (configStorage.saveProfile(name.c_str(), &config)) {
                    Serial.print(F("\u2713 Profile saved: "));
                    Serial.println(name);
                } else {
                    Serial.println(F("\u2717 Error: could not save profile (all 8 slots full?)"));
                }

            } else if (sub.startsWith("load ")) {
                String name = sub.substring(5);
                name.trim();
                if (configStorage.loadProfile(name.c_str(), &config)) {
                    applyRuntimeConfig(true);
                    Serial.print(F("\u2713 Profile loaded: "));
                    Serial.println(name);
                } else {
                    Serial.print(F("\u2717 Error: profile not found: "));
                    Serial.println(name);
                }

            } else if (sub.startsWith("delete ")) {
                String name = sub.substring(7);
                name.trim();
                if (configStorage.deleteProfile(name.c_str())) {
                    Serial.print(F("\u2713 Profile deleted: "));
                    Serial.println(name);
                } else {
                    Serial.print(F("\u2717 Error: profile not found: "));
                    Serial.println(name);
                }

            } else {
                Serial.println(F("Usage: profile list | save <name> | load <name> | delete <name>"));
            }

        } else if (cmd.equalsIgnoreCase("getconfig")) {
            // Machine-readable variant used by the web configurator — emits only the KB1 line
            Serial.println(configStorage.exportConfig(&config));

        } else if (cmd.equalsIgnoreCase("export")) {
            Serial.println(F("\n=== Export Config ==="));
            Serial.println(F("Copy this string to share or backup your config:"));
            Serial.println(configStorage.exportConfig(&config));
            Serial.println(F("Use 'import <string>' to restore it."));
            Serial.println();

        } else if (cmd.startsWith("import ")) {
            String importStr = cmd.substring(7);
            importStr.trim();
            CWBridgeConfig importedConfig;
            if (configStorage.importConfig(importStr, &importedConfig)) {
                config = importedConfig;
                applyRuntimeConfig(true);
                Serial.println(F("\u2713 Config imported successfully!"));
                Serial.println(F("Type 'save' to persist it to flash."));
            } else {
                Serial.println(F("\u2717 Error: invalid or corrupt import string"));
                Serial.println(F("Check the string and try again."));
            }

        } else if (cmd.length() > 0) {
            Serial.print(F("Unknown command: "));
            Serial.println(cmd);
            Serial.println(F("Type 'help' for available commands."));
        }
    }
}

// ============================================================================
// Arduino Setup
// ============================================================================

void setup() {
    // Initialize serial communication for debugging and configuration
    Serial.begin(115200);
    rearmInputStartupGuard();
    while (!Serial && millis() < 3000) {
        ; // Wait for serial port to connect (max 3 seconds)
    }
    
    Serial.println(F("\n========================================"));
    Serial.println(F("  CWBridge - USB HID Morse Interface"));
    Serial.print(F("  Version: "));
    Serial.println(F(CWBRIDGE_VERSION));
    Serial.println(F("========================================\n"));
    
    // Initialize configuration storage
    Serial.println(F("Initializing configuration storage..."));
    if (!configStorage.begin()) {
        Serial.println(F("  [ERROR] Failed to initialize flash storage"));
    } else {
        Serial.println(F("  [OK] Flash storage initialized"));
    }
    
    // Load configuration from flash storage
    Serial.println(F("Loading configuration..."));
    if (configStorage.loadConfig(&config)) {
        Serial.println(F("  [OK] Configuration loaded from flash"));
    } else {
        Serial.println(F("  [INFO] Using default configuration"));
    }
    
    // Register all modules
    // The order matters - HID module should be first for primary functionality
    registerModule(&hidModule);
    registerModule(&ledModule);
    registerModule(&audioModule);
    
    // Initialize input handler
    Serial.println(F("Initializing input handler..."));
    inputHandler.begin(&config);
    Serial.println(F("  [OK] Input Handler"));

    // Initialize iambic keyer
    iambicKeyer.begin(&inputHandler, &config, broadcastEvent);
    Serial.println(F("  [OK] Iambic Keyer"));
    
    // Initialize all modules
    initializeModules();
    
    Serial.println(F("\nCWBridge ready!"));
    Serial.println(F("Type 'help' for available commands.\n"));
    
    // Initial status display
    Serial.print(F("Emulation mode: "));
    Serial.println(config.emulationMode == EMULATION_KEYBOARD   ? "Keyboard"   :
                  config.emulationMode == EMULATION_MOUSE      ? "Mouse"      :
                  config.emulationMode == EMULATION_MORSE_TEXT ? "Morse text" :
                  config.emulationMode == EMULATION_MORSE_DECODE ? "Morse decode" : "Gamepad");
    Serial.print(F("Left paddle key: "));
    printKeyName(config.leftPaddleKey);
    Serial.print(F(", Right paddle key: "));
    printKeyName(config.rightPaddleKey);
    Serial.println();
    Serial.println();
}

// ============================================================================
// Arduino Main Loop
// ============================================================================

void loop() {
    // 1. Update input state (refreshes debounce; paddle reversal is applied here)
    KeyEvent rawEvent = inputHandler.update();

    if (g_inputStartupGuardActive) {
        unsigned long now = millis();
        bool anyPressed = inputHandler.isLeftPressed() || inputHandler.isRightPressed();

        if (now - g_bootStartMs < INPUT_STARTUP_GRACE_MS) {
            rawEvent = EVENT_NONE;
            g_releaseStableSinceMs = 0;
            audioModule.stopTone();
        } else {
            if (anyPressed) {
                rawEvent = EVENT_NONE;
                g_releaseStableSinceMs = 0;
                audioModule.stopTone();
            } else {
                if (g_releaseStableSinceMs == 0) {
                    g_releaseStableSinceMs = now;
                } else if (now - g_releaseStableSinceMs >= INPUT_RELEASE_STABLE_MS) {
                    g_inputStartupGuardActive = false;
                    rawEvent = EVENT_NONE;
                }
            }
        }
    }

    // 2. Route to straight key or iambic keyer
    if (config.keyMode == MODE_STRAIGHT_KEY) {
        // Pass-through: contact closure → keypress, release → key up
        if (rawEvent != EVENT_NONE) broadcastEvent(rawEvent);
    } else {
        // Iambic keyer drives timing; it reads paddle states from inputHandler
        if (!g_inputStartupGuardActive) {
            iambicKeyer.update();
        }
    }

    // 3. Update all modules
    updateModules();

    // 4. Process serial commands
    processSerialCommands();

    delay(1);
}
