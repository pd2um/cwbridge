#ifndef AUDIO_MODULE_H
#define AUDIO_MODULE_H

#include "ModuleInterface.h"

// Audio Module - Handles sidetone generation for morse feedback
class AudioModule : public ModuleInterface {
public:
    AudioModule();
    
    bool begin(CWBridgeConfig* config) override;
    void update() override;
    void handleEvent(KeyEvent event) override;
    void onConfigUpdate(CWBridgeConfig* config) override;
    const char* getName() const override { return "Audio"; }
    
    // Audio control methods (for future implementation)
    void startTone();
    void stopTone();
    void setFrequency(uint16_t frequency);
    void setVolume(uint8_t volume);
    
private:
    static constexpr uint16_t MIN_SIDETONE_HZ = 500;
    static constexpr uint16_t MAX_SIDETONE_HZ = 900;

    bool _toneActive;
    bool _timerRunning;
    uint16_t _currentFrequency;
    uint8_t _currentVolume;
    uint8_t _dacPin;
    
    // Internal methods for DAC/timer tone generation
    void initDAC();
    bool initSampleTimer();
    void stopSampleTimer();
    void updateSynthesisState();
    static uint16_t clampFrequency(uint16_t frequency);
    static uint8_t clampVolume(uint8_t volume);
};

#endif // AUDIO_MODULE_H
