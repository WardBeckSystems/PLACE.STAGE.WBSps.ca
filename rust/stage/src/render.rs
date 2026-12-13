// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's mix of one block: a position panned into a master's channels, then the master's level, each gain on
//! its 10 ms ramp.
//!
//! Why a separate file: the mix is pure signal processing, without the rings, the lock or the thread. The worker
//! (mix.rs) calls these functions for each block, and the golden test (tests/golden.rs) calls them on test signals.

/// The time constant of the gain ramp, in seconds. Why: a position that the user drags must make no click.
const RAMP_S: f64 = 0.01;

/// Gives the step of the gain ramp for each sample at `rate` Hz (a one-pole: gain += (target − gain) × step).
///
/// Why: the positions and the masters ramp their gains with the same step.
pub fn ramp_step(rate: u32) -> f64 {
    1.0 - (-1.0 / (RAMP_S * rate as f64)).exp()
}

/// Adds one block `blk` of a position (mono) into the channels of a master's `mix`, at the gains `g` ramped to
/// `target` (the pan times the level, one gain for each channel).
///
/// `g` keeps the gains between blocks. It grows to the width of `mix`. A channel at 0 that stays at 0 costs nothing.
///
/// Why: where a position stands is its pan (pan.rs). The ramp lets the user drag it with no click.
pub fn pan_into(blk: &[f64], target: &[f64], g: &mut Vec<f64>, step: f64, mix: &mut [Vec<f64>]) {
    g.resize(mix.len(), 0.0);
    for (c, (bus, tg)) in mix.iter_mut().zip(target).enumerate() {
        let mut x = g[c];
        if *tg == 0.0 && x < 1e-6 {
            g[c] = 0.0;
            continue;
        }
        for (o, v) in bus.iter_mut().zip(blk) {
            x += (tg - x) * step;
            *o += v * x;
        }
        g[c] = x;
    }
}

/// Multiplies every channel of a master's `mix` by its MASTER LEVEL gain `g`, ramped to `target`.
///
/// Why: the M477 MASTER LEVEL. `g` keeps the gain between blocks, so a move makes no click.
pub fn master_into(mix: &mut [Vec<f64>], target: f64, g: &mut f64, step: f64) {
    let n = mix.first().map_or(0, Vec::len);
    for k in 0..n {
        *g += (target - *g) * step;
        for c in mix.iter_mut() {
            c[k] *= *g;
        }
    }
}
