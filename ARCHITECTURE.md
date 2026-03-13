# CWBridge Architecture Document

## Project Overview

**CWBridge** is a USB HID interface for morse keys and iambic paddles, running on the Seeeduino XIAO SAMD21. Paddle presses are translated to keyboard, mouse, or morse text events and sent to the host over USB.

## Hardware Platform

### Microcontroller

- **Board**: Seeeduino XIAO SAMD21
- **MCU**: ATSAMD21G18A-MU
- **CPU**: ARM Cortex-M0+ @ 48MHz
- **Flash**: 256KB
- **RAM**: 32KB
- **USB**: Native USB 2.0
- **GPIO**: 11 digital I/O pins
- **ADC**: 10-bit, up to 6 channels
- **PWM**: Multiple channels available
- **Form Factor**: 20x17.5mm

### Physical Connections

#### Primary Morse Key Inputs

- **Pin 1**: Left paddle / Straight key / Dit (default; configurable at runtime)
- **Pin 2**: Right paddle / Dah (default; configurable at runtime)
- **Ground**: Common ground

#### Optional Connections (Future Expansion)

- **Pin 8**: Extra button 1 (mode switch)
- **Pin 9**: Extra button 2 (function key)
- **Pin 10**: Extra button 3 (macro trigger)
- **A0-A3**: Analog inputs for:
  - Rotary encoder
  - Potentiometer (speed/volume/pitch control)
  - Audio input for decoder
- **PWM pins**: Audio sidetone output

### Connector Types

- **Primary**: 3.5mm (1/8") stereo/mono jack
- **Alternative**: 6.35mm (1/4") jack adapter
- **Power/Data**: USB-C

## Core Features

### 1. USB HID Emulation

#### Keyboard Emulation

- Single key press emulation
- Key combinations (Ctrl, Alt, Shift, etc.)
- Configurable key mapping per paddle/key
- Support for:
  - Standard ASCII characters
  - Function keys (F1-F12)
  - Modifier keys
  - Media keys (optional)

#### Mouse Emulation

- Left/right button clicks
- Middle button support
- Optional: Mouse movement patterns
- Configurable button mapping

#### Gamepad/Joystick Emulation (Future)

- Button mapping
- Useful for gaming applications

#### Morse Text Emulation

- Types ITU dot-dash notation characters (`.` and `-`) via keyboard HID
- Letter spacing (gap > 2× dit): inserts a space
- Word spacing (gap > 5× dit): inserts ` / `
- Useful for logging, QSO recording, or CW practice software that accepts text input

### 2. Morse Key Modes

#### Straight Key Mode

- Single contact closure
- Direct through mode
- Configurable debounce timing

#### Iambic Paddle Modes

- **Iambic A**: Basic iambic keying
- **Iambic B**: Adds squeeze keying
- **Ultimatic**: Priority to last paddle pressed
- **Bug Mode**: Right paddle as straight key, left paddle as automatic dit generator

#### Dual Paddle Support

- Independent left/right paddle detection
- Squeeze detection
- Timing-based dit/dah generation

### 3. Keyer Features

#### Speed Control

- WPM (Words Per Minute) setting: 5-60 WPM
- Adjustable via:
  - Web configurator
  - Potentiometer (analog input)
  - Serial commands
- Real-time speed adjustment

#### Timing

- Configurable dit/dah ratio (default 1:3)
- Character spacing
- Word spacing
- Farnsworth spacing support for training

#### Memory Keyer

- Store up to 4-8 message buffers
- Typical uses:
  - CQ calls
  - Contest exchanges
  - Frequent phrases
  - Callsign
- Trigger via button or paddle sequence

### 4. Audio Feedback

#### Sidetone Generator

- DAC-based tone generation (DDS with sine wavetable, TC5 timer interrupt at 24 kHz)
- Configurable parameters:
  - Frequency: 500-900 Hz (default 550 Hz)
  - Volume: 0-100%
  - Waveform: Sine wave
- Output via A0/DAC0 → RC filter → PAM8403 amplifier → 8 Ω speaker (BTL)

#### Audio Control

- Enable/disable via configuration
- Volume control via potentiometer or config
- Pitch adjustment

### 5. Visual Feedback

#### LED Indicators

- **Built-in LED** or external RGB LED
- Status indicators:
  - **Idle**: Slow pulse or off
  - **Active**: Blinks with morse rhythm
  - **Config Mode**: Amber/yellow
  - **Error**: Red flash
  - **Connected**: Green
  
#### LED Patterns

- Morse rhythm visualization
- Speed indicator (color/brightness)
- Mode indicator

### 6. Configuration System

#### Configuration Storage

- **Technology**: FlashStorage_SAMD (emulated EEPROM)
- **Persistence**: Survives power cycles
- **Capacity**: Multiple configuration profiles

#### Configuration Parameters

```cpp
struct CWBridgeConfig {
    // Pin assignments (configurable at runtime)
    uint8_t pinLeftPaddle;        // GPIO pin for left paddle / straight key (default 6)
    uint8_t pinRightPaddle;       // GPIO pin for right paddle (default 7)

    // Key Configuration
    uint8_t keyMode;              // Straight, Iambic A/B, Ultimatic, Bug
    bool leftPaddleReversed;      // Swap paddle functions
    
    // Timing
    uint8_t wpm;                  // 5-60 WPM (default 20)
    uint8_t ditDahRatio;          // Default 3 (1:3)
    uint8_t charSpacing;          // Default 3 dits
    uint8_t wordSpacing;          // Default 7 dits
    uint8_t debounceMs;           // Debounce time (default 5 ms)
    
    // Emulation
    uint8_t emulationMode;        // 0=Keyboard, 1=Mouse, 2=Gamepad, 3=Morse text
    char leftPaddleKey;           // Key code for left paddle / dit (default 'z')
    char rightPaddleKey;          // Key code for right paddle / dah (default 'x')
    uint8_t modifierKeys;         // Ctrl, Alt, Shift flags (bitmap)
    
    // Audio
    bool sidetoneEnabled;
    uint16_t sidetoneFrequency;   // 500-900 Hz (clamped by AudioModule, default 550)
    uint8_t sidetoneVolume;       // 0-100% (default 50)
    
    // LED
    bool ledEnabled;
    uint8_t ledBrightness;        // 0-255 (default 128)

    // Advanced
    bool autoLetterSpace;         // Automatic character spacing
    bool tuneMode;                // Hold for continuous tone

    // Module enable flags
    bool audioModuleEnabled;      // default false
    bool ledModuleEnabled;        // default true
    bool serialModuleEnabled;     // default true
};
```

#### Configuration Methods

##### Web Configurator

- **Access**: Open `web/index.html` directly in Chrome or Edge
- **Technology**: Web Serial API (USB CDC)
- **Interface**: HTML5 web application
- **Features**:
  - Visual parameter adjustment across all settings
  - Single round-trip config read/write via `export`/`import KB1:…`
  - Named profile save/load/delete
  - Raw Transfer tab for backup/restore strings

##### Serial Configuration

- USB CDC Serial port
- AT-style command interface
- Human-readable commands
- JSON configuration export/import

##### Hardware Configuration

- Potentiometer for speed adjustment
- Button combinations for mode switching
- Optional: Rotary encoder with button

### 7. Operating Modes

#### Normal Operation Mode

- Standard morse key input
- USB HID output
- Audio sidetone
- LED feedback

#### Configuration Mode

- Triggered by long key press (>2s) at startup
- LED indicator: Amber
- Waits for web configurator connection
- Exits on short key press or configurator close

#### Test Mode

- Accessible from configurator
- Echo inputs to serial/web interface
- Timing visualization
- Diagnostic information

#### Beacon Mode (Future)

- Automatic message transmission
- Configurable interval
- Useful for testing or CW beacon stations

#### Decoder Mode (Future)

- Listen to morse via audio input
- Convert to text
- Display via serial or web interface

### 8. Training Features (Future Expansion)

#### Character Recognition

- Track sent characters
- Display on serial console
- Speed calculation
- Error detection

#### Training Modes

- **Koch Method**: Progressive character introduction
- **Random Groups**: Practice with 5-character groups
- **Common Words**: Real word practice
- **QSO Simulation**: Practice conversations

#### Performance Metrics

- Current WPM
- Average WPM
- Accuracy percentage
- Session statistics

## Software Architecture

### Implemented Module Structure

The code is structured as follows:

```text
cwbridge/
├── include/
│   ├── Config.h              # Configuration structures and constants
│   ├── ModuleInterface.h     # Base interface for all modules
│   ├── InputHandler.h        # Paddle/key detection
│   ├── HIDModule.h           # USB HID emulation (done)
│   ├── AudioModule.h         # Audio feedback module (done)
│   └── LEDModule.h           # LED feedback module (done)
├── src/
│   ├── main.cpp              # Main program with module manager
│   ├── InputHandler.cpp      # Input detection implementation
│   ├── HIDModule.cpp         # HID emulation implementation (done)
│   ├── AudioModule.cpp       # Audio module (DAC/DDS, TC5 ISR)
│   └── LEDModule.cpp         # LED module (element blink + idle breathing)
└── platformio.ini            # Build configuration

```

### System Architecture

The following diagram shows the complete system architecture with the module manager, configuration system, and module interactions:

```mermaid
graph TB
    subgraph MainApp["main.cpp - Module Manager"]
        Setup["setup()<br/>- Initialize configuration<br/>- Register modules<br/>- Initialize InputHandler<br/>- Call module.begin()"]
        Loop["loop()<br/>1. event = inputHandler.update()<br/>2. broadcastEvent(event)<br/>3. updateModules()<br/>4. processSerialCommands()"]
        Setup --> Loop
    end
    
    MainApp --> Config[CWBridgeConfig<br/>Central Configuration<br/>---<br/>keyMode, wpm<br/>emulationMode<br/>paddle key mapping<br/>module enable flags<br/>audio/LED parameters]
    
    Config --> InputHandler
    Config --> Modules
    Config --> Serial
    
    subgraph InputHandler["InputHandler"]
        Pin1[Pin 1 - Left Paddle]
        Pin2[Pin 2 - Right Paddle]
        Pin1 --> Debounce[Debounce]
        Pin2 --> Debounce
        Debounce --> EdgeDetect[Edge Detection]
        EdgeDetect --> KeyEvent[KeyEvent Generator]
    end
    
    subgraph Modules["Modules"]
        HID["HID Module (done)"]
        LED["LED Module (done)"]
        Audio["Audio Module (partial)"]
        Future["Future Module (planned)"]
    end
    
    subgraph Serial["Serial Interface"]
        Cmd1[Commands:]
        Cmd2[status / help]
        Cmd3[info / reset]
    end
    
    style HID fill:#90EE90
    style LED fill:#FFE4B5
    style Audio fill:#FFE4B5
    style Future fill:#E0E0E0
```

**Status legend:** [done] = working · [partial] = structure ready, not yet functional · [planned] = not yet started

- [partial] — structure ready, not yet functional
- [planned] — not yet started

### Module Interface Architecture

All modules implement a common interface:

```mermaid
classDiagram
    class ModuleInterface {
        <<abstract>>
        #bool _enabled
        #CWBridgeConfig* _config
        +begin(config)* bool
        +update()* void
        +handleEvent(KeyEvent)* void
        +onConfigUpdate(config)* void
        +setEnabled(bool) void
        +isEnabled() bool
        +getName()* const char*
    }
    
    class HIDModule {
        -bool _leftKeyPressed
        -bool _rightKeyPressed
        -unsigned long _lastEventTime
        +begin(config) bool
        +update() void
        +handleEvent(KeyEvent) void
        +onConfigUpdate(config) void
        +getName() const char*
        -handleKeyboardEvent(event) void
        -handleMouseEvent(event) void
        -pressKey(char) void
        -releaseKey(char) void
    }
    
    class AudioModule {
        -bool _toneActive
        -uint16_t _currentFrequency
        -uint8_t _currentVolume
        -uint8_t _pwmPin
        +begin(config) bool
        +update() void
        +handleEvent(KeyEvent) void
        +onConfigUpdate(config) void
        +getName() const char*
        +startTone() void
        +stopTone() void
        +setFrequency(freq) void
        +setVolume(vol) void
        -initPWM() void
        -updatePWM() void
    }
    
    class LEDModule {
        -LEDPattern _currentPattern
        -uint8_t _brightness
        -bool _ledState
        -unsigned long _lastUpdate
        +begin(config) bool
        +update() void
        +handleEvent(KeyEvent) void
        +onConfigUpdate(config) void
        +getName() const char*
        +setPattern(pattern) void
        +setBrightness(brightness) void
        +setColor(r, g, b) void
        -updatePattern() void
        -setLEDState(bool) void
    }
    
    ModuleInterface <|-- HIDModule : implements
    ModuleInterface <|-- AudioModule : implements
    ModuleInterface <|-- LEDModule : implements
    
    note for HIDModule "Fully implemented\nKeyboard & Mouse emulation"
    note for AudioModule "Skeleton - ready for PWM sidetone"
    note for LEDModule "Done - element blink + idle breathing"
```

### Event Flow

Paddle presses generate events that are broadcast to all enabled modules:

```mermaid
sequenceDiagram
    participant HW as Hardware Input<br/>(Paddle)
    participant IH as InputHandler<br/>(Debounce)
    participant MM as Module Manager<br/>(main.cpp)
    participant HID as HID Module
    participant LED as LED Module
    participant Audio as Audio Module
    participant USB as USB HID Device

    HW->>IH: Paddle Press (Pin LOW)
    IH->>IH: Debounce Check
    IH->>MM: KeyEvent (LEFT_PRESS)
    
    Note over MM: broadcastEvent()
    
    par Broadcast to all modules
        MM->>HID: handleEvent(LEFT_PRESS)
        MM->>LED: handleEvent(LEFT_PRESS)
        MM->>Audio: handleEvent(LEFT_PRESS)
    end
    
    HID->>HID: Press 'z' key
    HID->>USB: Send Key Press
    
    LED->>LED: Turn LED ON
    
    Audio->>Audio: Start Tone<br/>(if enabled)
    
    Note over USB: Key 'z' registered<br/>in operating system
```

### Data Flow Through Components

```mermaid
flowchart LR
    subgraph Hardware
        P1[Pin 1<br/>Left Paddle]
        P2[Pin 2<br/>Right Paddle]
        P3[GND]
    end
    
    subgraph Input["InputHandler"]
        DB[Debouncing<br/>5ms default]
        ED[Edge Detection]
        EG[Event Generator]
        P1 --> DB
        P2 --> DB
        DB --> ED
        ED --> EG
    end
    
    subgraph Config["CWBridgeConfig"]
        KM[keyMode]
        WPM[wpm]
        EM[emulationMode]
        KC[key codes]
        ME[module enables]
    end
    
    subgraph ModMgr["Module Manager"]
        BE[broadcastEvent]
        UM[updateModules]
    end
    
    EG -->|KeyEvent| BE
    Config -.->|config ptr| Input
    Config -.->|config ptr| ModMgr
    
    BE --> HID[HID Module]
    BE --> LED[LED Module]
    BE --> AUD[Audio Module]
    
    UM --> HID
    UM --> LED
    UM --> AUD
    
    HID -->|Key Press| USB[USB HID<br/>Interface]
    LED -->|Control| LEDOUT[LED Output]
    AUD -->|PWM| SPKR[Speaker/Piezo]
    
    style HID fill:#90EE90
    style LED fill:#FFE4B5
    style AUD fill:#FFE4B5
    style USB fill:#87CEEB
```

### Module Lifecycle

Module lifecycle:

```mermaid
stateDiagram-v2
    [*] --> Registered: registerModule()
    Registered --> Initializing: begin(config)
    Initializing --> Disabled: moduleEnabled = false
    Initializing --> Enabled: Initialization Success
    Initializing --> Error: Initialization Failed
    
    Enabled --> Disabled: setEnabled(false)
    Disabled --> Enabled: setEnabled(true)
    
    state Enabled {
        [*] --> Idle
        Idle --> Processing: handleEvent()
        Processing --> Idle: event handled
        Idle --> Updating: update() called
        Updating --> Idle: update complete
    }
    
    Enabled --> Reconfiguring: onConfigUpdate()
    Reconfiguring --> Enabled: config applied
    
    Disabled --> [*]: destroy
    Error --> [*]: destroy
```

### Adding New Modules

To add a new module:

```mermaid
flowchart TD
    Start([Add New Module]) --> Step1[1. Create MyModule.h/.cpp<br/>extends ModuleInterface]
    Step1 --> Step2[2. Implement required methods:<br/>begin, update, handleEvent,<br/>onConfigUpdate, getName]
    Step2 --> Step3[3. Add parameters to<br/>Config.h struct]
    Step3 --> Step4[4. Update DEFAULT_CONFIG<br/>in Config.h]
    Step4 --> Step5[5. Include MyModule.h<br/>in main.cpp]
    Step5 --> Step6[6. Create instance:<br/>MyModule myModule]
    Step6 --> Step7["7. Register in setup():<br/>registerModule(&myModule)"]
    Step7 --> Done([Module active])
    
    Done --> Auto1[Automatically receives events]
    Done --> Auto2[Automatically gets updates]
    Done --> Auto3[Configuration managed]
    
    style Start fill:#87CEEB
    style Done fill:#90EE90
    style Auto1 fill:#FFFACD
    style Auto2 fill:#FFFACD
    style Auto3 fill:#FFFACD
```

### State Machine

```text
┌─────────────┐
│   STARTUP   │
└──────┬──────┘
       │
       ├──[Power on]──────> NORMAL_MODE
       │                        │
       │                        ├──> INPUT_HANDLER
       │                        ├──> MODULE_MANAGER
       │                        ├──> USB_HID
       │                        └──> FEEDBACK
       │
       └──[Future: Long press]──> CONFIG_MODE
                                    │
                                    ├──> WEB_INTERFACE
                                    ├──> PARAMETER_UPDATE
                                    └──[Exit]──> NORMAL_MODE
```

## Current Implementation Status

### Implemented

#### HID Module (USB HID Emulation)

- Keyboard emulation with configurable key mapping
- Mouse emulation (left/right button clicks)
- Modifier key support (Ctrl, Alt, Shift, GUI)
- Event-driven architecture
- Runtime enable/disable

#### Input Handler

- Hardware debouncing (configurable, default 5ms)
- Edge detection for press/release events
- Paddle reversal support
- Pull-up resistor configuration
- Event generation (LEFT_PRESS, RIGHT_PRESS, BOTH_PRESS, etc.)

#### Flash Storage

- Configuration persistence using FlashStorage_SAMD
- Automatic load on startup
- Manual save/erase via serial command
- Checksum validation for data integrity
- Magic number verification

#### Named Profiles

- 8 profile slots stored in flash
- Save/load/delete via serial commands and web configurator
- Profile names up to 15 characters

#### Web Configurator (status section)

- `web/index.html` — open directly in Chrome/Edge, no server needed
- Reads all settings in one `export` round-trip (24-byte Base64url+CRC16 string)
- Writes all settings in one `import KB1:…` + `save` round-trip
- Tabs: Overview, Keys, Timing, Hardware, Audio, LED, Profiles, Transfer

#### Module Manager

- Event broadcasting to all modules
- Configuration propagation
- Module registration system
- Serial command interface (30+ commands: status, help, info, reset, save, erase, export, import, set ..., profile ...)

#### Configuration System

- Centralized `CWBridgeConfig` structure
- Default configuration values
- Module enable/disable flags
- Parameter management for all modules

### Partial Implementation

#### Audio Module

- Module structure complete
- Event handling prepared
- PWM initialization stubs ready
- Frequency and volume control methods defined
- Ready for `tone()` or timer-based PWM implementation

#### LED Module

- Module structure complete
- Pattern system defined (idle, active, error, config)
- Event handling prepared
- Brightness control methods defined
- Ready for PWM dimming and pattern implementation

### Planned Features

- **Memory Keyer**: Message storage and playback
- **Training Modes**: Koch method, random groups
- **Morse Decoder**: Audio input to text conversion
- **Additional Buttons**: Mode switching, macro triggers
- **Potentiometer Input**: Speed/volume/pitch adjustment

### Timing Constraints

#### Critical Timing (Interrupt-driven)

- Key input sampling: 1ms intervals
- Debounce: 5-10ms
- Dit timing at 60 WPM: ~20ms

#### Non-Critical (Main loop)

- LED updates: 20-50ms
- Serial communication: As needed
- Configuration saves: On-demand

## Communication Protocols

### USB Endpoints

#### HID Keyboard/Mouse (Endpoint 1)

- Standard USB HID protocol
- No drivers needed (OS native support)
- Interrupt transfer

#### CDC Serial (Endpoint 2)

- USB CDC ACM protocol
- Virtual COM port
- Bulk transfer
- Baud rate: Virtual (USB speed)

#### Web Serial (via CDC Endpoint 2)

- Web Serial API (Chrome/Edge 89+)
- Shares the CDC virtual COM port with the serial console
- Used by the web configurator (`web/index.html`)
- No special drivers or WebUSB implementation needed

### Serial Command Protocol

#### Command Format

```text
<command> [parameter] [value]
```

#### Configuration Commands

| Command | Parameters | Description | Example |
|---------|-----------|-------------|---------|
| `set mode` | 0-4 | Key mode (0=Straight, 1=Iambic A, 2=Iambic B, 3=Ultimatic, 4=Bug) | `set mode 2` |
| `set emulation` | k\|m | Emulation mode (k=Keyboard, m=Mouse) | `set emulation k` |
| `set key` | char/`space` | Straight key (sets both paddles) | `set key z` |
| `set leftkey` | char/`space` | Left paddle key mapping | `set leftkey a` |
| `set rightkey` | char/`space` | Right paddle key mapping | `set rightkey s` |
| `set wpm` | 5-60 | Words per minute | `set wpm 25` |
| `set debounce` | 1-50 | Debounce time in milliseconds | `set debounce 10` |
| `set reverse` | 0\|1 | Reverse paddle mapping | `set reverse 1` |
| `set audio` | 0\|1 | Enable/disable audio module | `set audio 1` |
| `set freq` | 500-900 | Audio frequency in Hz | `set freq 700` |
| `set volume` | 0-100 | Audio volume percentage | `set volume 80` |
| `set led` | 0\|1 | Enable/disable LED module | `set led 1` |
| `set sidetone` | 0\|1 | Enable/disable sidetone | `set sidetone 1` |
| `set audiomodule` | 0\|1 | Enable/disable audio module | `set audiomodule 1` |
| `set ledmodule` | 0\|1 | Enable/disable LED module | `set ledmodule 1` |
| `set pin left` | 0-10 | Left paddle GPIO pin | `set pin left 6` |
| `set pin right` | 0-10 | Right paddle GPIO pin | `set pin right 7` |
| `set pin swap` | — | Swap left and right paddle pins | `set pin swap` |

#### Profile Commands

| Command | Parameters | Description | Example |
|---------|-----------|-------------|----------|
| `profile save` | name | Save current config to named profile | `profile save contest` |
| `profile load` | name | Load and apply a named profile | `profile load contest` |
| `profile delete` | name | Delete a named profile | `profile delete contest` |
| `profile list` | — | List all saved profiles | `profile list` |

#### Transfer Commands

| Command | Description |
|---------|-------------|
| `export` | Emit current config as `KB1:<base64url>:<crc16>` string |
| `import KB1:…` | Load config from a `KB1:` string and apply it (verifies CRC) |

#### Information Commands

| Command | Description | Output |
|---------|-------------|--------|
| `status` | Show complete configuration | Detailed status |
| `help` | Show available commands | Command list |
| `info` | Show device information | Hardware info |

#### System Commands

| Command | Description |
|---------|-------------|
| `reset` | Reset to default configuration |
| `save` | Save configuration to flash |
| `erase` | Erase saved configuration from flash |

#### Example Session

```text
> help
=== CWBridge Commands ===
Configuration:
  set mode <0-4>       - Key mode
  set emulation <k|m>  - Emulation
  ...

> set leftkey z
Left paddle key set to: 'z'

> set rightkey x
Right paddle key set to: 'x'

> set wpm 25
WPM set to: 25 (dit = 48 ms)

> status
=== CWBridge Status ===
Key Mode: Iambic B
Emulation: Keyboard
Left Paddle Key: 'z', Right Paddle Key: 'x'
WPM: 25 (dit = 48 ms)
...

> save
Configuration saved.
Settings will be restored on next power-up.
```

#### Response Format

```text
Success: <confirmation message>
Error: <error description>
```

### Web Interface Protocol

The web configurator uses the same USB CDC serial port as the command console. All configuration is exchanged as a compact binary-encoded string — one command per direction.

#### Export (device → browser)

```text
export
```

Device responds with a single line:

```text
KB1:<32-char Base64url>:<4-char CRC16-CCITT hex>
```

This encodes all 24 bytes of `CWBridgeConfig` in Base64url (URL-safe, no padding). The browser decodes the bytes with a `DataView` and populates every form field in one shot.

#### Import (browser → device)

```text
import KB1:<32-char Base64url>:<4-char CRC16-CCITT hex>
save
```

The browser encodes the form values back into the same 24-byte layout, computes the CRC16, and sends the `import` command. The device verifies the CRC before applying. A `save` command follows to persist to flash.

## Power Considerations

### Power Consumption

- **Active**: ~50-100mA @ 5V
- **Idle**: ~20-30mA
- **Config Mode**: ~60-120mA

### Power Budget (USB 2.0: 500mA max)

- SAMD21 core: ~30mA
- USB communication: ~10mA
- LED: ~20mA (if RGB)
- Audio amplifier: ~50mA (if external)
- **Total**: ~110mA (well within limit)

## Development Priorities

### Phase 1: Core Functionality (complete)

- [x] Basic straight key input
- [x] USB HID keyboard emulation
- [x] USB HID mouse emulation
- [x] Flash configuration storage (save/load/erase)
- [x] Serial command interface (30+ commands)
- [x] Modular event-driven architecture

### Phase 2: Enhanced Keyer

- [x] Iambic keyer (Iambic A/B, Ultimatic, Bug, squeeze memory)
- [x] Adjustable WPM (via `set wpm`)
- [x] Debounce tuning (via `set debounce`)
- [x] LED feedback (element blink + idle breathing)
- [x] Multiple key mapping options (incl. `set key` for straight key)

### Phase 3: Advanced Features

- [ ] Memory keyer
- [x] Multiple configuration profiles (8 named slots)
- [x] Web configurator (`web/index.html`)
- [ ] Potentiometer control
- [ ] Additional buttons
- [x] Mouse emulation mode

### Phase 4: Training Features

- [ ] Character recognition
- [ ] Training modes
- [ ] Performance metrics
- [ ] Koch method support

### Phase 5: Future Expansion

- [ ] Morse decoder
- [ ] Beacon mode
- [ ] Contest logger integration
- [ ] Wireless connectivity (if using XIAO with WiFi/BLE variant)

## Compatibility

### Operating Systems

- Windows 10/11
- macOS 10.14+
- Linux (kernel 4.0+)
- ChromeOS
- iOS 13+ (USB HID via USB-C or adapter; web configurator not supported)
- Android 3.1+ (USB HID via USB host mode; web configurator not supported)

### Browsers (for Web Configurator)

Requires **Web Serial API** support:

- Chrome/Chromium 89+
- Edge 89+
- Opera 75+
- Firefox — no Web Serial API support
- Safari — no Web Serial API support

### Applications

- LCWO (Learn CW Online)
- PCWFistCheck
- vband
- Vail
- morsecode.me
- MorseMania
- Any application accepting keyboard/mouse input

## Security Considerations

- Device runs as standard USB HID (no elevated privileges)
- No firmware signature validation (Arduino bootloader)
- Configuration stored in plain text (not security-critical)
- Web Serial API requires explicit user permission per connection (browser dialog)
- No network connectivity (unless using WiFi-enabled XIAO variant)

## Known Limitations

- No USB Audio Class support (SAMD21 limitation)
- Web Serial API not available in Firefox/Safari (use Chrome or Edge)
- Limited RAM for complex decoder algorithms
- Single instance per USB port
- 10-bit ADC resolution (vs 12-bit on some MCUs)

## Future Hardware Variants

### XIAO ESP32-C3 (WiFi/BLE)

The ESP32-C3 has a USB Serial/JTAG peripheral (CDC only), not USB OTG. Native USB HID
is not possible on this chip. HID would run over BLE HID instead.

- BLE HID for wireless operation
- Wi-Fi for OTA updates and networked CW
- Browser-based configuration over Wi-Fi (no cable needed)

### XIAO ESP32-S3 (WiFi/BLE + USB HID)

The ESP32-S3 has native USB OTG Full Speed, so USB HID works directly — unlike the C3.
Combined with Wi-Fi and BLE it is the most capable option in the XIAO line.

- USB HID (wired, same as current SAMD21)
- BLE HID for wireless operation
- Wi-Fi for OTA updates and web configuration over the network
- Higher compute power for on-device morse decode

### XIAO RP2040

The RP2040 has native USB OTG with full TinyUSB HID support — a direct drop-in
replacement for the SAMD21 firmware path.

- Dual-core (133 MHz), more headroom for complex keyer algorithms
- PIO state machines useful for precise timing
- Slightly lower cost than SAMD21

### XIAO nRF52840 (BLE + USB)

The nRF52840 has both native USB 2.0 Full Speed (HID) and BLE 5.0 (BLE HID),
making it the most flexible option.

- USB HID (wired, same as current SAMD21)
- BLE HID for wireless operation with PC, tablet, or phone
- Onboard LiPo charging for battery-powered use

## References

- [Seeeduino XIAO Documentation](https://wiki.seeedstudio.com/Seeeduino-XIAO/)
- [USB HID Specification](https://www.usb.org/hid)
- [Web Serial API](https://wicg.github.io/serial/)
- [International Morse Code](https://en.wikipedia.org/wiki/Morse_code)
- [Iambic Keyer Standards](http://www.ka5wss.com/iambic.html)

---

**Document Version**: 1.0
**Last Updated**: March 1, 2026
**Author**: [PD2UM](https://codeberg.org/pd2um)
**License**: MIT License
