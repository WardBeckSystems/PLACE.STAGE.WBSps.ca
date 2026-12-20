// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Golden files of the STAGE mix: a position on the set, test signals in, the master's channels compared to the ones
//! stored in `tests/golden/<case>.json` (XTM (Ward-Beck XTM console) #24, "Test depth"). The measures and tolerances are wbs-golden's.
//!
//! What runs is the worker's mix of a block: the pan and the level of the position (`pan`, `level_gain`) ramped in
//! by `pan_into`, then the MASTER LEVEL by `master_into`, in 256-frame blocks. The gains start at 0 and ramp in
//! 10 milliseconds, so each run first plays 0.2 s of silence (20 ramp times) and measures from there: the same warm-up every time.
//!
//! The cases: each format (2.0, 4.0, 5.1) with three positions, one at a time:
//! - `upstage-left`: home mark 1 (across −0.6, depth 0.85), 0 decibels;
//! - `mid-left`: home mark 6 (across −0.45, depth 0.55), −6 decibels;
//! - `downstage-right`: home mark 16 (across 0.75, depth 0.25), +6 decibels, the MASTER LEVEL at −6 decibels.
//!
//! A meant change of the sound: `WBS_GOLDEN_BLESS=1 cargo test -p wbs-stage --test golden`, then commit the files.

use serde_json::{json, Value};
use std::path::PathBuf;
use wbs_golden::{check, differs, impulse, impulse_report, in_blocks, staircase, steps_report, RATE};
use wbs_stage::{channels_of, home, level_gain, master_into, pan, pan_into, ramp_step};

/// The warm-up before the signal, in frames (0.2 s: 20 times the ramp's time constant).
const WARM: usize = RATE as usize / 5;

/// One case: its format, the home mark of the position (0-based), its level and the MASTER LEVEL, in decibels.
struct Case {
    format: &'static str,
    place: &'static str,
    mark: usize,
    level_decibels: f64,
    master_decibels: f64,
}

/// Gives the cases: three positions in each format. Why: one list for the files and the checks.
fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for format in ["2.0", "4.0", "5.1"] {
        cases.push(Case { format, place: "upstage-left", mark: 0, level_decibels: 0.0, master_decibels: 0.0 });
        cases.push(Case { format, place: "mid-left", mark: 5, level_decibels: -6.0, master_decibels: 0.0 });
        cases.push(Case { format, place: "downstage-right", mark: 15, level_decibels: 6.0, master_decibels: -6.0 });
    }
    cases
}

/// Gives the names of the channels of a format. Why: the report names each channel the way the face does.
fn names(format: &str) -> &'static [&'static str] {
    match channels_of(format) {
        4 => &["L", "R", "Ls", "Rs"],
        6 => &["L", "R", "C", "LFE", "Ls", "Rs"],
        _ => &["L", "R"],
    }
}

/// Runs `input` through one case after the warm-up, in 256-frame blocks, and gives the master's channels.
fn run(case: &Case, input: &[f64]) -> Vec<Vec<f64>> {
    let (across, depth) = home(case.mark);
    let level = level_gain(case.level_decibels);
    let target: Vec<f64> = pan(case.format, across, depth).into_iter().map(|gain| gain * level).collect();
    let width = channels_of(case.format);
    let step = ramp_step(RATE);
    let (mut gains, mut master_gain) = (Vec::new(), 0.0);
    let mut signal = vec![0.0; WARM];
    signal.extend_from_slice(input);
    let mut out = vec![Vec::with_capacity(signal.len()); width];
    in_blocks(signal.len(), |start, end| {
        let mut mix = vec![vec![0.0; end - start]; width];
        pan_into(&signal[start..end], &target, &mut gains, step, &mut mix);
        master_into(&mut mix, level_gain(case.master_decibels), &mut master_gain, step);
        for (channel_out, channel_mix) in out.iter_mut().zip(mix) {
            channel_out.extend(channel_mix);
        }
    });
    out.into_iter().map(|channel_out| channel_out[WARM..].to_vec()).collect()
}

/// Gives the report of one case: its setting, its impulse response and its steps on each channel.
fn report(case: &Case) -> Value {
    let (across, depth) = home(case.mark);
    json!({
        "format": case.format, "x": across, "y": depth, "level_db": case.level_decibels, "master_db": case.master_decibels,
        "impulse": impulse_report(&run(case, &impulse()), names(case.format)),
        "steps": steps_report(&run(case, &staircase())),
    })
}

/// Checks each case against its golden file `<format>-<place>.json`.
#[test]
fn every_position_matches_its_golden_file() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut failures = Vec::new();
    for case in cases() {
        failures.extend(check(&folder, &format!("{}-{}", case.format, case.place), &report(&case), &report(&case), "wbs-stage"));
    }
    assert!(failures.is_empty(), "golden files:\n  {}", failures.join("\n  "));
}

/// Checks that the three positions of a format sound different from each other.
#[test]
fn each_position_sounds_different() {
    let reports: Vec<Value> = cases().iter().filter(|case| case.format == "5.1").map(report).collect();
    assert!(differs(&reports[0], &reports[1]) && differs(&reports[1], &reports[2]) && differs(&reports[0], &reports[2]));
}
