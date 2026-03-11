#include "AudioModule.h"
#include <math.h>

namespace {
// Core ISR work is always required: phase advance, amplitude envelope,
// volume scaling, and a DAC write at the sample rate.
//
// The flags below gate optional quality refinements so the code makes a
// clear distinction between the minimal synthesizer and later smoothing work.
constexpr uint32_t SAMPLE_RATE_HZ = 24000;
#define SIDETONE_USE_INTERPOLATION 1
#define SIDETONE_USE_OUTPUT_FILTER 1
constexpr uint8_t TABLE_BITS = 8;
constexpr uint16_t TABLE_SIZE = 1U << TABLE_BITS;
constexpr uint8_t PHASE_INDEX_SHIFT = 32U - TABLE_BITS;
constexpr uint8_t PHASE_FRAC_BITS = 8;
constexpr uint8_t PHASE_FRAC_SHIFT = PHASE_INDEX_SHIFT - PHASE_FRAC_BITS;
constexpr uint32_t PHASE_FRAC_MASK = (1UL << PHASE_FRAC_BITS) - 1UL;
constexpr uint16_t DAC_MIDPOINT = 512;
constexpr int16_t WAVE_PEAK = 256;
constexpr uint8_t OUTPUT_FILTER_SHIFT = 2;
constexpr uint16_t ENVELOPE_MAX = 32767;
constexpr uint8_t ENVELOPE_RAMP_MS = 4;
constexpr uint16_t ENVELOPE_STEP =
    (ENVELOPE_MAX + ((SAMPLE_RATE_HZ * ENVELOPE_RAMP_MS) / 1000) - 1) /
    ((SAMPLE_RATE_HZ * ENVELOPE_RAMP_MS) / 1000);

volatile uint32_t g_phaseAcc = 0;
volatile uint32_t g_phaseInc = 0;
volatile uint16_t g_envelope = 0;
volatile uint16_t g_envelopeTarget = 0;
volatile uint16_t g_volumeQ15 = 0;
volatile int32_t g_filteredSampleQ8 = static_cast<int32_t>(DAC_MIDPOINT) << 8;
volatile bool g_outputEnabled = false;
bool g_waveTableReady = false;

int16_t g_waveTable[TABLE_SIZE];

inline void syncTC5() {
    while (TC5->COUNT16.STATUS.bit.SYNCBUSY) {}
}

void writeDacSample(uint16_t sample) {
    if (!DAC->STATUS.bit.SYNCBUSY) {
        DAC->DATA.reg = sample & 0x03FF;
    }
}
}  // namespace

extern "C" void TC5_Handler(void);

AudioModule::AudioModule() 
    : _toneActive(false),
      _timerRunning(false),
    _currentFrequency(550),
      _currentVolume(50),
      _dacPin(A0) {
}

bool AudioModule::begin(CWBridgeConfig* config) {
    _config = config;
    
    // Only initialize if audio module is enabled in config
    if (!_config->audioModuleEnabled) {
        _enabled = false;
        return true;  // Not an error, just disabled
    }
    
    _currentFrequency = clampFrequency(_config->sidetoneFrequency);
    _currentVolume = clampVolume(_config->sidetoneVolume);
    
    initDAC();
    if (!initSampleTimer()) {
        _enabled = false;
        return false;
    }
    updateSynthesisState();
    
    _enabled = _config->sidetoneEnabled;
    return true;
}

void AudioModule::update() {
    if (!_enabled) return;
}

void AudioModule::handleEvent(KeyEvent event) {
    if (!_enabled) return;
    
    // Respond to paddle events with audio feedback
    switch (event) {
        case EVENT_LEFT_PRESS:
        case EVENT_RIGHT_PRESS:
        case EVENT_BOTH_PRESS:
            startTone();
            break;
            
        case EVENT_LEFT_RELEASE:
        case EVENT_RIGHT_RELEASE:
        case EVENT_BOTH_RELEASE:
            stopTone();
            break;
            
        default:
            break;
    }
}

void AudioModule::onConfigUpdate(CWBridgeConfig* config) {
    _config = config;
    _currentFrequency = clampFrequency(_config->sidetoneFrequency);
    _currentVolume = clampVolume(_config->sidetoneVolume);
    _enabled = _config->audioModuleEnabled && _config->sidetoneEnabled;

    if (!_enabled) {
        stopTone();
    } else {
        updateSynthesisState();
    }
}

void AudioModule::startTone() {
    if (!_enabled || _toneActive) return;

    _toneActive = true;
    noInterrupts();
    g_outputEnabled = true;
    g_envelopeTarget = ENVELOPE_MAX;
    interrupts();
}

void AudioModule::stopTone() {
    if (!_toneActive) return;

    _toneActive = false;
    noInterrupts();
    g_envelopeTarget = 0;
    interrupts();
}

void AudioModule::setFrequency(uint16_t frequency) {
    _currentFrequency = clampFrequency(frequency);
    updateSynthesisState();
}

void AudioModule::setVolume(uint8_t volume) {
    _currentVolume = clampVolume(volume);
    updateSynthesisState();
}

void AudioModule::initDAC() {
    if (!g_waveTableReady) {
        for (uint16_t i = 0; i < TABLE_SIZE; ++i) {
            const float phase = (2.0f * PI * static_cast<float>(i)) / static_cast<float>(TABLE_SIZE);
            g_waveTable[i] = static_cast<int16_t>(sinf(phase) * static_cast<float>(WAVE_PEAK));
        }
        g_waveTableReady = true;
    }

    analogWriteResolution(10);
    pinMode(_dacPin, OUTPUT);
    analogWrite(_dacPin, DAC_MIDPOINT);
}

bool AudioModule::initSampleTimer() {
    if (_timerRunning) {
        return true;
    }

    PM->APBCMASK.reg |= PM_APBCMASK_TC5;
    GCLK->CLKCTRL.reg =
        GCLK_CLKCTRL_ID(GCM_TC4_TC5) |
        GCLK_CLKCTRL_GEN_GCLK0 |
        GCLK_CLKCTRL_CLKEN;
    while (GCLK->STATUS.bit.SYNCBUSY) {}

    TC5->COUNT16.CTRLA.reg = TC_CTRLA_SWRST;
    syncTC5();

    TC5->COUNT16.CTRLA.reg =
        TC_CTRLA_MODE_COUNT16 |
        TC_CTRLA_WAVEGEN_MFRQ |
        TC_CTRLA_PRESCALER_DIV1 |
        TC_CTRLA_PRESCSYNC_PRESC;
    syncTC5();

    const uint16_t compare = static_cast<uint16_t>((SystemCoreClock / SAMPLE_RATE_HZ) - 1U);
    TC5->COUNT16.CC[0].reg = compare;
    syncTC5();

    TC5->COUNT16.INTENSET.reg = TC_INTENSET_MC0;
    NVIC_ClearPendingIRQ(TC5_IRQn);
    NVIC_SetPriority(TC5_IRQn, 2);
    NVIC_EnableIRQ(TC5_IRQn);

    TC5->COUNT16.CTRLA.bit.ENABLE = 1;
    syncTC5();

    _timerRunning = true;
    return true;
}

void AudioModule::stopSampleTimer() {
    if (!_timerRunning) {
        return;
    }
    TC5->COUNT16.CTRLA.bit.ENABLE = 0;
    syncTC5();
    NVIC_DisableIRQ(TC5_IRQn);
    _timerRunning = false;
}

void AudioModule::updateSynthesisState() {
    const uint32_t phaseInc = static_cast<uint32_t>((static_cast<uint64_t>(_currentFrequency) << 32) / SAMPLE_RATE_HZ);
    const uint16_t volumeQ15 = static_cast<uint16_t>((static_cast<uint32_t>(_currentVolume) * (ENVELOPE_MAX * 3U / 4U)) / 100U);

    noInterrupts();
    g_phaseInc = phaseInc;
    g_volumeQ15 = volumeQ15;
    interrupts();
}

uint16_t AudioModule::clampFrequency(uint16_t frequency) {
    if (frequency < MIN_SIDETONE_HZ) return MIN_SIDETONE_HZ;
    if (frequency > MAX_SIDETONE_HZ) return MAX_SIDETONE_HZ;
    return frequency;
}

uint8_t AudioModule::clampVolume(uint8_t volume) {
    if (volume > 100) return 100;
    return volume;
}

extern "C" void TC5_Handler(void) {
    // Minimal ISR path:
    // 1. advance the oscillator phase
    // 2. apply envelope and volume
    // 3. write one sample to the DAC
    //
    // Optional quality stages:
    // - SIDETONE_USE_INTERPOLATION: smoother wavetable lookup
    // - SIDETONE_USE_OUTPUT_FILTER: light one-pole output smoothing
    if (TC5->COUNT16.INTFLAG.bit.MC0 == 0) {
        return;
    }
    TC5->COUNT16.INTFLAG.reg = TC_INTFLAG_MC0;

    uint16_t envelope = g_envelope;
    const uint16_t target = g_envelopeTarget;

    if (envelope < target) {
        const uint16_t next = envelope + ENVELOPE_STEP;
        envelope = (next > target) ? target : next;
    } else if (envelope > target) {
        const uint16_t next = (envelope > ENVELOPE_STEP) ? (envelope - ENVELOPE_STEP) : 0;
        envelope = (next < target) ? target : next;
    }

    g_envelope = envelope;
    if ((envelope == 0) && (target == 0)) {
        g_outputEnabled = false;
        g_filteredSampleQ8 = static_cast<int32_t>(DAC_MIDPOINT) << 8;
        writeDacSample(DAC_MIDPOINT);
        return;
    }

    if (!g_outputEnabled) {
        writeDacSample(DAC_MIDPOINT);
        return;
    }

    const uint32_t phase = g_phaseAcc + g_phaseInc;
    g_phaseAcc = phase;
    const uint16_t idx = static_cast<uint16_t>(phase >> PHASE_INDEX_SHIFT);
    int32_t sample = g_waveTable[idx];

#if SIDETONE_USE_INTERPOLATION
        const uint16_t nextIdx = static_cast<uint16_t>((idx + 1U) & (TABLE_SIZE - 1U));
        const uint16_t frac = static_cast<uint16_t>((phase >> PHASE_FRAC_SHIFT) & PHASE_FRAC_MASK);
        const int32_t sampleA = g_waveTable[idx];
        const int32_t sampleB = g_waveTable[nextIdx];
        sample = sampleA + (((sampleB - sampleA) * static_cast<int32_t>(frac)) >> PHASE_FRAC_BITS);
#endif

    const int32_t ampQ15 = (static_cast<int32_t>(envelope) * static_cast<int32_t>(g_volumeQ15)) >> 15;
    const int32_t scaled = DAC_MIDPOINT + ((sample * ampQ15) >> 15);

    uint16_t out = DAC_MIDPOINT;
    int32_t output = scaled;

#if SIDETONE_USE_OUTPUT_FILTER
        const int32_t targetQ8 = scaled << 8;
        int32_t filteredQ8 = g_filteredSampleQ8;
        filteredQ8 += (targetQ8 - filteredQ8) >> OUTPUT_FILTER_SHIFT;
        g_filteredSampleQ8 = filteredQ8;
        output = (filteredQ8 + 128) >> 8;
#endif

    if (output < 0) {
        out = 0;
    } else if (output > 1023) {
        out = 1023;
    } else {
        out = static_cast<uint16_t>(output);
    }
    writeDacSample(out);
}
