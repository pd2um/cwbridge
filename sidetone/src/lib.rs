//! sidetone — low-latency audio sidetone for CWBridge
//!
//! This library provides audio sidetone functionality for CWBridge paddle events.
//! Audio runs on a dedicated thread with a pre-running oscillator gated by atomics.
//! Key events set those atomics directly — no mutex or channel in the hot path.
//!
//! # Architecture
//!
//! - **audio**: Audio engine with real-time callback
//! - **config**: Configuration structures and KB1 codec
//! - **device**: USB device discovery and communication
//! - **input**: Keyboard/mouse input handling
//! - **interactive**: Interactive REPL console mode
//! - **profile**: Configuration profile management
//!
//! # Usage
//!
//! The library is primarily used through the `sidetone` binary, but can be
//! integrated into other applications that need audio sidetone functionality.

pub mod audio;
pub mod config;
pub mod device;
pub mod input;
pub mod interactive;
pub mod profile;

// Re-export commonly used types
pub use config::{DeviceConfig, SharedConfig};
pub use input::Trigger;

use std::sync::atomic::AtomicBool;

/// Global atomic for dit paddle state (lock-free access from input thread)
pub static DIT_ON: AtomicBool = AtomicBool::new(false);

/// Global atomic for dah paddle state (lock-free access from input thread)
pub static DAH_ON: AtomicBool = AtomicBool::new(false);
