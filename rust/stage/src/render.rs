// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's mix of one block: a position panned into a master's channels, then the master's level, each gain on
//! its 10 millisecond ramp.
//!
//! Why a separate file: the mix is pure signal processing, without the rings, the lock or the thread. The worker
//! (mix.rs) calls these functions for each block, and the golden test (tests/golden.rs) calls them on test signals.

/// The time constant of the gain ramp, in seconds. Why: a position that the user drags must make no click.
const RAMP_SECONDS: f64 = 0.01;

/// Gives the step of the gain ramp for each sample at `rate` hertz (a one-pole: gain += (target − gain) × step).
///
/// Why: the positions and the masters ramp their gains with the same step.
pub fn ramp_step(rate: u32) -> f64 {
    1.0 - (-1.0 / (RAMP_SECONDS * rate as f64)).exp()
}

/// Adds one block `block` of a position (mono) into the channels of a master's `mix`, at the gains `gains` ramped to
/// `target` (the pan times the level, one gain for each channel).
///
/// `gains` keeps the gains between blocks. It grows to the width of `mix`. A channel at 0 that stays at 0 costs nothing.
///
/// Why: where a position stands is its pan (pan.rs). The ramp lets the user drag it with no click.
pub fn pan_into(block: &[f64], target: &[f64], gains: &mut Vec<f64>, step: f64, mix: &mut [Vec<f64>]) {
    gains.resize(mix.len(), 0.0);
    for (channel, (bus, target_gain)) in mix.iter_mut().zip(target).enumerate() {
        let mut gain = gains[channel];
        if *target_gain == 0.0 && gain < 1e-6 {
            gains[channel] = 0.0;
            continue;
        }
        for (mixed, sample) in bus.iter_mut().zip(block) {
            gain += (target_gain - gain) * step;
            *mixed += sample * gain;
        }
        gains[channel] = gain;
    }
}

/// Multiplies every channel of a master's `mix` by its MASTER LEVEL gain `gain`, ramped to `target`.
///
/// Why: the M477 MASTER LEVEL. `gain` keeps the gain between blocks, so a move makes no click.
pub fn master_into(mix: &mut [Vec<f64>], target: f64, gain: &mut f64, step: f64) {
    let frame_count = mix.first().map_or(0, Vec::len);
    for frame in 0..frame_count {
        *gain += (target - *gain) * step;
        for channel in mix.iter_mut() {
            channel[frame] *= *gain;
        }
    }
}
