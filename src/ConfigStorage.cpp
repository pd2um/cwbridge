#include "ConfigStorage.h"
#include "Version.h"
#include <FlashStorage_SAMD.h>

// Reserve flash space for the complete storage block (active config + profiles)
FlashStorage(flash_store, StorageData);

// URL-safe Base64 alphabet (RFC 4648 §5, no padding)
static const char B64[] =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

// ============================================================================
// CRC16-CCITT  (poly 0x1021, init 0xFFFF)
// ============================================================================
uint16_t ConfigStorage::crc16(const uint8_t* data, size_t len) {
    uint16_t crc = 0xFFFF;
    for (size_t i = 0; i < len; i++) {
        crc ^= (uint16_t)data[i] << 8;
        for (int j = 0; j < 8; j++)
            crc = (crc & 0x8000) ? (crc << 1) ^ 0x1021 : (crc << 1);
    }
    return crc;
}

// ============================================================================
// Base64 URL-safe encode  (no padding – length known from context)
// ============================================================================
String ConfigStorage::encodeBase64(const uint8_t* data, size_t len) {
    String result = "";
    result.reserve(((len + 2) / 3) * 4);
    for (size_t i = 0; i < len; i += 3) {
        uint32_t v = (uint32_t)data[i] << 16;
        if (i + 1 < len) v |= (uint32_t)data[i + 1] << 8;
        if (i + 2 < len) v |= data[i + 2];
        result += B64[(v >> 18) & 0x3F];
        result += B64[(v >> 12) & 0x3F];
        if (i + 1 < len) result += B64[(v >> 6) & 0x3F];
        if (i + 2 < len) result += B64[v & 0x3F];
    }
    return result;
}

// ============================================================================
// Base64 URL-safe decode
// ============================================================================
static int8_t b64Val(char c) {
    if (c >= 'A' && c <= 'Z') return c - 'A';
    if (c >= 'a' && c <= 'z') return c - 'a' + 26;
    if (c >= '0' && c <= '9') return c - '0' + 52;
    if (c == '-') return 62;
    if (c == '_') return 63;
    return -1;
}

bool ConfigStorage::decodeBase64(const String& str, uint8_t* out,
                                  size_t maxLen, size_t& outLen) {
    outLen = 0;
    int slen = (int)str.length();
    for (int i = 0; i < slen; ) {
        int8_t v0 = b64Val(str[i++]);
        int8_t v1 = (i < slen) ? b64Val(str[i++]) : -1;
        int8_t v2 = (i < slen) ? b64Val(str[i++]) : -1;
        int8_t v3 = (i < slen) ? b64Val(str[i++]) : -1;
        if (v0 < 0 || v1 < 0) return false;
        if (outLen >= maxLen) return false;
        out[outLen++] = (uint8_t)((v0 << 2) | (v1 >> 4));
        if (v2 >= 0) {
            if (outLen >= maxLen) return false;
            out[outLen++] = (uint8_t)(((v1 & 0xF) << 4) | (v2 >> 2));
        }
        if (v3 >= 0) {
            if (outLen >= maxLen) return false;
            out[outLen++] = (uint8_t)(((v2 & 0x3) << 6) | v3);
        }
    }
    return true;
}

// ============================================================================
// Constructor / begin
// ============================================================================
ConfigStorage::ConfigStorage() : _initialized(false), _cacheValid(false) {}

bool ConfigStorage::begin() {
    _initialized = true;
    return true;
}

// ============================================================================
// Private: read/write full StorageData block with local cache
// ============================================================================
bool ConfigStorage::readStorage() {
    if (!_initialized) return false;
    flash_store.read(_cache);
    _cacheValid = true;
    return true;
}

bool ConfigStorage::writeStorage() {
    if (!_initialized || !_cacheValid) return false;
    flash_store.write(_cache);
    return true;
}

// ============================================================================
// Checksum helpers
// ============================================================================
uint16_t ConfigStorage::calculateChecksum(const KeyBridgeConfig* config) {
    return crc16((const uint8_t*)config, sizeof(KeyBridgeConfig));
}

bool ConfigStorage::validateConfig(const KeyBridgeConfig* config,
                                    uint16_t storedChecksum) {
    if (calculateChecksum(config) != storedChecksum) return false;
    if (config->wpm < 5 || config->wpm > 60) return false;
    if (config->debounceMs < 1 || config->debounceMs > 50) return false;
    if (config->emulationMode > EMULATION_MORSE_TEXT) return false;
    if (config->keyMode > MODE_BUG) return false;
    return true;
}

// ============================================================================
// Active configuration
// ============================================================================
bool ConfigStorage::loadConfig(KeyBridgeConfig* config) {
    if (!_initialized) { *config = DEFAULT_CONFIG; return false; }
    readStorage();
    if (_cache.magic != CONFIG_MAGIC_NUMBER ||
        !validateConfig(&_cache.activeConfig, _cache.activeChecksum)) {
        *config = DEFAULT_CONFIG;
        return false;
    }
    memcpy(config, &_cache.activeConfig, sizeof(KeyBridgeConfig));
    Serial.println(F("ConfigStorage: Loaded from flash"));
    return true;
}

bool ConfigStorage::saveConfig(const KeyBridgeConfig* config) {
    if (!_initialized) return false;
    readStorage();
    // First-time: initialise storage block (preserves any existing profiles)
    if (_cache.magic != CONFIG_MAGIC_NUMBER) {
        memset(&_cache, 0, sizeof(StorageData));
        _cache.magic = CONFIG_MAGIC_NUMBER;
    }
    memcpy(&_cache.activeConfig, config, sizeof(KeyBridgeConfig));
    _cache.activeChecksum = calculateChecksum(config);
    _cacheValid = true;
    writeStorage();
    // Verify
    StorageData v;
    flash_store.read(v);
    if (v.magic != CONFIG_MAGIC_NUMBER ||
        memcmp(&v.activeConfig, config, sizeof(KeyBridgeConfig)) != 0) {
        Serial.println(F("ConfigStorage: ERROR - verify failed"));
        return false;
    }
    return true;
}

bool ConfigStorage::hasValidConfig() {
    if (!_initialized) return false;
    readStorage();
    return _cache.magic == CONFIG_MAGIC_NUMBER &&
           validateConfig(&_cache.activeConfig, _cache.activeChecksum);
}

void ConfigStorage::eraseConfig() {
    if (!_initialized) return;
    readStorage();
    _cache.magic = 0;
    memset(&_cache.activeConfig, 0, sizeof(KeyBridgeConfig));
    _cache.activeChecksum = 0;
    writeStorage();
}

// ============================================================================
// Named profiles
// ============================================================================
int ConfigStorage::findProfile(const char* name) {
    if (!_cacheValid) readStorage();
    if (_cache.magic != CONFIG_MAGIC_NUMBER) return -1;
    for (int i = 0; i < MAX_PROFILES; i++) {
        if (_cache.profiles[i].valid &&
            strncmp(_cache.profiles[i].name, name, PROFILE_NAME_LEN) == 0)
            return i;
    }
    return -1;
}

bool ConfigStorage::saveProfile(const char* name, const KeyBridgeConfig* config) {
    if (!_initialized) return false;
    readStorage();
    if (_cache.magic != CONFIG_MAGIC_NUMBER) {
        memset(&_cache, 0, sizeof(StorageData));
        _cache.magic = CONFIG_MAGIC_NUMBER;
    }
    int slot = findProfile(name);
    if (slot < 0) {
        for (int i = 0; i < MAX_PROFILES; i++) {
            if (!_cache.profiles[i].valid) { slot = i; break; }
        }
    }
    if (slot < 0) return false;  // All 8 slots full

    _cache.profiles[slot].valid = true;
    strncpy(_cache.profiles[slot].name, name, PROFILE_NAME_LEN - 1);
    _cache.profiles[slot].name[PROFILE_NAME_LEN - 1] = '\0';
    memcpy(&_cache.profiles[slot].config, config, sizeof(KeyBridgeConfig));
    _cache.profiles[slot].checksum = calculateChecksum(config);
    _cacheValid = true;
    return writeStorage();
}

bool ConfigStorage::loadProfile(const char* name, KeyBridgeConfig* config) {
    if (!_initialized) return false;
    readStorage();
    int slot = findProfile(name);
    if (slot < 0) return false;
    if (!validateConfig(&_cache.profiles[slot].config,
                        _cache.profiles[slot].checksum)) return false;
    memcpy(config, &_cache.profiles[slot].config, sizeof(KeyBridgeConfig));
    return true;
}

bool ConfigStorage::deleteProfile(const char* name) {
    if (!_initialized) return false;
    readStorage();
    int slot = findProfile(name);
    if (slot < 0) return false;
    _cache.profiles[slot].valid = false;
    memset(_cache.profiles[slot].name, 0, PROFILE_NAME_LEN);
    memset(&_cache.profiles[slot].config, 0, sizeof(KeyBridgeConfig));
    _cache.profiles[slot].checksum = 0;
    _cacheValid = true;
    return writeStorage();
}

void ConfigStorage::listProfiles(Stream& out) {
    readStorage();
    if (_cache.magic != CONFIG_MAGIC_NUMBER) {
        out.println(F("No profiles stored."));
        return;
    }
    int count = 0;
    for (int i = 0; i < MAX_PROFILES; i++) {
        if (_cache.profiles[i].valid) {
            out.print(F("  ["));
            out.print(i + 1);
            out.print(F("] "));
            out.println(_cache.profiles[i].name);
            count++;
        }
    }
    if (count == 0) {
        out.println(F("No profiles stored."));
    } else {
        out.print(count);
        out.print('/');
        out.print(MAX_PROFILES);
        out.println(F(" profiles used."));
    }
}

// ============================================================================
// Export / Import:  KB1:<base64url>:<crc16hex>
//
// Payload layout (26 bytes, then base64url-encoded):
//   byte 0:  (major & 0xF) << 4 | (minor & 0xF)
//   byte 1:  bit7 = pre-release flag  |  bits6-0 = patch (0-127)
//   bytes 2-25: KeyBridgeConfig (24 bytes)
// CRC16-CCITT over all 26 bytes.
// Pre-release builds (KEYBRIDGE_VERSION contains '-') set bit7; they are
// not guaranteed to be compatible across builds.
// ============================================================================
String ConfigStorage::exportConfig(const KeyBridgeConfig* config) {
    uint8_t buf[2 + sizeof(KeyBridgeConfig)];
    int major = 0, minor = 0, patch = 0;
    sscanf(KEYBRIDGE_VERSION, "%d.%d.%d", &major, &minor, &patch);
    bool preRelease = (strchr(KEYBRIDGE_VERSION, '-') != nullptr);
    buf[0] = (uint8_t)((major & 0xF) << 4) | (minor & 0xF);
    buf[1] = (patch & 0x7F) | (preRelease ? 0x80 : 0x00);
    memcpy(buf + 2, config, sizeof(KeyBridgeConfig));
    String enc = encodeBase64(buf, sizeof(buf));
    uint16_t crc = crc16(buf, sizeof(buf));
    char crcHex[5];
    snprintf(crcHex, sizeof(crcHex), "%04X", crc);
    return String("KB1:") + enc + ':' + crcHex;
}

bool ConfigStorage::importConfig(const String& str, KeyBridgeConfig* config) {
    if (!str.startsWith("KB1:")) return false;
    int lastColon = str.lastIndexOf(':');
    if (lastColon < 4) return false;

    String enc    = str.substring(4, lastColon);
    String crcStr = str.substring(lastColon + 1);
    if (crcStr.length() != 4) return false;

    uint16_t expectedCrc = (uint16_t)strtol(crcStr.c_str(), nullptr, 16);

    uint8_t buf[2 + sizeof(KeyBridgeConfig) + 4];
    size_t  outLen = 0;
    if (!decodeBase64(enc, buf, sizeof(buf), outLen)) return false;
    if (outLen != 2 + sizeof(KeyBridgeConfig)) return false;
    if (crc16(buf, outLen) != expectedCrc) return false;

    memcpy(config, buf + 2, sizeof(KeyBridgeConfig));
    return true;
}

// ============================================================================
// Stats
// ============================================================================
void ConfigStorage::getStats(uint16_t* used, uint16_t* total) {
    *used  = sizeof(StorageData);
    *total = sizeof(StorageData);
}
