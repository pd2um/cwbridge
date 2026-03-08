//! Configuration profile management
//!
//! Profiles are KB1-formatted configuration strings stored in
//! ~/.config/cwbridge/sidetone-profiles/ for quick recall.

use std::fs;
use std::path::PathBuf;

/// Get profile directory path
fn profile_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
        })
        .map(|p| p.join("cwbridge").join("sidetone-profiles"))
}

/// Validate profile name (alphanumeric, dash, underscore only)
fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Get path for a profile file
fn profile_path(name: &str) -> Option<PathBuf> {
    if !valid_profile_name(name) {
        return None;
    }
    profile_dir().map(|d| d.join(format!("{}.kb1", name)))
}

/// List all saved profiles
pub fn list_profiles() -> Vec<String> {
    let mut out = Vec::new();
    let Some(dir) = profile_dir() else {
        return out;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            if let Some(base) = name.strip_suffix(".kb1") {
                out.push(base.to_string());
            }
        }
    }
    out.sort();
    out
}

/// Save a KB1 configuration string as a profile
pub fn save_profile(name: &str, kb1: &str) -> Result<PathBuf, String> {
    let Some(path) = profile_path(name) else {
        return Err("invalid profile name (use letters, numbers, '-' or '_')".to_string());
    };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create profile dir: {}", e))?;
    }
    fs::write(&path, kb1).map_err(|e| format!("cannot write profile: {}", e))?;
    Ok(path)
}

/// Load a KB1 configuration string from a profile
pub fn load_profile(name: &str) -> Result<String, String> {
    let Some(path) = profile_path(name) else {
        return Err("invalid profile name".to_string());
    };
    let data =
        fs::read_to_string(&path).map_err(|e| format!("cannot read profile: {}", e))?;
    Ok(data.trim().to_string())
}

/// Delete a profile
pub fn delete_profile(name: &str) -> Result<(), String> {
    let Some(path) = profile_path(name) else {
        return Err("invalid profile name".to_string());
    };
    fs::remove_file(&path).map_err(|e| format!("cannot delete profile: {}", e))
}
