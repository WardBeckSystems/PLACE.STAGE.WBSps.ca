// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's sound law: the level of a height, the width of a format, the pan of a place on the floor and the
//! sixteen home marks.
//!
//! Why a separate file: these functions are pure math. They have no state and no thread, so the tests check them
//! alone. lib.rs (the API (Application Programming Interface) and the state), mix.rs (the worker) and store.rs (the home marks on restore) use them.

use super::LEVEL_RANGE;
use std::f64::consts::FRAC_PI_2;

/// Converts a level in decibels to a gain. The bottom of LEVEL_RANGE (−60 decibels) is off (gain 0).
///
/// Why: the height of a position and the MASTER LEVEL of an M477 are levels in decibels. The worker multiplies by gains.
pub fn level_gain(decibels: f64) -> f64 {
    if decibels <= LEVEL_RANGE[0] { 0.0 } else { 10f64.powf(decibels.min(LEVEL_RANGE[1]) / 20.0) }
}

/// Gives the number of mix channels for a format: 2.0 → 2, 4.0 → 4, 5.1 → 6.
///
/// Why: each M477 master writes a flow as wide as its FORMAT. The API, the devices list and the worker use this width.
pub fn channels_of(format: &str) -> usize {
    match format {
        "4.0" => 4,
        "5.1" => 6,
        _ => 2,
    }
}

/// Gives the gain of a position on each channel of the format, from where it stands. The squares of the gains add
/// to one (the pan keeps the power).
///
/// - `across`: −1 (left) … 1 (right).
/// - `depth`: 0 (downstage: the surrounds) … 1 (upstage: the front).
///
/// Why: where a position stands on the set is its pan (user, 2026-12-06: "the 3d space is where and how the mix is
/// panned"). The power stays the same, so a position sounds equally loud at each place on the floor.
pub fn pan(format: &str, across: f64, depth: f64) -> Vec<f64> {
    let across = across.clamp(-1.0, 1.0);
    let depth = depth.clamp(0.0, 1.0);
    let fraction = (across + 1.0) / 2.0;
    let (left, right) = ((fraction * FRAC_PI_2).cos(), (fraction * FRAC_PI_2).sin());
    let (front, back) = ((depth * FRAC_PI_2).sin(), (depth * FRAC_PI_2).cos());
    match format {
        "4.0" => vec![left * front, right * front, left * back, right * back],
        "5.1" => {
            // The front uses three speakers: L–C to the left of the centre, C–R to the right of it.
            let (front_left, front_centre, front_right) = if across < 0.0 {
                let angle = (across + 1.0) * FRAC_PI_2;
                (angle.cos(), angle.sin(), 0.0)
            } else {
                let angle = across * FRAC_PI_2;
                (0.0, angle.cos(), angle.sin())
            };
            vec![front_left * front, front_right * front, front_centre * front, 0.0, left * back, right * back]
        }
        _ => vec![left, right],
    }
}

/// Gives the home mark (across, depth) of position `position_index` (0-based): four on the riser upstage, six mid-stage, six downstage.
///
/// Why: a new position, and a position with no saved place, must stand on its own mark. Two positions on the
/// same mark cannot be told apart on the set.
pub fn home(position_index: usize) -> (f64, f64) {
    const ROWS: [(f64, &[f64]); 3] = [
        (0.85, &[-0.6, -0.2, 0.2, 0.6]),
        (0.55, &[-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]),
        (0.25, &[-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]),
    ];
    let mut remaining = position_index;
    for (depth, marks_across) in ROWS {
        if remaining < marks_across.len() {
            return (marks_across[remaining], depth);
        }
        remaining -= marks_across.len();
    }
    (0.0, 0.5)
}
