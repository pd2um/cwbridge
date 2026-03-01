#ifndef CONFIG_STORAGE_H
#define CONFIG_STORAGE_H

#include <Arduino.h>
#include "Config.h"

// Storage format version – bump whenever StorageData layout changes
#define CONFIG_MAGIC_NUMBER  0x4B425632  // "KBV2"

#define MAX_PROFILES         8
#define PROFILE_NAME_LEN     16
#define EXPORT_PREFIX        "KB1:"

// One named configuration profile
struct ConfigProfile {
    bool            valid;
    char            name[PROFILE_NAME_LEN];
    KeyBridgeConfig config;
    uint16_t        checksum;
};

// Full flash storage layout: active config + all named profiles in one block
struct StorageData {
    uint32_t        magic;
    KeyBridgeConfig activeConfig;
    uint16_t        activeChecksum;
    ConfigProfile   profiles[MAX_PROFILES];
};

class ConfigStorage {
public:
    ConfigStorage();
    bool begin();

    // Active configuration ---------------------------------------------------
    bool loadConfig(KeyBridgeConfig* config);
    bool saveConfig(const KeyBridgeConfig* config);
    bool hasValidConfig();
    void eraseConfig();

    // Named profiles ---------------------------------------------------------
    bool saveProfile(const char* name, const KeyBridgeConfig* config);
    bool loadProfile(const char* name, KeyBridgeConfig* config);
    bool deleteProfile(const char* name);
    void listProfiles(Stream& out);
    int  findProfile(const char* name);   // returns slot index, or -1

    // Export / Import --------------------------------------------------------
    // exportConfig() → compact string "KB1:<base64url>:<crc16hex>"
    // importConfig() → parses & validates; returns false if invalid/corrupt
    String exportConfig(const KeyBridgeConfig* config);
    bool   importConfig(const String& str, KeyBridgeConfig* config);

    // Stats ------------------------------------------------------------------
    void getStats(uint16_t* used, uint16_t* total);

private:
    bool        _initialized;
    StorageData _cache;
    bool        _cacheValid;

    bool     readStorage();
    bool     writeStorage();
    uint16_t calculateChecksum(const KeyBridgeConfig* config);
    bool     validateConfig(const KeyBridgeConfig* config, uint16_t storedChecksum);

    // Base64 URL-safe (no padding) + CRC16-CCITT
    static String   encodeBase64(const uint8_t* data, size_t len);
    static bool     decodeBase64(const String& str, uint8_t* out,
                                 size_t maxLen, size_t& outLen);
    static uint16_t crc16(const uint8_t* data, size_t len);
};

#endif // CONFIG_STORAGE_H
