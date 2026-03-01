#ifndef AUDIO_MODULE_H
#define AUDIO_MODULE_H

#include "ModuleInterface.h"

// Audio Module - Handles sidetone generation for morse feedback
// This is a skeleton implementation ready for future expansion
class AudioModule : public ModuleInterface {
public:
    AudioModule();
    
    bool begin(KeyBridgeConfig* config) override;
    void update() override;
    void handleEvent(KeyEvent event) override;
    void onConfigUpdate(KeyBridgeConfig* config) override;
    const char* getName() const override { return "Audio"; }
    
    // Audio control methods (for future implementation)
    void startTone();
    void stopTone();
    void setFrequency(uint16_t frequency);
    void setVolume(uint8_t volume);
    
private:
    bool _toneActive;
    uint16_t _currentFrequency;
    uint8_t _currentVolume;
    uint8_t _pwmPin;  // Pin for PWM audio output (to be configured)
    
    // Internal methods for tone generation
    void initPWM();
    void updatePWM();
};

#endif // AUDIO_MODULE_H
