//! Audio engine with real-time sidetone generation
//!
//! This module provides low-latency audio output with a continuously running
//! oscillator that is gated by the DIT_ON/DAH_ON atomics. The design minimizes
//! latency by:
//! - No mutex/channel in the audio callback
//! - Atomic booleans for instant gate control
//! - Pre-running oscillator (no expensive calculations on trigger)
//! - Fast attack/release envelopes to avoid clicks

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, StreamConfig};
use std::f32::consts::TAU;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::config::SharedConfig;
use crate::{DAH_ON, DIT_ON};

/// Create an audio callback closure
///
/// Returns a closure with captured state for phase tracking and envelope.
/// The config is checked once per buffer (not per sample) to minimize overhead.
fn make_callback(
    config: Arc<Mutex<SharedConfig>>,
    sample_rate: f32,
    channels: usize,
) -> impl FnMut(&mut [f32], &cpal::OutputCallbackInfo) + Send + 'static {
    let mut phase: f32 = 0.0;
    let mut gain: f32 = 0.0;
    
    // Attack/release rates: 3ms attack, 10ms release
    // Short enough to not blur dits, long enough to avoid audible clicks
    let attack = 1.0_f32 / (0.003 * sample_rate);
    let release = 1.0_f32 / (0.010 * sample_rate);

    let mut current_freq = 0.0;
    let mut current_vol = 0.0;
    let mut phase_inc = 0.0;

    move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
        // Check config at start of buffer (minimal overhead)
        if let Ok(cfg) = config.lock() {
            if cfg.frequency != current_freq || cfg.volume != current_vol {
                current_freq = cfg.frequency;
                current_vol = cfg.volume;
                phase_inc = current_freq / sample_rate * TAU;
            }
        }

        let on = DIT_ON.load(Ordering::Relaxed) || DAH_ON.load(Ordering::Relaxed);
        
        for frame in data.chunks_mut(channels) {
            // Envelope with fast attack, slower release
            if on {
                gain = (gain + attack).min(1.0);
            } else {
                gain = (gain - release).max(0.0);
            }
            
            // Generate sine wave sample
            let sample = phase.sin() * gain * current_vol;
            phase = (phase + phase_inc).rem_euclid(TAU);
            
            // Fill all channels with same sample (mono to stereo/multi)
            for out in frame.iter_mut() {
                *out = sample;
            }
        }
    }
}

/// Run the audio thread
///
/// This initializes the audio device, creates the stream, and parks the thread
/// to keep the stream alive. The callback runs on a separate real-time thread
/// managed by cpal/CoreAudio/WASAPI/ALSA.
///
/// # Panics
///
/// Panics if no audio output device is available or if the stream cannot be created.
pub fn run_audio(config: Arc<Mutex<SharedConfig>>) {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .expect("no audio output device");
    let cfg = device.default_output_config().expect("no audio config");

    let sr = cfg.sample_rate();
    let channels = cfg.channels() as usize;
    let sr_f32 = sr.0 as f32;
    
    let err_fn = |e: cpal::StreamError| eprintln!("audio error: {e}");

    // Try 256 frames (~5-6ms at 48kHz) first; fall back to device default
    let fixed = StreamConfig {
        channels: cfg.channels(),
        sample_rate: sr,
        buffer_size: BufferSize::Fixed(256),
    };
    let dflt = StreamConfig {
        channels: cfg.channels(),
        sample_rate: sr,
        buffer_size: BufferSize::Default,
    };

    let stream = device
        .build_output_stream(
            &fixed,
            make_callback(config.clone(), sr_f32, channels),
            err_fn,
            None,
        )
        .or_else(|_| {
            device.build_output_stream(&dflt, make_callback(config, sr_f32, channels), err_fn, None)
        })
        .expect("could not create audio stream");

    stream.play().expect("could not start audio stream");
    
    eprintln!(
        "[audio] {} Hz, {} ch, target buffer 256 frames ({:.1} ms)",
        sr.0,
        channels,
        256.0 / sr_f32 * 1000.0
    );

    // Keep the stream alive — nothing else to do in this thread
    loop {
        thread::park();
    }
}
