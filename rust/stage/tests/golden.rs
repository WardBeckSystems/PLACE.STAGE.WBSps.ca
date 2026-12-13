// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Golden files of the STAGE mix: a position on the set, test signals in, the master's channels compared to the ones
//! stored in `tests/golden/<case>.json` (XTM #24, "Test depth"). The measures and tolerances are wbs-golden's.
//!
//! What runs is the worker's mix of a block: the pan and the level of the position (`pan`, `level_gain`) ramped in
//! by `pan_into`, then the MASTER LEVEL by `master_into`, in 256-frame blocks. The gains start at 0 and ramp in
//! 10 ms, so each run first plays 0.2 s of silence (20 ramp times) and measures from there: the same warm-up every time.
//!
//! The cases: each format (2.0, 4.0, 5.1) with three positions, one at a time:
//! - `upstage-left`: home mark 1 (x −0.6, y 0.85), 0 dB;
//! - `mid-left`: home mark 6 (x −0.45, y 0.55), −6 dB;
//! - `downstage-right`: home mark 16 (x 0.75, y 0.25), +6 dB, the MASTER LEVEL at −6 dB.
//!
//! A meant change of the sound: `WBS_GOLDEN_BLESS=1 cargo test -p wbs-stage --test golden`, then commit the files.

use serde_json::{json, Value};
use std::path::PathBuf;
use wbs_golden::{check, differs, impulse, impulse_report, in_blocks, staircase, steps_report, RATE};
use wbs_stage::{channels_of, home, level_gain, master_into, pan, pan_into, ramp_step};

/// The warm-up before the signal, in frames (0.2 s: 20 times the ramp's time constant).
const WARM: usize = RATE as usize / 5;

/// One case: its format, the home mark of the position (0-based), its level and the MASTER LEVEL, dB.
struct Case {
    format: &'static str,
    place: &'static str,
    mark: usize,
    level_db: f64,
    master_db: f64,
}

/// Gives the cases: three positions in each format. Why: one list for the files and the checks.
fn cases() -> Vec<Case> {
    let mut v = Vec::new();
    for format in ["2.0", "4.0", "5.1"] {
        v.push(Case { format, place: "upstage-left", mark: 0, level_db: 0.0, master_db: 0.0 });
        v.push(Case { format, place: "mid-left", mark: 5, level_db: -6.0, master_db: 0.0 });
        v.push(Case { format, place: "downstage-right", mark: 15, level_db: 6.0, master_db: -6.0 });
    }
    v
}

/// Gives the names of the channels of a format. Why: the report names each channel the way the face does.
fn names(format: &str) -> &'static [&'static str] {
    match channels_of(format) {
        4 => &["L", "R", "Ls", "Rs"],
        6 => &["L", "R", "C", "LFE", "Ls", "Rs"],
        _ => &["L", "R"],
    }
}

/// Runs `x` through one case after the warm-up, in 256-frame blocks, and gives the master's channels.
fn run(c: &Case, x: &[f64]) -> Vec<Vec<f64>> {
    let (px, py) = home(c.mark);
    let k = level_gain(c.level_db);
    let target: Vec<f64> = pan(c.format, px, py).into_iter().map(|g| g * k).collect();
    let width = channels_of(c.format);
    let step = ramp_step(RATE);
    let (mut g, mut gm) = (Vec::new(), 0.0);
    let mut signal = vec![0.0; WARM];
    signal.extend_from_slice(x);
    let mut out = vec![Vec::with_capacity(signal.len()); width];
    in_blocks(signal.len(), |a, b| {
        let mut mix = vec![vec![0.0; b - a]; width];
        pan_into(&signal[a..b], &target, &mut g, step, &mut mix);
        master_into(&mut mix, level_gain(c.master_db), &mut gm, step);
        for (o, m) in out.iter_mut().zip(mix) {
            o.extend(m);
        }
    });
    out.into_iter().map(|o| o[WARM..].to_vec()).collect()
}

/// Gives the report of one case: its setting, its impulse response and its steps on each channel.
fn report(c: &Case) -> Value {
    let (x, y) = home(c.mark);
    json!({
        "format": c.format, "x": x, "y": y, "level_db": c.level_db, "master_db": c.master_db,
        "impulse": impulse_report(&run(c, &impulse()), names(c.format)),
        "steps": steps_report(&run(c, &staircase())),
    })
}

/// Checks each case against its golden file `<format>-<place>.json`.
#[test]
fn every_position_matches_its_golden_file() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut failures = Vec::new();
    for c in cases() {
        failures.extend(check(&dir, &format!("{}-{}", c.format, c.place), &report(&c), &report(&c), "wbs-stage"));
    }
    assert!(failures.is_empty(), "golden files:\n  {}", failures.join("\n  "));
}

/// Checks that the three positions of a format sound different from each other.
#[test]
fn each_position_sounds_different() {
    let r: Vec<Value> = cases().iter().filter(|c| c.format == "5.1").map(report).collect();
    assert!(differs(&r[0], &r[1]) && differs(&r[1], &r[2]) && differs(&r[0], &r[2]));
}
