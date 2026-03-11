# CWBridge Configuration Guide

This guide explains the different ways to configure CWBridge.

## Configuration Methods

### 1. Runtime Configuration via Serial (Recommended)

The easiest way to configure CWBridge is through the serial interface at runtime. Changes take effect immediately without recompiling.

**Connect:**

```bash
platformio device monitor
# Or use any serial terminal at 115200 baud
```

**View Current Configuration:**

```text
> status

=== CWBridge Status ===
Key Mode: Iambic B
Emulation: Keyboard
Left Paddle Key: 'z', Right Paddle Key: 'x'
Modifiers: None
WPM: 20 (dit = 60 ms)
Debounce: 5 ms
Paddle Reversed: No

Audio:
  Enabled: No
  Frequency: 600 Hz
  Volume: 50%

LED:
  Enabled: Yes
  Brightness: 128

Modules:
  HID: Enabled
  LED: Enabled
  Audio: Disabled
```text

### 2. Common Configuration Scenarios

#### Gaming Setup (WASD)

Perfect for games that use W/S or A/D for controls:

```text
set leftkey w
set rightkey s
set emulation k
set debounce 5
status
```

#### Morse Training (Z/X)

Standard setup for morse code training websites:

```text
set leftkey z
set rightkey x
set emulation k
set wpm 20
status
```

#### Mouse Click Training

Use paddles as mouse buttons:

```text
set emulation m
status
```

#### Morse Text Output

Type dot-dash notation into any text field — useful for logging QSOs or CW notation:

```text
set emulation t
set wpm 20
status
```

#### Morse Decode Output

Let CWBridge decode the Morse timing itself and type translated characters and spaces:

```text
set emulation d
set wpm 20
status
```

#### Contest/Fast CW

High-speed CW with reduced debounce:

```text
set wpm 35
set debounce 3
set leftkey [
set rightkey ]
status
```

#### With Audio Feedback

When audio module is implemented:

```text
set audio 1
set freq 700
set volume 75
set wpm 20
status
```

### 3. Parameter Reference

#### Key Mode (set mode)

- `0` - **Straight Key**: Single input, no timing
- `1` - **Iambic A**: Basic iambic keying
- `2` - **Iambic B**: Iambic A + squeeze memory (default)
- `3` - **Ultimatic**: Last-paddle-pressed wins when both held
- `4` - **Bug**: Automatic dits on left, manual dah on right

#### Emulation Mode (set emulation)

- `k` or `keyboard` - **Keyboard Mode**: Paddles generate keystrokes
- `m` or `mouse` - **Mouse Mode**: Paddles act as mouse buttons
- `t` or `morsetext` - **Morse Text Mode**: Types ITU dot-dash notation (`.` `-` ` ` `/`)
- `d` or `morsedecode` - **Morse Decode Mode**: Decodes Morse timing and types translated characters and spaces
- `g` or `gamepad` - **Gamepad Mode**: (planned)

#### Paddle Keys (set leftkey / set rightkey)

Any single ASCII character:

- Letters: `a-z`, `A-Z`
- Numbers: `0-9`
- Symbols: `[`, `]`, `-`, `=`, etc.
- Space: (use spacebar character)

**Common Mappings:**

- `z` / `x` - Default, common for morse training
- `[` / `]` - Popular in contest logging
- `a` / `s` - Gaming alternative
- `.` / `/` - Period and slash

#### WPM (Words Per Minute)

Range: 5-60 WPM

Calculates dit duration automatically:

- 20 WPM = 60ms dit
- 25 WPM = 48ms dit
- 30 WPM = 40ms dit

Used for iambic keyer timing.

#### Debounce Time

Range: 1-50 milliseconds

Recommended values:

- **3-5ms**: Electronic keys, good paddles
- **5-10ms**: Standard mechanical keys (default: 5ms)
- **10-20ms**: Older or bouncy keys
- **20-50ms**: Very bouncy/poor contacts

If you experience:

- **Double triggers**: Increase debounce
- **Missed inputs**: Decrease debounce

#### Paddle Reverse

- `0` - Normal (left=dit, right=dah)
- `1` - Reversed (left=dah, right=dit)

Useful if your paddle is wired backwards or you prefer reversed operation.

#### Audio settings (on-device)

These control the on-device audio module (DAC sidetone on XIAO A0/DAC0).
The desktop companion in `sidetone/` is optional.

**Enable Audio (set audio):**

- `0` - Disabled (default)
- `1` - Enabled

**Frequency (set freq):**

- Runtime range: 500-900 Hz
- Default: 550 Hz
- Common: 600-800 Hz for morse sidetone

**Volume (set volume):**

- Range: 0-100%
- Default: 50%
- 0 = muted, 100 = maximum

#### LED Settings

**Enable LED (set led):**

- `0` - Disabled
- `1` - Enabled (default)

Built-in LED blinks with paddle activity.

### 4. Compile-Time Defaults (Config.h)

For permanent changes, edit `include/Config.h`:

```cpp
const CWBridgeConfig DEFAULT_CONFIG = {
    .keyMode = MODE_IAMBIC_B,
    .leftPaddleReversed = false,
    
    .wpm = 20,                      // Change default WPM
    .ditDahRatio = 3,
    .charSpacing = 3,
    .wordSpacing = 7,
    .debounceMs = 5,                // Change default debounce
    
    .emulationMode = EMULATION_KEYBOARD,
    .leftPaddleKey = 'z',           // Change left paddle key
    .rightPaddleKey = 'x',          // Change right paddle key
    .modifierKeys = 0,
    
    .sidetoneEnabled = true,
    .sidetoneFrequency = 550,
    .sidetoneVolume = 50,
    
    .ledEnabled = true,
    .ledBrightness = 128,
    
    .autoLetterSpace = true,
    .tuneMode = false,
    
    .audioModuleEnabled = false,
    .ledModuleEnabled = true,
    .serialModuleEnabled = true
};
```

After changing, recompile and upload:

```bash
platformio run --target upload
```

### 5. Persistent Storage

**Save configuration to flash:**

```bash
set leftkey a
set rightkey s
set wpm 25
set debounce 10
save
```

On next power-up the saved configuration loads automatically.

**Erase saved configuration:**

```bash
erase
```

This returns to compiled defaults on next restart.

**Implementation:** uses FlashStorage_SAMD (emulated EEPROM in flash).
Configuration is validated with a magic number and checksum.

## Configuration Tips

### Flash Storage Best Practices

**When to Save:**

- After finding your preferred key mapping
- After calibrating debounce for your paddle
- When you have a stable configuration you want to keep
- Before unplugging for portable use

**When to Erase:**

- Before trying drastically different settings
- To return to factory defaults
- When troubleshooting issues

**Example Workflow:**

```bash
# Start with defaults
status

# Experiment with settings
set leftkey a
set rightkey s
# Test...

set debounce 8
# Test again...

# Found good settings? Save them!
save

# Power cycle - settings are restored!
# No need to reconfigure
```

### For Morse Code Training

1. Start with default settings (z/x keys, 20 WPM)
2. Adjust debounce if you experience double triggers (try 8–10 ms)
3. Test with [LCWO](https://lcwo.net/) or [morsecode.world](https://morsecode.world/)

### For Gaming

1. Map to game-appropriate keys (WASD, arrow keys, etc.)
2. Test debounce - gaming needs fast response
3. Consider mouse mode for click-based games
4. Keyboard mode for character controls

### For Contest Logging

1. Many use `[` and `]` keys
2. Set higher WPM (25-35)
3. Reduce debounce for fast sending
4. Test with your logging software first

### Troubleshooting Configuration

**Keys not registering:**

```bash
# Check configuration
status

# Verify emulation mode
set emulation k

# Check keys are set
set leftkey z
set rightkey x
```

**Double characters:**

```bash
# Increase debounce
set debounce 10

# Check status
status
```

**Wrong keys being sent:**

```bash
# Verify key mapping
status

# Change if needed
set leftkey z
set rightkey x
```

**Paddles seem backwards:**

```bash
# Reverse paddle mapping
set reverse 1

# Or swap keys
set leftkey x
set rightkey z
```

## Command Quick Reference

```text
status              show all settings
help                show command list

set mode <0-4>      key mode (0=Straight 1=IambicA 2=IambicB 3=Ultimatic 4=Bug)
set emulation <k|m|t|d> keyboard, mouse, morse text, or morse decode
set leftkey <key>   left paddle / dit key
set rightkey <key>  right paddle / dah key
set wpm <5-60>      speed in WPM
set debounce <1-50> debounce window in ms
set reverse <0|1>   swap left/right paddle
set led <0|1>       LED on/off
set pin left <N>    GPIO pin for left/straight key
set pin right <N>   GPIO pin for right paddle
set pin swap        swap left and right pins

reset               reset to compiled defaults
save                save configuration to flash
erase               erase saved configuration
export              export config as KB1 string
```

See the [README](README.md) for a full walkthrough.
